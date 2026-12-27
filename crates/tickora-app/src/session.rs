use std::any::Any;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use tickora_core::input::{InputCodec, InputLog};
use tickora_core::save::file::write_beside;
use tickora_core::sim::{Runner, Sim};

pub const MAX_REPLAY_TICKS: u64 = 24 * 60 * 60 * 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub seed: u64,
    pub start: Option<String>,
    pub level: Option<u64>,
    pub ticks: u64,
    pub state_hash: u64,
    pub replay_hash: u64,
    pub broke: Option<String>,
    pub changed: Option<u64>,
}

impl Summary {
    pub fn of<S: Sim>(runner: &Runner<S>, seed: u64, start: Option<&str>) -> Self {
        Summary {
            seed,
            start: start.map(str::to_string),
            level: None,
            ticks: runner.tick(),
            state_hash: runner.state_hash(),
            replay_hash: runner.replay_hash().hash,
            broke: None,
            changed: None,
        }
    }

    pub fn to_text(&self) -> String {
        let start = self
            .start
            .as_ref()
            .map_or(String::new(), |start| format!("start={start}\n"));
        let level = self
            .level
            .map_or(String::new(), |level| format!("level={level:016x}\n"));
        let broke = self
            .broke
            .as_ref()
            .map_or(String::new(), |reason| format!("broke={reason}\n"));
        let changed = self
            .changed
            .map_or(String::new(), |tick| format!("changed={tick}\n"));
        format!(
            "seed={}\n{start}{level}ticks={}\nstate_hash={:016x}\nreplay_hash={:016x}\n{broke}{changed}",
            self.seed, self.ticks, self.state_hash, self.replay_hash
        )
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let value = |key: &str| {
            text.lines()
                .filter_map(|line| line.split_once('='))
                .find(|(name, _)| name.trim() == key)
                .map(|(_, value)| value.trim())
                .ok_or_else(|| format!("the sidecar has no {key}"))
        };
        let number = |key: &str, radix: u32| {
            u64::from_str_radix(value(key)?, radix)
                .map_err(|e| format!("the sidecar {key} is not a number: {e}"))
        };
        Ok(Summary {
            seed: number("seed", 10)?,
            start: value("start").ok().map(str::to_string),
            level: value("level")
                .is_ok()
                .then(|| number("level", 16))
                .transpose()?,
            ticks: number("ticks", 10)?,
            state_hash: number("state_hash", 16)?,
            replay_hash: number("replay_hash", 16)?,
            broke: value("broke").ok().map(str::to_string),
            changed: value("changed")
                .is_ok()
                .then(|| number("changed", 10))
                .transpose()?,
        })
    }
}

pub fn sidecar(path: &Path) -> PathBuf {
    path.with_extension("txt")
}

pub fn new_path(directory: &Path, unix_seconds: u64) -> PathBuf {
    let mut number = unix_seconds;
    loop {
        let path = directory.join(format!("{number}.tkil"));
        if !path.exists() && !sidecar(&path).exists() {
            return path;
        }
        number += 1;
    }
}

pub fn save<I: InputCodec>(
    path: &Path,
    log: &InputLog<I>,
    summary: &Summary,
) -> Result<(), String> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)
            .map_err(|e| format!("cannot create {}: {e}", directory.display()))?;
    }
    write_beside(path, &log.to_bytes())?;
    write_beside(&sidecar(path), summary.to_text().as_bytes())
}

pub fn load<I: InputCodec>(path: &Path) -> Result<(InputLog<I>, Summary), String> {
    let read =
        |path: &Path| fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()));
    let log = InputLog::from_bytes(&read(path)?).map_err(|e| e.to_string())?;
    let text = String::from_utf8(read(&sidecar(path))?)
        .map_err(|_| "the sidecar is not text".to_string())?;
    let summary = Summary::parse(&text)?;
    if summary.ticks > MAX_REPLAY_TICKS {
        return Err(format!(
            "the sidecar asks for {} ticks; the limit is {MAX_REPLAY_TICKS}, 24 hours of play",
            summary.ticks
        ));
    }
    Ok((log, summary))
}

pub fn replay<S: Sim>(sim: S, log: &InputLog<S::Input>, seed: u64, ticks: u64) -> Runner<S> {
    let mut runner = Runner::new(sim, seed);
    runner.run(log, ticks);
    runner
}

pub fn replay_until_it_breaks<S: Sim>(
    sim: S,
    log: &InputLog<S::Input>,
    saved: &Summary,
) -> (Runner<S>, Option<String>) {
    let mut runner = Runner::new(sim, saved.seed);
    let ticks = saved.ticks + u64::from(saved.broke.is_some());
    let ran = catch_unwind(AssertUnwindSafe(|| runner.run(log, ticks)));
    let broke = ran.err().map(|panic| reason(&*panic));
    (runner, broke)
}

pub(crate) fn said(panic: &(dyn Any + Send)) -> &str {
    panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or_default()
}

pub(crate) fn reason(panic: &(dyn Any + Send)) -> String {
    let words: Vec<&str> = said(panic).split_whitespace().collect();
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct Press;

    impl InputCodec for Press {
        fn encode(&self, _: &mut Vec<u8>) {}

        fn decode(bytes: &[u8]) -> Option<Self> {
            bytes.is_empty().then_some(Press)
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("tickora-app-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        directory
    }

    #[test]
    fn a_start_is_saved_only_when_there_is_one() {
        let old = "seed=1\nticks=2\nstate_hash=0000000000000003\nreplay_hash=0000000000000004\n";
        let mut summary = Summary::parse(old).unwrap();
        assert_eq!(summary.start, None);
        assert_eq!(summary.to_text(), old);
        summary.start = Some("cellar".to_string());
        assert_eq!(Summary::parse(&summary.to_text()).unwrap(), summary);
        summary.level = Some(5);
        assert_eq!(Summary::parse(&summary.to_text()).unwrap(), summary);
        summary.broke = Some("a=b, then nothing".to_string());
        assert_eq!(Summary::parse(&summary.to_text()).unwrap(), summary);
        summary.broke = Some(String::new());
        assert_eq!(Summary::parse(&summary.to_text()).unwrap(), summary);
        summary.changed = Some(300);
        assert!(summary.to_text().ends_with("changed=300\n"));
        assert_eq!(Summary::parse(&summary.to_text()).unwrap(), summary);
        let broken = summary.to_text().replace("level=0", "level=x");
        assert!(Summary::parse(&broken).unwrap_err().contains("level"));
    }

    #[test]
    fn broken_sessions_are_errors() {
        let directory = scratch("broken");
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("1.tkil");
        assert!(load::<Press>(&path).is_err());
        fs::write(&path, b"nonsense").unwrap();
        assert!(load::<Press>(&path).is_err());
        assert!(Summary::parse("seed=1\nticks=x\n").is_err());
        save(
            &path,
            &InputLog::<Press>::new(),
            &Summary {
                seed: 1,
                start: None,
                level: None,
                ticks: u64::MAX,
                state_hash: 0,
                replay_hash: 0,
                broke: None,
                changed: None,
            },
        )
        .unwrap();
        assert!(load::<Press>(&path).unwrap_err().contains("24 hours"));
        fs::remove_dir_all(&directory).unwrap();
    }
}
