use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::host::Host;
use crate::scenario::{self, AudioCheck, Check, Outcome, Report, Scenario};

const MOST: u64 = 10_000;
const SEED: &str = "\"seed\"";

pub struct Tried {
    count: u64,
    recorded: (u64, bool),
    holding: Vec<u64>,
    best: Option<(u64, Report)>,
}

pub fn count(text: &str) -> Result<u64, String> {
    let count: Option<u64> = text.parse().ok();
    let count = count.filter(|count| (1..=MOST).contains(count));
    count.ok_or_else(|| format!("--seeds needs a number from 1 to {MOST}, not {text:?}"))
}

pub fn hash_in(check: &Value) -> Option<&str> {
    let kinds = ["state_hash", "replay_hash"];
    kinds.into_iter().find_map(|kind| check[kind].as_str())
}

pub fn only_hashes_differ(report: &Report) -> bool {
    let is_hash = |outcome: &Outcome| hash_in(&outcome.check).is_some();
    report.failures().all(is_hash)
}

impl Tried {
    pub fn new(host: &mut dyn Host, recorded: &Scenario, count: u64) -> Result<Tried, String> {
        let mut game = recorded.clone();
        let is_picture = |check: &Check| matches!(check, Check::Screenshot { .. });
        game.expect.retain(|it| !is_picture(&it.check));
        let is_of_one_seed = |check: &Check| {
            let check = match check {
                Check::Audio { check, .. } => check,
                _ => return false,
            };
            matches!(check, AudioCheck::Hash(_))
        };
        if game.expect.iter().any(|it| is_of_one_seed(&it.check)) {
            return Err("expect has an audio hash, which fits one seed only: take it out".into());
        }
        let is_hash = |check: &Check| matches!(check, Check::StateHash(_) | Check::ReplayHash(_));
        if game.expect.iter().all(|it| is_hash(&it.check)) {
            return Err("expect has only hashes and pictures, so every seed would do: add how the game must end".into());
        }
        let mut ends_as_told = |seed: u64| -> Result<Option<Report>, String> {
            game.seed = seed;
            let report = scenario::run(host, &game)?;
            Ok(only_hashes_differ(&report).then_some(report))
        };
        let own = ends_as_told(recorded.seed)?;
        let mut tried = Tried {
            count,
            recorded: (recorded.seed, own.is_some()),
            holding: Vec::new(),
            best: own.map(|report| (recorded.seed, report)),
        };
        for seed in 1..=count {
            if let Some(report) = ends_as_told(seed)? {
                tried.holding.push(seed);
                if tried.best.is_none() {
                    tried.best = Some((seed, report));
                }
            }
        }
        Ok(tried)
    }

    pub fn found(&self) -> bool {
        self.best.is_some()
    }

    pub fn write(&self, file: &Path) -> Result<Option<u64>, String> {
        let Some((seed, report)) = &self.best else {
            return Ok(None);
        };
        if *seed == self.recorded.0 && report.passed {
            return Ok(None);
        }
        let cannot = |does: &str, error: std::io::Error| {
            format!("cannot {does} {}: {error}", file.display())
        };
        let text = fs::read_to_string(file).map_err(|error| cannot("read", error))?;
        let text = with_seed(&text, *seed)
            .ok_or("the seed is not found once in the file: change it by hand")?;
        let text = with_new_hashes(text, report);
        fs::write(file, text).map_err(|error| cannot("write", error))?;
        Ok(Some(*seed))
    }

    pub fn to_json(&self) -> Value {
        json!({
            "tried": self.count,
            "holding": self.holding,
            "recorded": { "seed": self.recorded.0, "holds": self.recorded.1 },
        })
    }

    pub fn text(&self) -> String {
        let Tried { count, holding, .. } = self;
        let (seed, holds) = self.recorded;
        let own = if holds { "still does" } else { "does not" };
        let list: Vec<String> = holding.iter().map(u64::to_string).collect();
        let list = if list.is_empty() {
            String::new()
        } else {
            format!(": {}", list.join(", "))
        };
        format!(
            "{} of the seeds 1 to {count} end as the file says{list}\n  its own seed, {seed}, {own}",
            holding.len()
        )
    }
}

pub fn with_new_hashes(mut text: String, report: &Report) -> String {
    for outcome in report.failures() {
        if let (Some(old), Some(new)) = (hash_in(&outcome.check), outcome.actual.as_str()) {
            text = text.replace(&format!("\"{old}\""), &format!("\"{new}\""));
        }
    }
    text
}

fn with_seed(text: &str, seed: u64) -> Option<String> {
    let mut found = text.match_indices(SEED).filter_map(|(at, _)| {
        let after = text[at + SEED.len()..].trim_start().strip_prefix(':')?;
        let value = after.trim_start();
        let begins = text.len() - value.len();
        let length = value.find(|it: char| it == ',' || it == '}' || it.is_whitespace())?;
        Some((begins, begins + length))
    });
    let (begins, ends) = found.next()?;
    let is_alone = found.next().is_none();
    is_alone.then(|| format!("{}{seed}{}", &text[..begins], &text[ends..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_seed_of_a_file_is_changed() {
        let changed = |text: &str| with_seed(text, 37);
        let own = "{\"name\": \"seed\",\n  \"seed\" : \"12\",\n  \"run_to\": 12}";
        let wanted = "{\"name\": \"seed\",\n  \"seed\" : 37,\n  \"run_to\": 12}";
        assert_eq!(changed(own).as_deref(), Some(wanted));
        assert_eq!(changed("{\"seed\":2}").as_deref(), Some("{\"seed\":37}"));
        assert_eq!(changed("{\"seed\":2,\"inputs\":[{\"seed\":3}]}"), None);
        assert_eq!(changed("{\"run_to\": 12}"), None);
    }

    #[test]
    fn a_count_of_seeds_has_an_end() {
        assert_eq!(count("40"), Ok(40));
        for wrong in ["0", "10001", "-1", "many"] {
            assert!(count(wrong).is_err(), "{wrong}");
        }
    }
}
