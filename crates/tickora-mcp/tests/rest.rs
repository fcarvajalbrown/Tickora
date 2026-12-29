mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use support::schema::{output_schemas, validate_result};
use support::{Client, Era, Folder};

const SERVER: &str = env!("CARGO_BIN_EXE_tickora-mcp");
const LEVEL: &str = "levels/main.level.json";
const YARD: &str = "levels/yard.level.json";
const RAG: &str = "items/rag.item.json";
const CLOTH: &str = "items/cloth.item.json";

struct Agent {
    client: Client,
    schemas: BTreeMap<String, Value>,
}

impl Agent {
    fn start(root: &Path) -> Agent {
        let mut client = Client::start(SERVER, &[], root);
        let listed = client.request(Era::Modern, "tools/list", json!({}));
        let schemas = output_schemas(&listed["tools"]);
        Agent { client, schemas }
    }

    fn done(&mut self, tool: &str, arguments: Value) -> Value {
        let result = self.client.call(Era::Modern, tool, arguments);
        assert_eq!(result["isError"], false, "{tool}: {result}");
        validate_result(&self.schemas, tool, &result).unwrap_or_else(|why| panic!("{why}"));
        result["structuredContent"].clone()
    }

    fn refused(&mut self, tool: &str, arguments: Value) -> String {
        let result = self.client.call(Era::Modern, tool, arguments);
        assert_eq!(result["isError"], true, "{tool}: {result}");
        result["content"][0]["text"].as_str().unwrap().to_string()
    }

    fn places(&mut self, object: Value) -> Value {
        self.done("tickora_place_object", object)["object"]["id"].clone()
    }

    fn at(&mut self, id: &Value) -> Value {
        let listed = self.done("tickora_list_objects", json!({}));
        let objects = listed["objects"].as_array().unwrap();
        let object = objects.iter().find(|object| object["id"] == *id);
        object.unwrap()["at"].clone()
    }
}

fn repository(part: &str) -> PathBuf {
    let own = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    own.join("../..").join(part)
}

