use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::{Client, Era, Folder};

const KEYWORDS: [&str; 11] = [
    "type",
    "description",
    "properties",
    "required",
    "additionalProperties",
    "items",
    "minItems",
    "maxItems",
    "enum",
    "minimum",
    "maximum",
];

const TYPES: [&str; 7] = [
    "object", "array", "string", "integer", "number", "boolean", "null",
];

pub fn output_schemas(tools: &Value) -> BTreeMap<String, Value> {
    tools
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| {
            let name = tool["name"].as_str().unwrap().to_string();
            let schema = tool
                .get("outputSchema")
                .unwrap_or_else(|| panic!("{name} has no outputSchema"));
            check_schema(schema, &name);
            assert_eq!(schema["type"], "object", "{name}");
            (name, schema.clone())
        })
        .collect()
}

fn types(schema: &Value) -> Vec<&str> {
    match &schema["type"] {
        Value::String(name) => vec![name],
        Value::Array(names) => names.iter().map(|name| name.as_str().unwrap()).collect(),
        Value::Null => TYPES.to_vec(),
        other => panic!("bad type {other}"),
    }
}

fn check_schema(schema: &Value, at: &str) {
    let map = schema
        .as_object()
        .unwrap_or_else(|| panic!("{at} is not a schema"));
    for key in map.keys() {
        assert!(KEYWORDS.contains(&key.as_str()), "{at} uses {key}");
    }
    for name in types(schema) {
        assert!(TYPES.contains(&name), "{at} has the type {name}");
    }
    let properties = schema["properties"].as_object();
    for name in schema["required"].as_array().into_iter().flatten() {
        let name = name.as_str().unwrap();
        assert!(
            properties.is_some_and(|properties| properties.contains_key(name)),
            "{at} requires {name} without describing it"
        );
    }
    for (name, inner) in properties.into_iter().flatten() {
        check_schema(inner, &format!("{at}.{name}"));
    }
    for key in ["items", "additionalProperties"] {
        if let Some(inner) = schema.get(key) {
            check_schema(inner, &format!("{at}.{key}"));
        }
    }
}

