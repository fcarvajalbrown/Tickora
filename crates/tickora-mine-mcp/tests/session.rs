use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use tickora_render::Image;

fn workspace(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tickora-mine-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn session(dir: &Path, args: &[&str], calls: &[(&str, Value)]) -> Vec<Value> {
    let initialize = json!({
        "jsonrpc": "2.0", "id": 0, "method": "initialize",
        "params": { "protocolVersion": "2025-11-25", "capabilities": {} },
    });
    let mut input = format!("{initialize}\n");
    for (id, (tool, arguments)) in calls.iter().enumerate() {
        let (method, params) = if *tool == "tools/list" {
            ("tools/list", arguments.clone())
        } else {
            (
                "tools/call",
                json!({ "name": tool, "arguments": arguments }),
            )
        };
        let request = json!({ "jsonrpc": "2.0", "id": id + 1, "method": method, "params": params });
        input += &format!("{request}\n");
    }
    let mut server = Command::new(env!("CARGO_BIN_EXE_tickora-mine-mcp"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = server.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()).unwrap());
    let output = server.wait_with_output().unwrap();
    writer.join().unwrap();
    assert!(output.status.success());
    let replies: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(replies.len(), calls.len() + 1);
    replies
}

fn structured(reply: &Value) -> &Value {
    assert_eq!(reply["result"]["isError"], false, "{reply}");
    &reply["result"]["structuredContent"]
}

fn colours(path: &Path) -> usize {
    let image = Image::from_png(&fs::read(path).unwrap()).unwrap();
    image
        .pixels
        .chunks(4)
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

#[test]
fn a_live_mine_session_steps_queries_screenshots_and_listens() {
    let dir = workspace("live");
    let replies = session(
        &dir,
        &["--host", "mine"],
        &[
            ("tickora_state_hash", json!({})),
            (
                "tickora_step",
                json!({ "ticks": 60, "inputs": [{ "type": "move", "forward": 1, "right": 0 }] }),
            ),
            ("tickora_query", json!({ "components": ["monster"] })),
            ("tickora_get_entity", json!({ "index": 0, "generation": 0 })),
            ("tickora_list_components", json!({})),
            (
                "tickora_screenshot",
                json!({ "width": 160, "height": 90, "path": "frame.png" }),
            ),
            ("tickora_listen", json!({})),
            ("tickora_reset", json!({ "seed": 4 })),
        ],
    );
    let start = structured(&replies[1]);
    assert_eq!(start["host"], "mine");
    assert_eq!(start["tick"], 0);
    let stepped = structured(&replies[2]);
    assert_eq!(stepped["tick"], 60);
    assert_ne!(stepped["state_hash"], start["state_hash"]);
    assert_eq!(structured(&replies[3])["total"], 1);
    assert!(structured(&replies[4]).to_string().contains("\"player\""));
    assert_eq!(structured(&replies[5])["host"], "mine");
    let shot = structured(&replies[6]);
    assert_eq!(shot["tick"], 60);
    assert!(shot["camera"].as_str().unwrap().starts_with("perspective "));
    assert_eq!(shot["view_mode"], "lit");
    assert!(colours(&dir.join("frame.png")) > 50);
    let heard = structured(&replies[7]);
    assert_eq!(heard["to"], 60);
    assert!(heard["left"]["peak_dbfs"].as_f64().is_some());
    assert!(!heard["sounds"].as_array().unwrap().is_empty());
    let reset = structured(&replies[8]);
    assert_eq!(
        (&reset["host"], &reset["tick"]),
        (&json!("mine"), &json!(0))
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_arena_stays_the_default_and_an_unknown_host_is_refused() {
    let dir = workspace("default");
    let replies = session(&dir, &[], &[("tickora_state_hash", json!({}))]);
    assert_eq!(structured(&replies[1])["host"], "arena");
    let output = Command::new(env!("CARGO_BIN_EXE_tickora-mine-mcp"))
        .args(["--host", "cellar"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(
        error.contains("\"arena\", \"lighting\" or \"mine\""),
        "{error}"
    );
    fs::remove_dir_all(&dir).unwrap();
}

fn play(calls: &mut Vec<(&'static str, Value)>) {
    calls.push((
        "tickora_step",
        json!({ "ticks": 40, "inputs": [{ "type": "lamp" }, { "type": "move", "forward": 1, "right": 0 }] }),
    ));
    calls.push((
        "tickora_step",
        json!({ "ticks": 30, "inputs": [{ "type": "wind", "on": true }, { "type": "look", "yaw": 9000, "pitch": 0 }] }),
    ));
}

fn tool_error(reply: &Value) -> &str {
    assert_eq!(reply["result"]["isError"], true, "{reply}");
    reply["result"]["content"][0]["text"].as_str().unwrap()
}

#[test]
fn a_played_run_exports_to_a_scenario_that_passes() {
    let dir = workspace("export");
    let mut calls = Vec::new();
    play(&mut calls);
    calls.push((
        "tickora_export_scenario",
        json!({ "path": "runs/played.json", "name": "played" }),
    ));
    calls.push((
        "tickora_run_scenario",
        json!({ "path": "runs/played.json" }),
    ));
    calls.push((
        "tickora_export_scenario",
        json!({ "path": "../outside.json" }),
    ));
    let replies = session(&dir, &["--host", "mine"], &calls);
    let played = structured(&replies[2]);
    let exported = structured(&replies[3]);
    assert_eq!(exported["run_to"], 70);
    assert_eq!(exported["input_ticks"], 2);
    assert_eq!(exported["state_hash"], played["state_hash"]);
    let report = structured(&replies[4]);
    assert_eq!(report["passed"], true, "{report}");
    assert_eq!(report["state_hash"], played["state_hash"]);
    assert_eq!(report["results"].as_array().unwrap().len(), 3);
    assert!(tool_error(&replies[5]).contains("working directory"));

    let output = Command::new(env!("CARGO_BIN_EXE_tickora-mine-mcp"))
        .args(["scenario", "runs/played.json"])
        .current_dir(&dir)
        .output()
        .unwrap();
    let out = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{out}");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_saved_session_loads_to_the_same_state_or_an_earlier_tick() {
    let dir = workspace("load");
    let mut calls = Vec::new();
    play(&mut calls);
    calls.push(("tickora_save_log", json!({ "path": "bug.tkil" })));
    calls.push(("tickora_reset", json!({ "seed": 99 })));
    calls.push(("tickora_load_session", json!({ "path": "bug.tkil" })));
    calls.push((
        "tickora_load_session",
        json!({ "path": "bug.tkil", "tick": 40 }),
    ));
    calls.push((
        "tickora_load_session",
        json!({ "path": "bug.tkil", "tick": 71 }),
    ));
    calls.push(("tickora_load_session", json!({ "path": "missing.tkil" })));
    calls.push(("tickora_state_hash", json!({})));
    let replies = session(&dir, &["--host", "mine"], &calls);
    let first = structured(&replies[1]);
    let played = structured(&replies[2]);
    let loaded = structured(&replies[5]);
    assert_eq!(loaded["matches_recorded"], true);
    assert_eq!(loaded["seed"], "0");
    assert_eq!(loaded["state_hash"], played["state_hash"]);
    assert_eq!(loaded["replay_hash"], played["replay_hash"]);
    let earlier = structured(&replies[6]);
    assert_eq!(earlier["matches_recorded"], Value::Null);
    assert_eq!(earlier["state_hash"], first["state_hash"]);
    assert!(tool_error(&replies[7]).contains("past the 70 recorded ticks"));
    assert!(tool_error(&replies[8]).contains("cannot read file"));
    assert_eq!(structured(&replies[9])["state_hash"], first["state_hash"]);

    let elsewhere = session(
        &dir,
        &[],
        &[("tickora_load_session", json!({ "path": "bug.tkil" }))],
    );
    assert!(tool_error(&elsewhere[1]).contains("--host mine"));
    fs::remove_dir_all(&dir).unwrap();
}