fn copy_all(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_all(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

#[test]
fn an_item_gets_a_new_name_everywhere_in_one_step() {
    let folder = Folder::new("rest-rename");
    let mut agent = Agent::start(&folder.path());
    agent.done("tickora_open_project", json!({ "create": "Room" }));
    let rag = json!({ "name": "rag", "set": { "label": "rag", "model": "a.glb" } });
    agent.done("tickora_set_item", rag);
    agent.places(json!({ "kind": "item", "at": [0, 0, 0], "set": { "item": "rag" } }));
    let script = "fn found(me, who) {\n    give(\"rag\", 1);\n}\n";
    agent.done("tickora_write_script", json!({ "text": script }));
    agent.done("tickora_save_project", json!({}));

    let to = |name: &str| json!({ "what": "item", "name": "rag", "to": name });
    let why = agent.refused("tickora_rename", to("Wet Rag"));
    assert!(why.contains("small letters"), "{why}");
    let renamed = agent.done("tickora_rename", to("cloth"));
    assert_eq!(renamed["step"], "Rename rag to cloth");
    let files = [CLOTH, RAG, LEVEL, "levels/main.rhai"];
    assert_eq!(renamed["changed"], json!(files));
    assert_eq!(renamed["by_hand"], json!([]));
    let listed = agent.done("tickora_list_objects", json!({}));
    assert_eq!(listed["objects"][0]["set"]["item"], "cloth");
    let read = agent.done("tickora_read_script", json!({}));
    let text = read["text"].as_str().unwrap();
    assert!(text.contains("give(\"cloth\", 1)"), "{read}");

    let on_disk = |file: &str| folder.path().join(file).exists();
    for is_new in [true, false, true] {
        agent.done("tickora_save_project", json!({}));
        assert_eq!((on_disk(CLOTH), on_disk(RAG)), (is_new, !is_new));
        let next = if is_new {
            "tickora_undo"
        } else {
            "tickora_redo"
        };
        agent.done(next, json!({}));
    }
}

#[test]
fn an_arrival_gets_a_new_name_and_the_exit_of_the_other_level_follows() {
    let folder = Folder::new("rest-arrival");
    let mut agent = Agent::start(&folder.path());
    agent.done("tickora_open_project", json!({ "create": "Room" }));
    agent.done("tickora_new_level", json!({ "name": "Yard" }));
    let stairs = json!({ "level": LEVEL, "kind": "arrival", "at": [0, 0, 0], "name": "Stairs" });
    agent.places(stairs);
    let exit = json!({
        "level": YARD, "kind": "exit", "at": [0, 0, 0],
        "set": { "leads_to": LEVEL, "arrives_at": "Stairs" },
    });
    agent.places(exit);
    let to = |name: &str| json!({ "what": "object", "level": LEVEL, "name": name, "to": "Ladder" });
    let why = agent.refused("tickora_rename", to("Lift"));
    assert!(why.contains("Lift"), "{why}");
    let renamed = agent.done("tickora_rename", to("Stairs"));
    assert_eq!(renamed["step"], "Rename Stairs to Ladder");
    assert_eq!(renamed["changed"], json!([LEVEL, YARD]));
    let yard = json!({ "level": YARD });
    let listed = agent.done("tickora_list_objects", yard.clone());
    assert_eq!(listed["objects"][0]["set"]["arrives_at"], "Ladder");
    agent.done("tickora_undo", json!({}));
    let listed = agent.done("tickora_list_objects", yard);
    assert_eq!(listed["objects"][0]["set"]["arrives_at"], "Stairs");
}

#[test]
fn a_rename_names_what_it_could_not_follow() {
    let folder = Folder::new("rest-left");
    let old = "levels/old.level.json";
    let shared = "scripts/doors.rhai";
    let level = |name: &str, objects: &str| {
        format!(r#"{{"format": "tickora-level 0", "name": "{name}", "objects": [{objects}]}}"#)
    };
    let arrivals = r#"{"id": "arrival-a", "kind": "arrival", "name": "Stairs", "at": [0, 0, 0]},
        {"id": "arrival-b", "kind": "arrival", "name": "Ladder", "at": [0, 0, 0]}"#;
    let letters = r##"{"id": "tiles-a", "kind": "tiles", "at": [0, 0, 0], "set": {"rows": ["#S#"]}},
        {"id": "exit-b", "kind": "exit", "at": [0, 0, 0],
         "set": {"leads_to": "levels/main.level.json", "arrives_at": "Stairs"}}"##;
    let rag = r#"{"format": "tickora-item 0", "label": "rag", "model": "a.glb"}"#;
    let own = "fn found(me, who) {\n    give(\"ra\" + \"g\", 1);\n}\n";
    let doors = "fn opens(me, who) {\n    give(`rag`, 1);\n    object(`Stairs`).open();\n}\n";
    for (file, text) in [
        (LEVEL, level("Main", arrivals)),
        (old, level("Old", letters)),
        (RAG, rag.to_string()),
        ("levels/main.rhai", own.to_string()),
        (shared, doors.to_string()),
    ] {
        let path = folder.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let mut agent = Agent::start(&folder.path());
    agent.done("tickora_open_project", json!({ "create": "Room" }));

    let item = json!({ "what": "item", "name": "rag", "to": "cloth" });
    let renamed = agent.done("tickora_rename", item);
    assert_eq!(renamed["by_hand"], json!(["levels/main.rhai", shared]));
    let beside = renamed["not_looked_at"].as_str().unwrap();
    for words in ["Rust", "recorded games", "saved games", "variables"] {
        assert!(beside.contains(words), "{beside}");
    }
    let arrival = json!({ "what": "object", "level": LEVEL, "name": "Stairs", "to": "Ladder" });
    let renamed = agent.done("tickora_rename", arrival);
    let other = format!("{LEVEL}: arrival-b is called Ladder too");
    assert_eq!(renamed["by_hand"], json!([other, old, shared]));
}

#[test]
fn objects_go_to_a_grid_of_the_size_that_is_asked_for() {
    let folder = Folder::new("rest-snap");
    let mut agent = Agent::start(&folder.path());
    agent.done("tickora_open_project", json!({ "create": "Room" }));
    let lamp = |at: Value| json!({ "kind": "point_light", "at": at });
    let one = agent.places(lamp(json!([104.9, -26, 5.2])));
    let other = agent.places(lamp(json!([13, 13, 13])));
    let ids = json!([one, other]);
    let snap = |size: Value| json!({ "ids": ids.clone(), "snap_to_grid": size });
    for bad in [json!(0), json!(-5), json!(1e9), json!("10")] {
        agent.refused("tickora_set_object", snap(bad));
    }
    let snapped = agent.done("tickora_set_object", snap(json!(10)));
    assert_eq!(snapped["step"], "Snap 2 objects");
    assert_eq!(agent.at(&one), json!([100, -30, 10]));
    assert_eq!(agent.at(&other), json!([10, 10, 10]));
    let again = agent.done("tickora_set_object", snap(json!(10)));
    assert_eq!(again["step"], Value::Null);
    let moved = json!({ "id": one, "move_by": [3, 0, 0], "snap_to_grid": 2.5 });
    agent.done("tickora_set_object", moved);
    assert_eq!(agent.at(&one), json!([102.5, -30, 10]));
    agent.done("tickora_undo", json!({}));
    agent.done("tickora_undo", json!({}));
    assert_eq!(agent.at(&one), json!([104.9, -26, 5.2]));
}

#[test]
fn every_view_of_the_editor_is_a_picture_of_its_own() {
    let folder = Folder::new("rest-views");
    copy_all(
        &repository("templates/starter/assets"),
        &folder.path().join("assets"),
    );
    fs::create_dir_all(folder.path().join("levels")).unwrap();
    fs::copy(
        repository("crates/tickora-level/tests/sample.level.json"),
        folder.path().join("levels/sample.level.json"),
    )
    .unwrap();
    let mut agent = Agent::start(&folder.path());
    agent.done("tickora_open_project", json!({ "create": "Sample" }));
    agent.places(json!({ "kind": "trigger", "at": [0, 0, 0] }));
    let shot = |more: Value| {
        let mut shot = json!({
            "location": [-420, 330, 230], "rotation": [-16, -38.8, 0], "fov": 75,
            "width": 320, "height": 180,
        });
        for (key, value) in more.as_object().unwrap() {
            shot[key] = value.clone();
        }
        shot
    };
    let mut seen = BTreeSet::new();
    for (view, has_a_legend) in [
        ("lit", false),
        ("unlit", false),
        ("wireframe", false),
        ("lit_wireframe", false),
        ("triangles", true),
        ("light_only", false),
        ("culling", true),
        ("cost", true),
    ] {
        let picture = agent.done("tickora_level_picture", shot(json!({ "view_mode": view })));
        assert_eq!(picture["view_mode"], view);
        let legend = picture["legend"].as_array().unwrap();
        assert_eq!(!legend.is_empty(), has_a_legend, "{view}");
        let is_new = seen.insert(picture["pixel_hash"].to_string());
        assert!(is_new, "{view} looks like another view");
    }
    let meshes = agent.done("tickora_list_objects", json!({ "kind": "mesh" }));
    let meshes = meshes["objects"].as_array().unwrap().iter();
    let meshes: Vec<Value> = meshes.map(|object| object["id"].clone()).collect();
    for more in [
        json!({ "outlines": ["triggers"] }),
        json!({ "outlines": ["collision"] }),
        json!({ "hide": meshes.clone() }),
    ] {
        let picture = agent.done("tickora_level_picture", shot(more.clone()));
        let is_new = seen.insert(picture["pixel_hash"].to_string());
        assert!(is_new, "{more} changes nothing");
    }
    let small = json!({ "look_at": [meshes[0]], "width": 64, "height": 64 });
    let near = agent.done("tickora_level_picture", small.clone());
    let whole = agent.done(
        "tickora_level_picture",
        json!({ "width": 64, "height": 64 }),
    );
    assert_ne!(near["camera"], whole["camera"]);
    let mut both = small;
    both["location"] = json!([0, 0, 0]);
    for wrong in [
        both,
        shot(json!({ "view_mode": "pretty" })),
        shot(json!({ "outlines": ["walls"] })),
        shot(json!({ "hide": ["mesh-gone"] })),
        shot(json!({ "culled_from": "perspective 0 0 0 0 0 0 90" })),
    ] {
        agent.refused("tickora_level_picture", wrong);
    }
    let listed = agent.done("tickora_list_objects", json!({ "kind": "mesh" }));
    assert_eq!(listed["total"], json!(meshes.len()));
}

#[test]
fn backups_are_read_and_none_comes_back_without_a_person() {
    let folder = Folder::new("rest-backups");
    let mut agent = Agent::start(&folder.path());
    agent.done("tickora_open_project", json!({ "create": "Room" }));
    agent.done("tickora_save_project", json!({}));
    let none = agent.done("tickora_read_backups", json!({}));
    assert_eq!(none["total"], 0);
    let before = fs::read_to_string(folder.path().join(LEVEL)).unwrap();
    agent.places(json!({ "kind": "point_light", "at": [0, 0, 0] }));
    agent.done("tickora_save_project", json!({}));

    let listed = agent.done("tickora_read_backups", json!({}));
    assert_eq!(listed["total"], 1);
    let backup = listed["backups"][0]["backup"].clone();
    assert_eq!(listed["backups"][0]["made"], "Before saving");
    let inside = agent.done("tickora_read_backups", json!({ "backup": backup }));
    let level = json!({ "file": LEVEL, "now": "different", "objects": 0, "objects_now": 1 });
    assert_eq!(inside["files"], json!([level]));
    let file = json!({ "backup": backup, "file": LEVEL });
    let read = agent.done("tickora_read_backups", file);
    assert_eq!(read["text"], json!(before));
    for wrong in [
        json!({ "backup": "../.." }),
        json!({ "file": LEVEL }),
        json!({ "backup": backup, "file": "tickora.json" }),
    ] {
        agent.refused("tickora_read_backups", wrong);
    }

    let now = fs::read_to_string(folder.path().join(LEVEL)).unwrap();
    let why = agent.refused("tickora_bring_back", json!({ "backup": backup }));
    assert!(why.contains("nobody to ask"), "{why}");
    let after = fs::read_to_string(folder.path().join(LEVEL)).unwrap();
    assert_eq!(after, now);
}
