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
