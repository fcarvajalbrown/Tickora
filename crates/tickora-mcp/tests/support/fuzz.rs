use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde_json::{Map, Value, json};
use tickora_core::rng::Rng;

use super::schema::{output_schemas, validate_result};
use super::{Client, Era, Folder, modern_meta};

const METHODS: [&str; 8] = [
    "initialize",
    "ping",
    "server/discover",
    "tools/list",
    "tools/call",
    "notifications/initialized",
    "resources/list",
    "",
];

const PATHS: [&str; 19] = [
    "game",
    "good.tkil",
    "good.json",
    "bent.tkil",
    "bent.json",
    "new/file.tkil",
    "new/file.json",
    "frame.png",
    "good.json/below.png",
    "new",
    "",
    ".",
    "../escaped.json",
    "new/../../escaped.tkil",
    "/escaped.json",
    "C:\\escaped.json",
    "CON",
    "good.json:stream",
    "a\0b",
];

const TEXTS: [&str; 10] = [
    "",
    "position",
    "18446744073709551616",
    "-1",
    "top 0 0 256",
    "perspective 1e308 nan inf 0 0 0 90",
    "perspective -9e99 9e99 1e300 89 1e30 0 170",
    "\u{0}\u{7f}\u{feff}",
    "\u{1f3ae}\u{202e}",
    "{\"type\":\"spawn\"}",
];

const LEVELS: [&str; 5] = [
    "levels/good.level.json",
    "levels/good.level.json",
    "levels/good.level.json",
    "levels/main.level.json",
    "../levels/good.level.json",
];

const KINDS: [&str; 7] = [
    "mesh",
    "point_light",
    "spot_light",
    "area",
    "start",
    "prefab",
    "world",
];

const IDS: [&str; 4] = ["mesh-aaaa", "point_light-bbbb", "start-cccc", "mesh-gone"];

const SETTINGS: [&str; 6] = [
    "intensity",
    "color",
    "scale",
    "fog_density",
    "fog_end",
    "mesh",
];

const GOOD_LEVEL: &str = r#"{"format": "tickora-level 0", "name": "Good", "objects": [
  {"id": "mesh-aaaa", "kind": "mesh", "at": [0, 0, 0], "set": {"mesh": "a.glb"}},
  {"id": "point_light-bbbb", "kind": "point_light", "folder": "Lights", "at": [9, 9, 9]},
  {"id": "start-cccc", "kind": "start", "at": [0, 0, 0]}]}"#;
const GOOD_PROJECT: &str = r#"{"format": "tickora-project 0", "name": "Good"}"#;

const EDITING_TOOLS: [&str; 25] = [
    "tickora_open_project",
    "tickora_list_objects",
    "tickora_describe_kind",
    "tickora_place_object",
    "tickora_set_object",
    "tickora_set_level",
    "tickora_new_level",
    "tickora_copy_objects",
    "tickora_delete_object",
    "tickora_undo",
    "tickora_redo",
    "tickora_save_project",
    "tickora_level_picture",
    "tickora_set_event",
    "tickora_read_script",
    "tickora_write_script",
    "tickora_check",
    "tickora_read_material",
    "tickora_set_material",
    "tickora_read_item",
    "tickora_set_item",
    "tickora_read_meter",
    "tickora_set_meter",
    "tickora_rename",
    "tickora_read_backups",
];

const NO_GAME_HAS_THIS_NAME: &str = "NO GAME";

const SHORT_RUN: u32 = 40;
const SEED_OFFSET: &str = "TICKORA_FUZZ_SEED";

fn pick<'a, T>(rng: &mut Rng, items: &'a [T]) -> &'a T {
    &items[rng.below(items.len() as u32) as usize]
}

fn number(rng: &mut Rng) -> Value {
    match rng.below(12) {
        0 => json!(0),
        1 => json!(-1),
        2 => json!(u64::MAX),
        3 => json!(i64::MIN),
        4 => json!(u32::MAX),
        5 => json!(1e308),
        6 => json!(-1e308),
        7 => json!(5e-324),
        8 => json!(0.5),
        9 => json!(1u64 << 53),
        _ => json!(rng.below(SHORT_RUN)),
    }
}

