use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as Process;

use tickora_mcp::every::{self, Part};
use tickora_mcp::scenario;

const SCENARIOS: usize = 19;
const WITH_PICTURES: usize = 4;
const PICTURES: usize = 14;

fn mine_scenarios() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios");
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter(|path| !path.to_string_lossy().ends_with(".pending.json"))
        .filter(|path| {
            scenario::load(path).is_ok_and(|parsed| parsed.host.as_deref() == Some("mine"))
        })
        .collect();
    files.sort();
    files
}

#[test]
fn play_ends_as_it_should_in_every_mine_scenario() {
    let registry = tickora_mine_mcp::registry();
    let seen = every::run(&registry, &mine_scenarios(), Part::Play);
    assert!(seen.wrong.is_empty(), "{}", seen.wrong.join("\n"));
    assert!(seen.scenarios >= SCENARIOS, "{seen:?}");
}

#[test]
fn every_picture_of_the_mine_is_like_its_stored_one() {
    let registry = tickora_mine_mcp::registry();
    let seen = every::run(&registry, &mine_scenarios(), Part::Pictures);
    assert!(seen.wrong.is_empty(), "{}", seen.wrong.join("\n"));
    assert!(seen.scenarios >= WITH_PICTURES, "{seen:?}");
    assert!(seen.checks >= PICTURES, "{seen:?}");
}

#[test]
fn the_mine_binary_runs_a_mine_scenario_from_the_command_line() {
    let file = mine_scenarios()
        .into_iter()
        .find(|path| path.ends_with("mine-noise.json"))
        .unwrap();
    let output = Process::new(env!("CARGO_BIN_EXE_tickora-mine-mcp"))
        .arg("scenario")
        .arg(&file)
        .output()
        .unwrap();
    let out = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.starts_with("PASS "), "{out}");
}
