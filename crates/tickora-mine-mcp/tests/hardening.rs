#[path = "../../tickora-mcp/tests/support/mod.rs"]
mod support;

use std::process::Command;

use serde_json::{Value, json};
use support::{fuzz, handshake, schema};

const SERVER: &str = env!("CARGO_BIN_EXE_tickora-mine-mcp");
const LIVE: [&str; 2] = ["--host", "mine"];

#[test]
fn the_built_server_completes_a_handshake_in_both_eras() {
    handshake(SERVER, &LIVE, "mine");
}

#[test]
fn real_results_match_the_output_schemas() {
    let walk = json!({ "type": "move", "forward": 1, "right": 0 });
    schema::real_results_match(SERVER, &LIVE, "mine", walk);
}

#[test]
fn malformed_messages_and_arguments_neither_crash_nor_hang_the_mine() {
    fuzz::server_survives(SERVER, &LIVE, "mine", 5, 1_000);
}

#[test]
fn doctor_checks_the_mine_as_well() {
    let output = Command::new(SERVER)
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{report}");
    let mine = &report["hosts"][2];
    assert_eq!(mine["name"], "mine");
    assert_eq!(mine["frame"]["passed"], true);
    assert_eq!(mine["sound"]["samples"], 800);
}
