use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tickora_core::save::{ENDING, Save, file};
use tickora_core::sim::Loaded;
use tickora_project::folder::PROJECT_FILE;
use tickora_project::project::LEVEL_ENDING;

use crate::host::Host;
use crate::paths;
use crate::scenario::{Batch, MAX_RUN_TICKS};
use crate::session::Session;

pub const LOG_EXTENSION: &str = "tkil";

fn log_and_sidecar(path: &str) -> Result<(PathBuf, PathBuf), String> {
    let target = paths::file(path)?;
    if target
        .extension()
        .is_none_or(|extension| extension != LOG_EXTENSION)
    {
        return Err(format!("path {path:?} must end in .{LOG_EXTENSION}"));
    }
    let sidecar = paths::file(&target.with_extension("txt").to_string_lossy())?;
    Ok((target, sidecar))
}

pub fn create(path: &Path) -> Result<File, String> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    File::create(path).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    create(path)?
        .write_all(bytes)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("cannot read file {}: {e}", path.display()))
}

#[derive(Debug, PartialEq)]
struct Summary {
    host: Option<String>,
    start: Option<String>,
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
            start: host.start().map(str::to_string),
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
        if let Some(start) = &self.start {
            text += &format!("start={start}\n");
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
            start: find("start").map(str::to_string),
            seed: number("seed", 10)?,
            ticks: number("ticks", 10)?,
            state_hash: number("state_hash", 16)?,
            replay_hash: number("replay_hash", 16)?,
        })
    }
}

fn has_all_inputs(host: &dyn Host) -> Result<(), String> {
    match host.began_at() {
        0 => Ok(()),
        tick => Err(format!(
            "this run goes on from tick {tick} with the progress of a save made before an update, so its inputs do not replay from the start"
        )),
    }
}

pub fn save_log(session: &Session, path: &str) -> Result<Value, String> {
    let (target, sidecar) = log_and_sidecar(path)?;
    has_all_inputs(session.host())?;
    let summary = Summary::of(session);
    write(&target, &session.host().input_log())?;
    write(&sidecar, summary.to_text().as_bytes())?;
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
    let (target, sidecar) = log_and_sidecar(path)?;
    let text =
        String::from_utf8(read(&sidecar)?).map_err(|_| "the sidecar is not text".to_string())?;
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
    let start = summary
        .start
        .clone()
        .or_else(|| host.start_of_unmarked_logs().map(str::to_string));
    if let Some(start) = start {
        host.start_at(&start)?;
    }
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

fn save_file(path: &str) -> Result<PathBuf, String> {
    let target = paths::file(path)?;
    if target.extension().is_none_or(|ending| ending != ENDING) {
        return Err(format!("path {path:?} must end in .{ENDING}"));
    }
    Ok(target)
}

pub fn save_game(session: &Session, path: &str) -> Result<Value, String> {
    let target = save_file(path)?;
    let host = session.host();
    let bytes = host.save(session.name())?.to_bytes();
    let bytes = bytes.map_err(|error| error.to_string())?;
    file::write_beside(&target, &bytes)?;
    Ok(json!({
        "host": session.name(),
        "path": path,
        "seed": host.seed().to_string(),
        "tick": host.tick(),
        "bytes": bytes.len(),
        "state_hash": host.state_hash().to_string(),
        "replay_hash": host.replay_hash().to_string(),
    }))
}

pub fn load_game(session: &mut Session, path: &str) -> Result<Value, String> {
    let refused = |error: String| format!("{path}: {error}");
    let bytes = read(&save_file(path)?)?;
    let mut save = Save::from_bytes(&bytes).map_err(|error| refused(error.to_string()))?;
    if save.game != session.name() {
        return Err(refused(format!(
            "this save is from {:?}, and the live host is {:?}",
            save.game,
            session.name()
        )));
    }
    let mut host = session.registry().create(session.name(), save.seed)?;
    if let Some(start) = &save.start
        && let Err(gone) = host.start_at(start)
    {
        if !save.has_progress() {
            return Err(refused(gone));
        }
        save.start = None;
    }
    let loaded = host.load(&save).map_err(refused)?;
    let matches = host.state_hash() == save.state_hash;
    let (loaded, why, left_out) = match loaded {
        Loaded::Exactly => ("exactly", None, Vec::new()),
        Loaded::Differently => ("differently", None, Vec::new()),
        Loaded::WithProgress { why, told } => ("with_progress", Some(why), told),
    };
    session.replace_host(host);
    let host = session.host();
    Ok(json!({
        "host": session.name(),
        "path": path,
        "seed": host.seed().to_string(),
        "tick": host.tick(),
        "state_hash": host.state_hash().to_string(),
        "replay_hash": host.replay_hash().to_string(),
        "matches_saved": matches,
        "loaded": loaded,
        "why": why,
        "left_out": left_out,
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

fn is_project_file(target: &Path) -> bool {
    let real = target
        .canonicalize()
        .unwrap_or_else(|_| target.to_path_buf());
    let name = real
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    name == PROJECT_FILE || name.ends_with(LEVEL_ENDING)
}

pub fn export_scenario(session: &Session, path: &str, name: Option<&str>) -> Result<Value, String> {
    let target = paths::file(path)?;
    if is_project_file(&target) {
        return Err(format!(
            "path {path:?} is a project or level file, which a scenario should not replace"
        ));
    }
    let host = session.host();
    has_all_inputs(host)?;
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
    let heard_all = host.audio().first() == 0;
    let audio_hash = host.audio().meters(host.audio().first(), tick)?.hash;
    let audio_hash = heard_all.then(|| audio_hash.to_string());
    let mut scenario = json!({
        "host": session.name(),
        "seed": host.seed().to_string(),
        "inputs": inputs,
        "run_to": tick,
        "expect": [
            { "at": tick, "state_hash": state_hash },
            { "at": tick, "replay_hash": replay_hash },
        ],
    });
    if let (Some(hash), Some(expect)) = (&audio_hash, scenario["expect"].as_array_mut()) {
        expect.push(json!({ "at": tick, "audio": [0, tick], "hash": hash }));
    }
    if let Some(start) = host.start() {
        scenario["start"] = json!(start);
    }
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
    fn a_log_path_needs_its_extension_and_names_a_sidecar_beside_it() {
        assert_eq!(
            log_and_sidecar("work/a.tkil").unwrap(),
            (PathBuf::from("work/a.tkil"), PathBuf::from("work/a.txt"))
        );
        assert!(log_and_sidecar("a.txt").is_err());
        assert!(log_and_sidecar("../a.tkil").is_err());
    }

    #[test]
    fn the_sidecar_round_trips_and_its_host_and_start_are_optional() {
        let mut summary = Summary {
            host: Some("mine".to_string()),
            start: Some("underground".to_string()),
            seed: u64::MAX,
            ticks: 7,
            state_hash: 1,
            replay_hash: u64::MAX,
        };
        assert_eq!(Summary::parse(&summary.to_text()).unwrap(), summary);
        summary.host = None;
        summary.start = None;
        assert_eq!(Summary::parse(&summary.to_text()).unwrap(), summary);
        assert!(Summary::parse("seed=1\n").is_err());
    }
}