fn junk(rng: &mut Rng, depth: u32) -> Value {
    match rng.below(if depth == 0 { 6 } else { 8 }) {
        0 => Value::Null,
        1 => json!(rng.chance(1, 2)),
        2 | 3 => number(rng),
        4 => json!(pick(rng, &TEXTS)),
        5 => json!(pick(rng, &PATHS)),
        6 => (0..rng.below(4)).map(|_| junk(rng, depth - 1)).collect(),
        _ => {
            let mut map = Map::new();
            for _ in 0..rng.below(4) {
                map.insert(pick(rng, &TEXTS).to_string(), junk(rng, depth - 1));
            }
            Value::Object(map)
        }
    }
}

fn settings(rng: &mut Rng) -> Value {
    let mut map = Map::new();
    for _ in 0..rng.below(3) {
        let name = *pick(rng, &SETTINGS);
        let value = match rng.below(5) {
            0 => junk(rng, 2),
            1 => Value::Null,
            _ if name == "color" => json!([1, rng.below(3), 0.5]),
            _ if name == "mesh" => json!("meshes/new.glb"),
            _ => json!(1),
        };
        map.insert(name.to_string(), value);
    }
    Value::Object(map)
}

fn fitting(rng: &mut Rng, key: &str, schema: &Value) -> Value {
    if rng.chance(1, 12) {
        return junk(rng, 3);
    }
    match key {
        "path" | "sheet" => return json!(pick(rng, &PATHS)),
        "ticks" | "from" | "to" | "tick" => return json!(rng.below(SHORT_RUN)),
        "scenario" => return scenario(rng),
        "level" => return json!(pick(rng, &LEVELS)),
        "kind" => return json!(pick(rng, &KINDS)),
        "id" => return json!(pick(rng, &IDS)),
        "set" => return settings(rng),
        "ids" => return json!([pick(rng, &IDS), pick(rng, &IDS)]),
        "in_folder" => return json!(pick(rng, &["Lights", "Lights/", "Light", ""])),
        "at" | "turn" | "move_by" | "turn_by" | "about" => {
            return json!([rng.below(500), rng.below(500), 0.5]);
        }
        "camera" => return json!(pick(rng, &TEXTS)),
        _ => {}
    }
    if let Some(choices) = schema["oneOf"].as_array() {
        let choice = pick(rng, choices).clone();
        return fitting(rng, "", &choice);
    }
    if let Some(choices) = schema["enum"].as_array() {
        return pick(rng, choices).clone();
    }
    if let Some(only) = schema.get("const") {
        return only.clone();
    }
    match schema["type"].as_str() {
        Some("object") => arguments(rng, schema),
        Some("array") => {
            let least = schema["minItems"].as_u64().unwrap_or(0) as u32;
            let most = schema["maxItems"].as_u64().unwrap_or(3) as u32;
            let count = least + rng.below(most - least + 1);
            (0..count)
                .map(|_| fitting(rng, "", &schema["items"]))
                .collect()
        }
        Some("integer" | "number") => match rng.below(4) {
            0 => schema.get("minimum").cloned().unwrap_or(json!(0)),
            1 => schema.get("maximum").cloned().unwrap_or(json!(300)),
            2 => json!(schema["minimum"].as_i64().unwrap_or(0) + i64::from(rng.below(64))),
            _ => number(rng),
        },
        Some("boolean") => json!(rng.chance(1, 2)),
        Some("string") => json!(pick(rng, &TEXTS)),
        _ => junk(rng, 2),
    }
}

fn arguments(rng: &mut Rng, schema: &Value) -> Value {
    let mut map = Map::new();
    let required = schema["required"].as_array();
    for (name, inner) in schema["properties"].as_object().into_iter().flatten() {
        let needed = required.is_some_and(|names| names.contains(&json!(name)));
        if rng.chance(if needed { 19 } else { 6 }, 20) {
            map.insert(name.clone(), fitting(rng, name, inner));
        }
    }
    if rng.chance(1, 20) {
        map.insert(pick(rng, &TEXTS).to_string(), junk(rng, 2));
    }
    Value::Object(map)
}

