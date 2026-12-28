use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use crate::registry::Registry;
use crate::scenario::{self, Check, Report, Scenario};

const EXPECTED_TO_FAIL: &str = ".fail.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Play,
    Pictures,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub scenarios: usize,
    pub checks: usize,
    pub wrong: Vec<String>,
}

pub fn run(registry: &Registry, files: &[PathBuf], part: Part) -> Seen {
    let mut seen = Seen::default();
    for file in files {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let must_fail = name.ends_with(EXPECTED_TO_FAIL);
        let mut played = match scenario::load(file) {
            Ok(played) => played,
            Err(error) => {
                seen.wrong.push(format!("{name}: {error}"));
                continue;
            }
        };
        let Ok(mut host) = registry.create_for(played.host.as_deref(), played.seed) else {
            continue;
        };
        if !must_fail {
            played.expect.retain(|wanted| {
                matches!(wanted.check, Check::Screenshot { .. }) == (part == Part::Pictures)
            });
        }
        if part == Part::Pictures && (must_fail || played.expect.is_empty()) {
            continue;
        }
        let end = catch_unwind(AssertUnwindSafe(|| scenario::run(host.as_mut(), &played)))
            .unwrap_or_else(|_| Err("it panicked, with the message above".to_string()));
        seen.scenarios += 1;
        seen.checks += played.expect.len();
        seen.wrong.extend(match end {
            Err(error) => Some(format!("{name}: did not run to its end: {error}")),
            Ok(report) if must_fail => report
                .passed
                .then(|| format!("{name}: every check held, and one was to fail")),
            Ok(report) => (!report.passed).then(|| told(&name, &played, &report)),
        });
    }
    seen
}

fn told(name: &str, played: &Scenario, report: &Report) -> String {
    let mut text = format!(
        "{name}: {} of {} checks failed; it ended at {} with state {} and replay {}",
        report.failures().count(),
        report.outcomes.len(),
        report.ticks_run,
        report.state_hash,
        report.replay_hash
    );
    for failure in report.failures() {
        text += &format!(
            "\n  {} at {}: {} found {}",
            played.expect[failure.index].check.kind(),
            failure.at,
            failure.check,
            failure.actual
        );
        if let Some(message) = &failure.message {
            text += &format!("; {message}");
        }
    }
    text
}
