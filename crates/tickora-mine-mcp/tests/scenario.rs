use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as Process;

use tickora_mcp::scenario;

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
fn every_mine_scenario_has_its_expected_outcome() {
    let registry = tickora_mine_mcp::registry();
    let files = mine_scenarios();
    assert!(files.len() >= 9, "{files:?}");
    for file in files {
        let name = file.file_name().unwrap().to_str().unwrap();
        let parsed = scenario::load(&file).unwrap();
        let mut host = registry
            .create_for(parsed.host.as_deref(), parsed.seed)
            .unwrap();
        let report = scenario::run(host.as_mut(), &parsed).unwrap();
        assert_eq!(
            report.passed,
            !name.ends_with(".fail.json"),
            "{name}: {}",
            report.to_json()
        );
    }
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