fn scenario(rng: &mut Rng) -> Value {
    let run_to = rng.below(SHORT_RUN);
    let mut scenario = json!({
        "seed": number(rng),
        "run_to": run_to,
        "inputs": [{ "at": 0, "inputs": [] }],
        "expect": [
            { "at": run_to, "entities": { "min": 0 } },
            { "at": run_to, "audio": [0, run_to], "onsets": { "min": 0 } },
            { "at": run_to, "screenshot": pick(rng, &PATHS), "width": 32, "height": 32 },
        ],
    });
    if rng.chance(1, 2) {
        let key = *pick(rng, &["name", "host", "seed", "inputs", "expect", "extra"]);
        scenario[key] = junk(rng, 3);
    }
    if rng.chance(1, 2) {
        let index = rng.below(3) as usize;
        let key = *pick(
            rng,
            &["at", "entities", "audio", "onsets", "screenshot", "camera"],
        );
        if scenario["expect"][index].is_object() {
            scenario["expect"][index][key] = junk(rng, 3);
        }
    }
    scenario
}

fn tool_call(rng: &mut Rng, tools: &[Value]) -> (Value, String) {
    let tool = pick(rng, tools);
    let name = tool["name"].as_str().unwrap().to_string();
    let mut arguments = arguments(rng, &tool["inputSchema"]);
    if name == "tickora_open_project" && rng.chance(1, 2) {
        arguments = json!({ "path": "game", "discard": true });
    }
    if ["tickora_set_object", "tickora_delete_object"].contains(&name.as_str()) && rng.chance(1, 2)
    {
        let id = *pick(rng, &["mesh-aaaa", "point_light-bbbb", "start-cccc"]);
        arguments = json!({ "id": id });
        if name == "tickora_set_object" {
            arguments["name"] = json!(pick(rng, &TEXTS));
        }
        if rng.chance(1, 2) {
            arguments = json!({ "ids": [id, pick(rng, &IDS[..3])] });
            if name == "tickora_set_object" {
                arguments["move_by"] = json!([number(rng), 0, 0]);
            }
        }
    }
    if name == "tickora_copy_objects" && rng.chance(1, 2) {
        arguments = json!({ "ids": [pick(rng, &["mesh-aaaa", "point_light-bbbb", "start-cccc"])] });
    }
    if name == "tickora_new_level" && rng.chance(1, 2) {
        arguments = json!({ "name": format!("Room {}", rng.below(99)) });
    }
    if name == "tickora_set_level" && rng.chance(1, 2) {
        arguments = json!({ "name": pick(rng, &TEXTS) });
    }
    if name == "tickora_set_material" && rng.chance(1, 2) {
        arguments = json!({ "name": "rock", "set": { "rough": 0.5 } });
    }
    if name == "tickora_set_event" && rng.chance(1, 2) {
        let kept = *pick(rng, &TEXTS);
        let asked = if rng.chance(1, 4) {
            pick(rng, &TEXTS)
        } else {
            kept
        };
        let steps = json!([
            { "say": pick(rng, &TEXTS) },
            { "remember": kept },
            { "only_if": { "remembered": asked }, "otherwise": [{ "say": "a" }] },
            { "wait": rng.below(9) },
        ]);
        arguments = json!({ "when": "started", "do": steps });
    }
    if name == "tickora_place_object" && rng.chance(1, 2) {
        arguments = json!({ "kind": "trigger", "at": [rng.below(900), rng.below(900), 0] });
    }
    if name == "tickora_write_script" && rng.chance(1, 2) {
        arguments = json!({ "text": "fn by_hand(me, who) { if true { say(\"a\"); } }" });
    }
    if name == "tickora_new_project" {
        arguments["name"] = json!(NO_GAME_HAS_THIS_NAME);
    }
    if ["tickora_set_item", "tickora_set_meter"].contains(&name.as_str()) && rng.chance(1, 2) {
        let mut set = json!({ "label": pick(rng, &TEXTS), "model": "meshes/a.glb" });
        if name == "tickora_set_meter" {
            set = json!({ "label": "Fear", "to": rng.below(9) + 1 });
            if rng.chance(1, 2) {
                set["marks"] = junk(rng, 2);
            }
        }
        arguments = json!({ "name": "fear", "set": set });
    }
    if name == "tickora_rename" && rng.chance(4, 5) {
        let what = *pick(rng, &["item", "meter"]);
        arguments = json!({ "what": what, "name": "fear", "to": pick(rng, &["fear", "dread"]) });
        if rng.chance(3, 4) {
            let id = *pick(rng, &IDS[..3]);
            arguments = json!({ "what": "object", "name": id, "to": pick(rng, &KINDS) });
        }
    }
    if name == "tickora_level_picture" && rng.chance(1, 2) {
        let view = *pick(
            rng,
            &["lit", "lit_wireframe", "triangles", "culling", "cost"],
        );
        arguments = json!({ "width": 64, "height": 64, "view_mode": view });
        if rng.chance(1, 2) {
            arguments["look_at"] = json!([pick(rng, &IDS)]);
            arguments["outlines"] = json!(["collision", "triggers", "senses"]);
        }
    }
    if name == "tickora_read_backups" && rng.chance(1, 2) {
        arguments = json!({});
    }
    let mut params = json!({ "name": name, "arguments": arguments });
    if rng.chance(1, 2) {
        params["_meta"] = modern_meta();
    }
    let request =
        json!({ "jsonrpc": "2.0", "id": rng.below(9), "method": "tools/call", "params": params });
    (request, name)
}