fn is_type(value: &Value, name: &str) -> bool {
    match name {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "integer" => value.is_i64() || value.is_u64(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        _ => value.is_null(),
    }
}

pub fn validate(schema: &Value, value: &Value, at: &str) -> Result<(), String> {
    if !types(schema).iter().any(|name| is_type(value, name)) {
        return Err(format!("{at}: {value} is not {}", schema["type"]));
    }
    if let Some(choices) = schema["enum"].as_array()
        && !choices.contains(value)
    {
        return Err(format!("{at}: {value} is not one of {choices:?}"));
    }
    if let Some(number) = value.as_f64() {
        let low = schema["minimum"].as_f64().unwrap_or(f64::NEG_INFINITY);
        let high = schema["maximum"].as_f64().unwrap_or(f64::INFINITY);
        if number < low || number > high {
            return Err(format!("{at}: {value} is out of range"));
        }
    }
    if let Some(items) = value.as_array() {
        let count = items.len() as u64;
        if count < schema["minItems"].as_u64().unwrap_or(0)
            || count > schema["maxItems"].as_u64().unwrap_or(u64::MAX)
        {
            return Err(format!("{at}: has {count} items"));
        }
        if let Some(inner) = schema.get("items") {
            for (index, item) in items.iter().enumerate() {
                validate(inner, item, &format!("{at}[{index}]"))?;
            }
        }
    }
    let Some(object) = value.as_object() else {
        return Ok(());
    };
    for name in schema["required"].as_array().into_iter().flatten() {
        if !object.contains_key(name.as_str().unwrap()) {
            return Err(format!("{at}: lacks {name}"));
        }
    }
    let properties = schema["properties"].as_object();
    for (name, field) in object {
        let described = properties
            .and_then(|properties| properties.get(name))
            .or(schema.get("additionalProperties"));
        match described {
            Some(inner) => validate(inner, field, &format!("{at}.{name}"))?,
            None if properties.is_some() => return Err(format!("{at}: {name} is not described")),
            None => {}
        }
    }
    Ok(())
}

pub fn validate_result(
    schemas: &BTreeMap<String, Value>,
    tool: &str,
    result: &Value,
) -> Result<(), String> {
    let structured = &result["structuredContent"];
    validate(&schemas[tool], structured, tool)?;
    let text = result["content"]
        .as_array()
        .and_then(|content| content.last())
        .and_then(|block| block["text"].as_str())
        .ok_or("the result has no text block")?;
    let repeated: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if &repeated != structured {
        return Err(format!("{tool}: the text block differs from the result"));
    }
    Ok(())
}

const NEEDS_A_GAME_OR_AN_EDITOR: [&str; 7] = [
    "tickora_debug",
    "tickora_bring_back",
    "tickora_new_project",
    "tickora_delete_file",
    "tickora_set_project",
    "tickora_play",
    "tickora_package",
];

pub fn real_results_match(binary: &str, args: &[&str], host: &str, input: Value) {
    let audio_scenario = json!({
        "host": host,
        "seed": 1,
        "inputs": [{ "at": 0, "inputs": [input] }],
        "run_to": 5,
        "expect": [
            { "at": 5, "entities": { "min": 0 } },
            { "at": 5, "state_hash": "1" },
            { "at": 5, "component": "missing", "count": { "eq": 1 } },
            { "at": 5, "audio": [0, 5], "channel": "left", "peak_dbfs": { "max": 0 } },
            { "at": 5, "audio": [0, 5], "loudness_lufs": { "max": 0 } },
            { "at": 5, "screenshot": "goldens/none", "width": 32, "height": 32 },
        ],
    });
    let calls = [
        ("tickora_state_hash", json!({})),
        ("tickora_listen", json!({})),
        ("tickora_step", json!({ "ticks": 90, "inputs": [input] })),
        ("tickora_list_components", json!({})),
        ("tickora_query", json!({ "components": [] })),
        ("tickora_query", json!({ "components": [], "limit": 0 })),
        ("tickora_get_entity", json!({ "index": 0, "generation": 0 })),
        ("tickora_creatures", json!({})),
        ("tickora_screenshot", json!({ "viewport": "top" })),
        (
            "tickora_screenshot",
            json!({ "viewport": "perspective", "width": 64, "height": 64, "path": "a.png" }),
        ),
        ("tickora_listen", json!({ "describe": false })),
        ("tickora_listen", json!({ "from": 1, "to": 2 })),
        (
            "tickora_listen",
            json!({ "path": "a.wav", "sheet": "sheet.png" }),
        ),
        ("tickora_save_log", json!({ "path": "a.tkil" })),
        (
            "tickora_load_session",
            json!({ "path": "a.tkil", "tick": 3 }),
        ),
        ("tickora_load_session", json!({ "path": "a.tkil" })),
        ("tickora_save_game", json!({ "path": "a.tksave" })),
        ("tickora_load_game", json!({ "path": "a.tksave" })),
        (
            "tickora_export_scenario",
            json!({ "path": "a.json", "name": "a" }),
        ),
        ("tickora_run_scenario", json!({ "path": "a.json" })),
        (
            "tickora_run_scenario",
            json!({ "scenario": audio_scenario }),
        ),
        ("tickora_reset", json!({ "seed": u64::MAX.to_string() })),
        (
            "tickora_open_project",
            json!({ "path": "room", "create": "Room", "discard": true }),
        ),
        ("tickora_describe_kind", json!({})),
        ("tickora_describe_kind", json!({ "kind": "world" })),
        ("tickora_describe_kind", json!({ "kind": "mesh" })),
        ("tickora_describe_kind", json!({ "kind": "door" })),
        ("tickora_describe_kind", json!({ "kind": "note" })),
        ("tickora_describe_kind", json!({ "kind": "creature" })),
        ("tickora_describe_kind", json!({ "kind": "spot_light" })),
        (
            "tickora_level_picture",
            json!({ "width": 64, "height": 64 }),
        ),
        (
            "tickora_set_level",
            json!({ "name": "Hall", "set": { "fog_density": 0.5 } }),
        ),
        ("tickora_set_level", json!({ "name": "Hall" })),
        ("tickora_read_script", json!({})),
        (
            "tickora_set_event",
            json!({
                "when": "started", "once": true,
                "do": [{ "say": "Run." }, { "wait": 1.5 }, { "object": "level", "action": "lose" }],
            }),
        ),
        ("tickora_read_script", json!({})),
        ("tickora_check", json!({})),
        ("tickora_read_material", json!({})),
        (
            "tickora_set_material",
            json!({ "name": "rock", "set": { "rough": 0.3, "color": [1, 0.5, 0.5] } }),
        ),
        ("tickora_read_material", json!({ "name": "rock" })),
        ("tickora_read_item", json!({})),
        (
            "tickora_set_item",
            json!({ "name": "fuse", "set": { "label": "fuse", "model": "meshes/a.glb" } }),
        ),
        ("tickora_read_item", json!({ "name": "fuse" })),
        ("tickora_read_meter", json!({})),
        (
            "tickora_set_meter",
            json!({ "name": "fear", "set": { "label": "Fear" } }),
        ),
        ("tickora_read_meter", json!({ "name": "fear" })),
        (
            "tickora_rename",
            json!({ "what": "item", "name": "fuse", "to": "old_fuse" }),
        ),
        ("tickora_read_backups", json!({})),
        (
            "tickora_write_script",
            json!({ "text": "fn level_started(me, who) { if true { say(\"No.\"); } }" }),
        ),
        (
            "tickora_write_script",
            json!({
                "file": "graphs/doors.graph.json",
                "text": r#"{"format": "tickora-graph 0", "functions": {"slam": {"takes": [{"name": "door", "kind": "object"}]}}}"#,
            }),
        ),
        (
            "tickora_change_function",
            json!({ "file": "graphs/doors.graph.json", "function": "slam", "rename_to": "bang" }),
        ),
        ("tickora_check", json!({})),
        (
            "tickora_place_object",
            json!({
                "kind": "point_light", "at": [300, 0, 150.5], "turn": [0, 90, 0],
                "name": "Lamp", "folder": "Lights", "set": { "intensity": 4 },
            }),
        ),
        ("tickora_list_objects", json!({})),
        (
            "tickora_list_objects",
            json!({ "folder": "Lights", "limit": 0 }),
        ),
        (
            "tickora_level_picture",
            json!({ "width": 64, "height": 64, "path": "level.png" }),
        ),
        ("tickora_undo", json!({})),
        ("tickora_redo", json!({})),
        ("tickora_new_level", json!({ "name": "Yard" })),
        (
            "tickora_new_level",
            json!({ "name": "Zone", "copy_of": "levels/main.level.json" }),
        ),
    ];
    let folder = Folder::new(&format!("schemas-{host}"));
    for era in [
        Era::Modern,
        Era::Legacy("2025-11-25"),
        Era::Legacy("2025-06-18"),
    ] {
        let mut client = Client::start(binary, args, &folder.path());
        client.open(era);
        let listed = client.request(era, "tools/list", json!({}));
        let schemas = output_schemas(&listed["tools"]);
        let mut called = BTreeSet::new();
        for (tool, arguments) in &calls {
            let result = client.call(era, tool, arguments.clone());
            assert_eq!(result["isError"], false, "{tool} {arguments}: {result}");
            validate_result(&schemas, tool, &result)
                .unwrap_or_else(|e| panic!("{era:?} {tool} {arguments}: {e}"));
            called.insert(tool.to_string());
        }
        let listed = client.call(era, "tickora_list_objects", json!({}));
        let id = &listed["structuredContent"]["objects"][0]["id"];
        for (tool, arguments) in [
            ("tickora_set_object", json!({ "id": id, "at": [1, 2, 3] })),
            (
                "tickora_copy_objects",
                json!({ "ids": [id], "move_by": [0, 0, 5] }),
            ),
            (
                "tickora_set_object",
                json!({ "ids": [id], "move_by": [0, 0, 5] }),
            ),
            ("tickora_delete_object", json!({ "ids": [id] })),
            ("tickora_undo", json!({})),
            ("tickora_delete_object", json!({ "id": id })),
            ("tickora_save_project", json!({})),
        ] {
            let result = client.call(era, tool, arguments);
            assert_eq!(result["isError"], false, "{tool}: {result}");
            validate_result(&schemas, tool, &result)
                .unwrap_or_else(|e| panic!("{era:?} {tool}: {e}"));
            called.insert(tool.to_string());
        }
        std::fs::remove_dir_all(folder.path().join("room")).unwrap();
        called.extend(NEEDS_A_GAME_OR_AN_EDITOR.map(str::to_string));
        assert_eq!(called, schemas.keys().cloned().collect());
        assert!(client.finish().success());
    }
}
