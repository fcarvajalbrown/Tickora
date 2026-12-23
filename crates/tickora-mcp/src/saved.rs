use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::{Value, json};

use crate::host::Host;
use crate::scenario::{Batch, MAX_RUN_TICKS};
use crate::session::Session;

pub const LOG_EXTENSION: &str = "tkil";

pub fn confined(path: &str) -> Result<PathBuf, String> {
    let target = Path::new(path);
    let inside = target
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    if path.is_empty() || !inside {
        return Err(format!(
            "path {path:?} must be relative and stay inside the server's working directory"
        ));
    }
    Ok(target.to_path_buf())
}

fn log_path(path: &str) -> Result<PathBuf, String> {
    let target = confined(path)?;
    if target
        .extension()
        .is_none_or(|extension| extension != LOG_EXTENSION)
    {
        return Err(format!("path {path:?} must end in .{LOG_EXTENSION}"));
    }
    Ok(target)
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    fs::write(path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("cannot read file {}: {e}", path.display()))
}

#[derive(Debug, PartialEq)]
struct Summary {
    host: Option<String>,
    seed: u64,
    ticks: u64,
    state_hash: u64,
    replay_hash: u64,
}

impl Summary {
    fn of(session: &Session) -> Summary {
        let host = session.host();
        Summary {
            host: Some(session.name().to_string()),
            seed: host.seed(),
            ticks: host.tick(),
            state_hash: host.state_hash(),
            replay_hash: host.replay_hash(),
        }
    }

    fn to_text(&self) -> String {
        let mut text = format!(
            "seed={}\nticks={}\nstate_hash={:016x}\nreplay_hash={:016x}\n",
            self.seed, self.ticks, self.state_hash, self.replay_hash
        );
        if let Some(host) = &self.host {
            text += &format!("host={host}\n");
        }
        text
    }

    fn parse(text: &str) -> Result<Summary, String> {
        let find = |key: &str| {
            text.lines()
                .filter_map(|line| line.split_once('='))
                .find(|(name, _)| name.trim() == key)
                .map(|(_, value)| value.trim())
        };
        let number = |key: &str, radix: u32| {
            let value = find(key).ok_or_else(|| format!("the sidecar has no {key}"))?;
            u64::from_str_radix(value, radix)
                .map_err(|e| format!("the sidecar {key} is not a number: {e}"))
        };
        Ok(Summary {
            host: find("host").map(str::to_string),
            seed: number("seed", 10)?,
            ticks: number("ticks", 10)?,
            state_hash: number("state_hash", 16)?,
            replay_hash: number("replay_hash", 16)?,
        })
    }
}

pub fn save_log(session: &Session, path: &str) -> Result<Value, String> {
    let target = log_path(path)?;
    let summary = Summary::of(session);
    write(&target, &session.host().input_log())?;
    write(&target.with_extension("txt"), summary.to_text().as_bytes())?;
    Ok(json!({
        "host": session.name(),
        "path": path,
        "seed": summary.seed.to_string(),
        "tick": summary.ticks,
        "state_hash": summary.state_hash.to_string(),
        "replay_hash": summary.replay_hash.to_string(),
    }))
}

pub fn load_session(session: &mut Session, path: &str, tick: Option<u64>) -> Result<Value, String> {
    let target = log_path(path)?;
    let text = String::from_utf8(read(&target.with_extension("txt"))?)
        .map_err(|_| "the sidecar is not text".to_string())?;
    let summary = Summary::parse(&text)?;
    if let Some(host) = summary.host.as_deref().filter(|&h| h != session.name()) {
        return Err(format!(
            "the session was saved on host {host:?}; the active host is {:?}, start the server with --host {host}",
            session.name()
        ));
    }
    let to = tick.unwrap_or(summary.ticks);
    if to > summary.ticks {
        return Err(format!(
            "tick {to} is past the {} recorded ticks",
            summary.ticks
        ));
    }
    if to > MAX_RUN_TICKS {
        return Err(format!(
            "tick {to} is past the limit of {MAX_RUN_TICKS}; give a smaller tick"
        ));
    }
    let mut host = session.registry().create(session.name(), summary.seed)?;
    let batches = host.read_log(&read(&target)?)?;
    replay(host.as_mut(), &batches, to)?;
    let matches = (to == summary.ticks).then(|| {
        host.state_hash() == summary.state_hash && host.replay_hash() == summary.replay_hash
    });
    session.replace_host(host);
    let host = session.host();
    Ok(json!({
        "host": session.name(),
        "seed": host.seed().to_string(),
        "tick": host.tick(),
        "state_hash": host.state_hash().to_string(),
        "replay_hash": host.replay_hash().to_string(),
        "recorded_ticks": summary.ticks,
        "matches_recorded": matches,
    }))
}

