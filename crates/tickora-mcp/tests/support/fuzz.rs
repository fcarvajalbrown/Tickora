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

const PATHS: [&str; 18] = [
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

fn fitting(rng: &mut Rng, key: &str, schema: &Value) -> Value {
    if rng.chance(1, 12) {
        return junk(rng, 3);
    }
    match key {
        "path" | "sheet" => return json!(pick(rng, &PATHS)),
        "ticks" | "from" | "to" | "tick" => return json!(rng.below(SHORT_RUN)),
        "scenario" => return scenario(rng),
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
    let arguments = arguments(rng, &tool["inputSchema"]);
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

fn write_bent(rng: &mut Rng, folder: &Path) {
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
    for case in 0..cases {
        if case % 25 == 0 {
            write_bent(&mut rng, &folder.path());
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
    folder.assert_nothing_escaped();
}
