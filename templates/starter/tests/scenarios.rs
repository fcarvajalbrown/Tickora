use std::path::Path;
use std::process::Command;

fn passes(scenario: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let run = Command::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(folder)
        .args(["scenario", scenario])
        .output()
        .expect("the scenario runner starts");
    let report = String::from_utf8_lossy(&run.stdout);
    let errors = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{report}{errors}");
}

#[test]
fn the_player_can_win() {
    passes("scenarios/win.json");
}

#[test]
fn a_careless_player_loses() {
    passes("scenarios/lose.json");
}
