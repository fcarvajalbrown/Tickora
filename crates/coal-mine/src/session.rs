use std::fs;
use std::path::{Path, PathBuf};

use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mine::{Command, Mine, Outcome, Start};

pub const MAX_REPLAY_TICKS: u64 = 24 * 60 * 60 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub seed: u64,
    pub start: Start,
    pub ticks: u64,
    pub state_hash: u64,
    pub replay_hash: u64,
}

impl Summary {
    pub fn to_text(&self) -> String {
        format!(
            "seed={}\nstart={}\nticks={}\nstate_hash={:016x}\nreplay_hash={:016x}\n",
            self.seed,
            self.start.name(),
            self.ticks,
            self.state_hash,
            self.replay_hash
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
            start: match value("start") {
                Ok(name) => Start::from_name(name)
                    .ok_or_else(|| format!("the sidecar has an unknown start {name:?}"))?,
                Err(_) => Start::Underground,
            },
            ticks: number("ticks", 10)?,
            state_hash: number("state_hash", 16)?,
            replay_hash: number("replay_hash", 16)?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Replayed {
    pub summary: Summary,
    pub start: [f64; 2],
    pub end: [f64; 2],
    pub outcome: Outcome,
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

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    fs::write(&temporary, bytes)
        .and_then(|()| fs::rename(&temporary, path))
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

pub fn save(path: &Path, log: &InputLog<Command>, summary: &Summary) -> Result<(), String> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)
            .map_err(|e| format!("cannot create {}: {e}", directory.display()))?;
    }
    write_atomic(path, &log.to_bytes())?;
    write_atomic(&sidecar(path), summary.to_text().as_bytes())
}

pub fn load(path: &Path) -> Result<(InputLog<Command>, Summary), String> {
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

pub fn replay(log: &InputLog<Command>, seed: u64, start: Start, ticks: u64) -> Replayed {
    let mut runner = Runner::new(Mine::starting(seed, start), seed);
    let position = |mine: &Mine| {
        let at = mine.location(mine.player());
        [at.x.to_f64(), at.y.to_f64()]
    };
    let from = position(runner.sim());
    let hash = runner.run(log, ticks);
    Replayed {
        summary: Summary {
            seed,
            start,
            ticks,
            state_hash: runner.state_hash(),
            replay_hash: hash.hash,
        },
        start: from,
        end: position(runner.sim()),
        outcome: runner.sim().outcome(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;

    fn scratch(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("coal-mine-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        directory
    }

    #[test]
    fn a_session_round_trips_and_replays_to_the_same_hashes() {
        let directory = scratch("session");
        let mut game = Game::new(7);
        game.step(&[Command::Move {
            forward: 1,
            right: 0,
        }]);
        for _ in 0..40 {
            game.step(&[Command::Look { yaw: 10, pitch: 0 }]);
        }
        let path = new_path(&directory, 100);
        save(&path, game.log(), &game.summary()).unwrap();
        save(&path, game.log(), &game.summary()).unwrap();
        assert_eq!(new_path(&directory, 100), directory.join("101.tkil"));
        let (log, summary) = load(&path).unwrap();
        assert_eq!(&log, game.log());
        assert_eq!(summary, game.summary());
        let replayed = replay(&log, summary.seed, summary.start, summary.ticks);
        assert_eq!(replayed.summary, summary);
        assert_ne!(replayed.start, replayed.end);
        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn a_sidecar_without_a_start_is_an_old_underground_session() {
        let text = "seed=1\nticks=2\nstate_hash=3\nreplay_hash=4\n";
        assert_eq!(Summary::parse(text).unwrap().start, Start::Underground);
        let named = Summary::parse(&format!("{text}start=surface\n")).unwrap();
        assert_eq!(named.start, Start::Surface);
        assert!(Summary::parse(&format!("{text}start=cellar\n")).is_err());
    }

    #[test]
    fn broken_sessions_are_errors() {
        let directory = scratch("broken");
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("1.tkil");
        assert!(load(&path).is_err());
        fs::write(&path, b"nonsense").unwrap();
        assert!(load(&path).is_err());
        assert!(Summary::parse("seed=1\nticks=x\n").is_err());
        save(
            &path,
            &InputLog::new(),
            &Summary {
                seed: 1,
                start: Start::Surface,
                ticks: u64::MAX,
                state_hash: 0,
                replay_hash: 0,
            },
        )
        .unwrap();
        assert!(load(&path).unwrap_err().contains("24 hours"));
        fs::remove_dir_all(&directory).unwrap();
    }
}