fn replay(host: &mut dyn Host, batches: &[Batch], to: u64) -> Result<(), String> {
    let mut batches = batches.iter().peekable();
    while host.tick() < to {
        let tick = host.tick();
        let inputs = batches
            .next_if(|batch| batch.at == tick)
            .map_or(&[][..], |batch| &batch.inputs[..]);
        host.step(inputs)
            .map_err(|e| format!("inputs at {tick}: {e}"))?;
    }
    Ok(())
}

pub fn export_scenario(session: &Session, path: &str, name: Option<&str>) -> Result<Value, String> {
    let target = confined(path)?;
    let host = session.host();
    let tick = host.tick();
    if tick > MAX_RUN_TICKS {
        return Err(format!(
            "the run is {tick} ticks long; a scenario holds at most {MAX_RUN_TICKS}"
        ));
    }
    let inputs: Vec<Value> = host
        .read_log(&host.input_log())?
        .into_iter()
        .map(|batch| json!({ "at": batch.at, "inputs": batch.inputs }))
        .collect();
    let state_hash = host.state_hash().to_string();
    let replay_hash = host.replay_hash().to_string();
    let audio_hash = host.audio().meters(0, tick)?.hash.to_string();
    let mut scenario = json!({
        "host": session.name(),
        "seed": host.seed().to_string(),
        "inputs": inputs,
        "run_to": tick,
        "expect": [
            { "at": tick, "state_hash": state_hash },
            { "at": tick, "replay_hash": replay_hash },
            { "at": tick, "audio": [0, tick], "hash": audio_hash },
        ],
    });
    if let Some(name) = name {
        scenario["name"] = json!(name);
    }
    let text = serde_json::to_string_pretty(&scenario).map_err(|e| e.to_string())?;
    write(&target, format!("{text}\n").as_bytes())?;
    Ok(json!({
        "host": session.name(),
        "path": path,
        "run_to": tick,
        "input_ticks": inputs.len(),
        "state_hash": state_hash,
        "replay_hash": replay_hash,
        "audio_hash": audio_hash,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_must_stay_inside_the_working_directory() {
        for good in ["a.tkil", "./work/a.tkil", "work/sessions/1.tkil"] {
            assert!(log_path(good).is_ok(), "{good}");
        }
        for bad in ["", "../a.tkil", "work/../../a.tkil", "/tmp/a.tkil"] {
            assert!(confined(bad).is_err(), "{bad}");
        }
        assert!(log_path("a.txt").is_err());
        if cfg!(windows) {
            assert!(confined("C:\\a.tkil").is_err());
            assert!(confined("C:a.tkil").is_err());
        }
    }

    #[test]
    fn the_sidecar_round_trips_and_the_host_line_is_optional() {
        let mut summary = Summary {
            host: Some("mine".to_string()),
            seed: u64::MAX,
            ticks: 7,
            state_hash: 1,
            replay_hash: u64::MAX,
        };
        assert_eq!(Summary::parse(&summary.to_text()).unwrap(), summary);
        summary.host = None;
        assert_eq!(Summary::parse(&summary.to_text()).unwrap(), summary);
        assert!(Summary::parse("seed=1\n").is_err());
    }
}
