mod support;

use serde_json::json;
use support::{Client, Era, Folder, fuzz, handshake, schema};

const SERVER: &str = env!("CARGO_BIN_EXE_tickora-mcp");

#[test]
fn the_built_server_completes_a_handshake_in_both_eras() {
    handshake(SERVER, &[], "arena");
}

#[test]
fn real_results_match_the_output_schemas() {
    let spawn = json!({ "type": "spawn" });
    schema::real_results_match(SERVER, &[], "arena", spawn);
}

#[test]
fn versions_from_before_output_schemas_do_not_get_them() {
    for version in ["2025-03-26", "2024-11-05"] {
        let folder = Folder::new(&format!("old-{version}"));
        let mut client = Client::start(SERVER, &[], &folder.path());
        let era = Era::Legacy(version);
        client.open(era);
        let listed = client.request(era, "tools/list", json!({}));
        for tool in listed["tools"].as_array().unwrap() {
            assert!(tool.get("outputSchema").is_none(), "{tool}");
        }
    }
}

#[test]
fn malformed_messages_and_arguments_neither_crash_nor_hang_the_arena() {
    for seed in 1..=3 {
        fuzz::server_survives(SERVER, &[], "arena", seed, 2_500);
    }
}

#[test]
fn malformed_messages_and_arguments_neither_crash_nor_hang_the_lighting_room() {
    fuzz::server_survives(SERVER, &["--host", "lighting"], "lighting", 4, 2_500);
}

#[test]
fn every_file_argument_is_kept_inside_the_working_directory() {
    let folder = Folder::new("confined");
    let mut client = Client::start(SERVER, &[], &folder.path());
    let era = Era::Modern;
    client.call(era, "tickora_step", json!({ "ticks": 5 }));
    let absolute = |name: &str| folder.path().join(name).to_str().unwrap().to_string();
    let golden = |path: &str| {
        json!({ "scenario": { "seed": 1, "run_to": 0, "expect": [
            { "at": 0, "screenshot": path, "width": 32, "height": 32 },
        ] } })
    };
    for (tool, arguments) in [
        ("tickora_run_scenario", json!({ "path": "../a.json" })),
        (
            "tickora_run_scenario",
            json!({ "path": absolute("a.json") }),
        ),
        ("tickora_run_scenario", golden("../goldens")),
        ("tickora_run_scenario", golden(&absolute("goldens"))),
        ("tickora_screenshot", json!({ "path": "../a.png" })),
        ("tickora_screenshot", json!({ "path": absolute("a.png") })),
        ("tickora_listen", json!({ "path": "../a.wav" })),
        ("tickora_listen", json!({ "sheet": absolute("a.png") })),
        ("tickora_save_log", json!({ "path": "../a.tkil" })),
        ("tickora_load_session", json!({ "path": "../a.tkil" })),
        ("tickora_save_game", json!({ "path": "../a.tksave" })),
        ("tickora_load_game", json!({ "path": "../a.tksave" })),
        ("tickora_export_scenario", json!({ "path": "../a.json" })),
        (
            "tickora_open_project",
            json!({ "path": "..", "create": "A" }),
        ),
        (
            "tickora_open_project",
            json!({ "path": absolute("a"), "create": "A" }),
        ),
    ] {
        let result = client.call(era, tool, arguments.clone());
        assert_eq!(result["isError"], true, "{tool} {arguments}");
        let text = result["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("working directory"), "{tool}: {text}");
    }
    assert!(client.finish().success());
    folder.assert_nothing_escaped();
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
}
