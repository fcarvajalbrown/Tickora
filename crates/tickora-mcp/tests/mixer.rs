mod support;

use serde_json::{Value, json};
use support::{Client, Era, Folder};

fn call(client: &mut Client, tool: &str, arguments: Value) -> Value {
    client.call(Era::Modern, tool, arguments)
}

#[test]
fn listen_hears_the_mix_of_the_sliders_and_leaves_the_game_alone() {
    let folder = Folder::new("mixer");
    let mut client = Client::start(env!("CARGO_BIN_EXE_tickora-mcp"), &[], &folder.path());
    let step = json!({ "ticks": 30, "inputs": [{ "type": "spawn" }] });
    call(&mut client, "tickora_step", step);
    let state = |client: &mut Client| {
        call(client, "tickora_state_hash", json!({}))["structuredContent"].clone()
    };
    let before = state(&mut client);
    let mut listen = |arguments: Value| {
        let heard = call(&mut client, "tickora_listen", arguments);
        heard["structuredContent"].clone()
    };
    let full = listen(json!({}));
    assert!(full["analysis"].is_object(), "{full}");
    let others = listen(json!({ "levels": { "music": 0, "voices": 0 } }));
    assert_eq!(others["hash"], full["hash"]);
    assert_eq!(others["analysis"], full["analysis"]);
    let half = listen(json!({ "levels": { "effects": 5 } }));
    let loudness = |heard: &Value| heard["left"]["rms_dbfs"].as_f64().unwrap();
    let dropped = loudness(&full) - loudness(&half);
    assert!((dropped - 12.04).abs() < 0.1, "{dropped}");
    let silent = listen(json!({ "levels": { "effects": 0 }, "describe": false }));
    assert_eq!(silent["left"]["rms_dbfs"], Value::Null);
    let with_headphones = json!({ "headphones": true, "describe": false });
    let worn = listen(with_headphones.clone());
    assert_ne!(worn["hash"], full["hash"]);
    assert_eq!(worn["hash"], listen(with_headphones)["hash"]);
    assert_eq!(worn["clipped"], 0, "{worn}");
    assert_eq!(listen(json!({ "headphones": false }))["hash"], full["hash"]);
    let refused = call(
        &mut client,
        "tickora_listen",
        json!({ "levels": { "effects": 11 } }),
    );
    assert_eq!(refused["isError"], true, "{refused}");
    assert_eq!(state(&mut client), before);
}