fn odd_message(rng: &mut Rng) -> Value {
    let mut message = Map::new();
    let fields = [
        ("jsonrpc", json!("2.0")),
        ("id", json!(3)),
        ("method", json!(pick(rng, &METHODS))),
        ("params", json!({ "_meta": modern_meta() })),
    ];
    for (key, usual) in fields {
        match rng.below(8) {
            0 => {}
            1 => {
                message.insert(key.to_string(), junk(rng, 3));
            }
            _ => {
                message.insert(key.to_string(), usual);
            }
        }
    }
    if let Some(meta) = message
        .get_mut("params")
        .and_then(|params| params.get_mut("_meta"))
        .and_then(Value::as_object_mut)
        && rng.chance(1, 3)
    {
        let key = meta.keys().next().unwrap().clone();
        meta.insert(key, junk(rng, 1));
    }
    Value::Object(message)
}

fn bend(rng: &mut Rng, bytes: &mut Vec<u8>) {
    for _ in 0..=rng.below(3) {
        if bytes.is_empty() {
            return;
        }
        let at = rng.below(bytes.len() as u32) as usize;
        match rng.below(4) {
            0 => bytes[at] ^= 1 << rng.below(8),
            1 => bytes.insert(at, rng.next_u32() as u8),
            2 => bytes.truncate(at),
            _ => {
                bytes.remove(at);
            }
        }
    }
}

fn one_line(bytes: Vec<u8>) -> Vec<u8> {
    bytes.into_iter().filter(|&byte| byte != b'\n').collect()
}

