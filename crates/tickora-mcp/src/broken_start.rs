use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::demo::ArenaHost;
use crate::registry::Registry;
use crate::server::Server;
use crate::session::Session;
use serde_json::{Value, json};

const REASON: &str = "levels/main.level.json: the level has no start";

fn server(is_broken: &Arc<AtomicBool>) -> Server {
    let is_broken = is_broken.clone();
    let registry = Registry::new().with("game", "a game", move |seed| {
        if is_broken.load(Ordering::Relaxed) {
            panic!("{REASON}");
        }
        ArenaHost::new(seed)
    });
    Server::new(Session::start(registry, "game", 0).expect("the server starts"))
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let mut params = params;
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    let reply = server.handle_line(request.to_string().as_bytes()).unwrap();
    reply["result"].clone()
}

fn call(server: &mut Server, name: &str, arguments: Value) -> (bool, String) {
    let result = ask(
        server,
        "tools/call",
        json!({ "name": name, "arguments": arguments }),
    );
    let text = result["content"][0]["text"].as_str().unwrap_or_default();
    (result["isError"] == false, text.to_string())
}

#[test]
fn a_game_that_cannot_start_answers_each_call_with_the_reason_and_starts_once_mended() {
    let is_broken = Arc::new(AtomicBool::new(true));
    let mut server = server(&is_broken);
    let listed = ask(&mut server, "tools/list", json!({}));
    assert!(listed["tools"].as_array().is_some_and(|it| !it.is_empty()));
    let calls = [
        ("tickora_step", json!({})),
        ("tickora_state_hash", json!({})),
        ("tickora_list_components", json!({})),
        ("tickora_query", json!({ "components": [] })),
        ("tickora_get_entity", json!({ "index": 0, "generation": 0 })),
        ("tickora_screenshot", json!({})),
        ("tickora_listen", json!({})),
        ("tickora_save_log", json!({ "path": "work/broken.tkil" })),
        ("tickora_save_game", json!({ "path": "work/broken.tksave" })),
        (
            "tickora_export_scenario",
            json!({ "path": "work/broken.json" }),
        ),
        ("tickora_reset", json!({})),
        (
            "tickora_run_scenario",
            json!({ "scenario": {
                "seed": 1,
                "run_to": 1,
                "expect": [{ "at": 1, "entities": { "eq": 0 } }],
            } }),
        ),
    ];
    for (name, arguments) in calls {
        let (worked, text) = call(&mut server, name, arguments);
        assert!(!worked && text.contains(REASON), "{name}: {text}");
    }
    is_broken.store(false, Ordering::Relaxed);
    let (worked, text) = call(&mut server, "tickora_reset", json!({}));
    assert!(worked, "{text}");
    let (worked, text) = call(&mut server, "tickora_step", json!({}));
    assert!(worked, "{text}");
}

#[test]
fn a_level_that_breaks_while_the_server_runs_fails_the_reset_and_keeps_the_game() {
    let is_broken = Arc::new(AtomicBool::new(false));
    let mut server = server(&is_broken);
    assert!(call(&mut server, "tickora_step", json!({})).0);
    is_broken.store(true, Ordering::Relaxed);
    let (worked, text) = call(&mut server, "tickora_reset", json!({}));
    assert!(!worked && text.contains(REASON), "{text}");
    let (worked, text) = call(&mut server, "tickora_state_hash", json!({}));
    assert!(worked && text.contains("\"tick\":1"), "{text}");
}