fn noise(rng: &mut Rng) -> Vec<u8> {
    let length = rng.below(200);
    match rng.below(3) {
        0 => (0..length).map(|_| rng.next_u32() as u8).collect(),
        1 => (0..length)
            .map(|_| *pick(rng, br#"{}[]",:\0123eE+-.truefalsnl "#))
            .collect(),
        _ => {
            let opening = *pick(rng, &["[", "{\"a\":", "\"", "1"]);
            opening.repeat(20_000).into_bytes()
        }
    }
}

fn check_shape(reply: &Value) -> Result<(), String> {
    if reply["jsonrpc"] != "2.0" || reply.get("id").is_none() {
        return Err(format!("{reply} is not a JSON-RPC response"));
    }
    if reply.get("result").is_some() == reply.get("error").is_some() {
        return Err(format!("{reply} needs either a result or an error"));
    }
    if let Some(error) = reply.get("error")
        && !(error["code"].is_i64() && error["message"].is_string())
    {
        return Err(format!("{error} is not a JSON-RPC error"));
    }
    Ok(())
}

fn write_project(rng: &mut Rng, folder: &Path) {
    let game = folder.join("game");
    fs::create_dir_all(game.join("levels")).unwrap();
    for (file, good) in [
        ("tickora.json", GOOD_PROJECT),
        ("levels/good.level.json", GOOD_LEVEL),
    ] {
        let mut bytes = good.as_bytes().to_vec();
        if rng.chance(1, 5) {
            bend(rng, &mut bytes);
        }
        fs::write(game.join(file), bytes).unwrap();
    }
}

fn write_bent(rng: &mut Rng, folder: &Path) {
    write_project(rng, folder);
    for (good, bent) in [
        ("kept/good.tkil", "bent.tkil"),
        ("kept/good.txt", "bent.txt"),
        ("kept/good.json", "bent.json"),
    ] {
        let mut bytes = fs::read(folder.join(good)).unwrap();
        if rng.chance(2, 3) {
            bend(rng, &mut bytes);
        }
        fs::write(folder.join(bent), bytes).unwrap();
        fs::copy(folder.join(good), folder.join(good.replace("kept/", ""))).unwrap();
    }
}

pub fn server_survives(binary: &str, args: &[&str], name: &str, seed: u64, cases: usize) {
    let offset: u64 = std::env::var(SEED_OFFSET).map_or(0, |text| text.parse().unwrap());
    let seed = seed + offset;
    let folder = Folder::new(&format!("fuzz-{name}"));
    let mut client = Client::start(binary, args, &folder.path());
    let era = Era::Legacy("2025-11-25");
    client.open(era);
    let listed = client.request(era, "tools/list", json!({}));
    let schemas = output_schemas(&listed["tools"]);
    let tools = listed["tools"].as_array().unwrap();
    for (tool, arguments) in [
        ("tickora_step", json!({ "ticks": 12 })),
        ("tickora_save_log", json!({ "path": "kept/good.tkil" })),
        (
            "tickora_export_scenario",
            json!({ "path": "kept/good.json" }),
        ),
    ] {
        assert_eq!(client.call(era, tool, arguments)["isError"], false);
    }

    let mut rng = Rng::from_seed(seed);
    let (mut answered, mut accepted) = (0, 0);
    let mut worked = BTreeSet::new();
    for case in 0..cases {
        if case % 25 == 0 {
            write_bent(&mut rng, &folder.path());
            let game = json!({ "path": "game", "discard": true });
            client.extend_time_limit();
            let opened = client.call(era, "tickora_open_project", game);
            if opened["isError"] == false {
                worked.insert("tickora_open_project".to_string());
            }
            let start = json!({ "kind": "start", "at": [0, 0, 0] });
            for _ in 0..3 {
                client.call(era, "tickora_place_object", start.clone());
            }
            for _ in 0..2 {
                client.call(era, "tickora_undo", json!({}));
            }
        }
        let (line, tool) = match rng.below(10) {
            0 => (noise(&mut rng), None),
            1 | 2 => (odd_message(&mut rng).to_string().into_bytes(), None),
            3 | 4 => {
                let mut bytes = tool_call(&mut rng, tools).0.to_string().into_bytes();
                bend(&mut rng, &mut bytes);
                (bytes, None)
            }
            _ => {
                let (request, tool) = tool_call(&mut rng, tools);
                (request.to_string().into_bytes(), Some(tool))
            }
        };
        let line = one_line(line);
        let shown = String::from_utf8_lossy(&line[..line.len().min(2_000)]).into_owned();
        let fail = |problem: String| -> ! {
            panic!("{name} seed {seed} case {case}: {problem}\nsent: {shown}")
        };
        client.extend_time_limit();
        client.send(&line);
        let sync = format!("sync-{case}");
        client.send(
            json!({ "jsonrpc": "2.0", "id": sync, "method": "ping" })
                .to_string()
                .as_bytes(),
        );
        let first = client.receive().unwrap_or_else(|e| fail(e));
        if first["id"] == sync.as_str() {
            if tool.is_some() {
                fail("the tool call got no reply".to_string());
            }
            continue;
        }
        answered += 1;
        check_shape(&first).unwrap_or_else(|e| fail(e));
        if let Some(tool) = tool {
            if first["result"]["isError"] == false {
                accepted += 1;
                worked.insert(tool.clone());
                validate_result(&schemas, &tool, &first["result"]).unwrap_or_else(|e| fail(e));
            } else if first["result"]["isError"] != true {
                fail(format!("{first} is not a tool result"));
            }
        }
        let second = client.receive().unwrap_or_else(|e| fail(e));
        if second["id"] != sync.as_str() {
            fail(format!("one message got the extra reply {second}"));
        }
    }
    assert!(client.finish().success());
    assert!(
        answered > cases / 2 && accepted > cases / 20,
        "{answered} answered, {accepted} accepted"
    );
    let never: Vec<&str> = EDITING_TOOLS
        .into_iter()
        .filter(|tool| !worked.contains(*tool))
        .collect();
    assert!(
        offset > 0 || never.is_empty(),
        "{name} seed {seed}: {never:?} never worked"
    );
    folder.assert_nothing_escaped();
}
