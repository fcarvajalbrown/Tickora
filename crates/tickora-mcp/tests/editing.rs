mod support;

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use support::{Client, Era, Folder};

const SERVER: &str = env!("CARGO_BIN_EXE_tickora-mcp");
const ERA: Era = Era::Modern;
const LEVEL: &str = "levels/main.level.json";
const DOUBLE_LAMP: &str = r#"{"objects": [{"kind": "point_light", "at": [1.0, 2, 3],
  "id": "point_light-aaaa", "set": {"later": [1.50, null], "intensity": 1}}],
  "name": "By hand", "format": "tickora-level 0"}"#;

struct Editor(Client);

impl Editor {
    fn start(folder: &Path) -> Editor {
        Editor(Client::start(SERVER, &[], folder))
    }

    fn ask(&mut self, tool: &str, arguments: Value) -> Value {
        self.0.call(ERA, tool, arguments)
    }

    fn done(&mut self, tool: &str, arguments: Value) -> Value {
        let result = self.ask(tool, arguments);
        assert_eq!(result["isError"], false, "{tool}: {result}");
        result["structuredContent"].clone()
    }

    fn refused(&mut self, tool: &str, arguments: Value) -> String {
        let result = self.ask(tool, arguments);
        assert_eq!(result["isError"], true, "{tool}: {result}");
        result["content"][0]["text"].as_str().unwrap().to_string()
    }

    fn id_of(&mut self, tool: &str, arguments: Value) -> String {
        let id = self.done(tool, arguments)["object"]["id"].clone();
        id.as_str().unwrap().to_string()
    }
}

fn files_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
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

fn repository(part: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(part)
}

#[test]
fn an_undone_lamp_leaves_the_saved_file_byte_for_byte_as_it_was() {
    let folder = Folder::new("lamp");
    let mut editor = Editor::start(&folder.path());
    let opened = editor.done("tickora_open_project", json!({ "create": "Cellar" }));
    assert_eq!(opened["unsaved"], json!(["tickora.json", LEVEL]));
    assert!(files_in(&folder.path()).is_empty());
    editor.done("tickora_save_project", json!({}));
    let file = folder.path().join(LEVEL);
    let before = fs::read(&file).unwrap();

    let lamp = json!({ "kind": "point_light", "at": [300, 0, 150], "set": { "intensity": 4.6 } });
    let id = editor.id_of("tickora_place_object", lamp);
    let camera = "perspective 0 0 150 0 0 0 80";
    let result = editor.ask(
        "tickora_level_picture",
        json!({ "camera": camera, "width": 320, "height": 180 }),
    );
    assert_eq!(result["content"][0]["mimeType"], "image/png", "{result}");
    let picture = &result["structuredContent"];
    assert_eq!(picture["point_lights"], 1);
    assert_eq!(picture["marks"][0]["id"], json!(id));
    assert_eq!(picture["marks"][0]["pixel"], json!([160.0, 90.0]));
    assert_eq!(picture["camera"], camera);

    let undone = editor.done("tickora_undo", json!({}));
    assert_eq!(undone["unsaved"], json!([]));
    let saved = editor.done("tickora_save_project", json!({}));
    assert_eq!(saved["written"], json!([]));
    assert_eq!(fs::read(&file).unwrap(), before);

    editor.done("tickora_redo", json!({}));
    editor.done("tickora_save_project", json!({}));
    assert!(fs::read_to_string(&file).unwrap().contains(&id));
    editor.done("tickora_undo", json!({}));
    let saved = editor.done("tickora_save_project", json!({}));
    assert_eq!(saved["written"], json!([LEVEL]));
    assert_eq!(fs::read(&file).unwrap(), before);
    assert_eq!(files_in(&folder.path()), ["levels", "tickora.json"]);
    assert_eq!(files_in(&folder.path().join("levels")), ["main.level.json"]);
    assert!(editor.0.finish().success());
}

#[test]
fn a_lamp_shows_in_the_picture_and_undo_brings_the_first_picture_back() {
    let folder = Folder::new("starter-level");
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
    let mut editor = Editor::start(&folder.path());
    let opened = editor.done("tickora_open_project", json!({ "create": "Sample" }));
    assert_eq!(opened["first_level"], "levels/sample.level.json");
    assert_eq!(opened["unsaved"], json!(["tickora.json"]));
    let shot = json!({
        "location": [-420, 330, 230], "rotation": [-16, -38.8, 0], "fov": 75,
        "width": 320, "height": 180,
    });
    let before = editor.done("tickora_level_picture", shot.clone());
    assert_eq!(before["warnings"], json!([]));
    let lamp = json!({ "kind": "point_light", "at": [-100, 100, 150], "set": { "intensity": 20 } });
    editor.done("tickora_place_object", lamp);
    let lit = editor.done("tickora_level_picture", shot.clone());
    assert_ne!(lit["pixel_hash"], before["pixel_hash"]);
    editor.done("tickora_undo", json!({}));
    let after = editor.done("tickora_level_picture", shot.clone());
    assert_eq!(after["pixel_hash"], before["pixel_hash"]);

    fs::write(folder.path().join("assets/manifest.json"), "{").unwrap();
    let broken = editor.done("tickora_level_picture", shot);
    let warnings = broken["warnings"].to_string();
    assert!(warnings.contains("manifest.json"), "{warnings}");
}

#[test]
fn a_change_is_one_step_and_a_refused_one_changes_nothing() {
    let folder = Folder::new("steps");
    let mut editor = Editor::start(&folder.path());
    let error = editor.refused("tickora_list_objects", json!({}));
    assert!(error.contains("tickora_open_project"), "{error}");
    editor.done("tickora_open_project", json!({ "create": "Steps" }));
    let lamp = json!({ "kind": "point_light", "at": [0, 0, 0], "folder": "Lights/Up" });
    let id = editor.id_of("tickora_place_object", lamp);
    editor.done(
        "tickora_place_object",
        json!({ "kind": "start", "at": [0, 0, 0] }),
    );
    let placed = editor.done("tickora_list_objects", json!({}));

    for (arguments, said) in [
        (
            json!({ "id": id, "name": "New", "set": { "intensity": -1 } }),
            "intensity",
        ),
        (
            json!({ "id": id, "name": "New", "set": { "strength": 1 } }),
            "strength",
        ),
        (json!({ "id": id, "at": [1, 2] }), "three numbers"),
        (json!({ "id": id }), "nothing to change"),
        (json!({ "id": "mesh-gone", "name": "New" }), "mesh-gone"),
        (
            json!({ "id": id, "name": "New", "level": "levels/x.level.json" }),
            LEVEL,
        ),
    ] {
        let error = editor.refused("tickora_set_object", arguments);
        assert!(error.contains(said), "{error}");
    }
    for arguments in [
        json!({ "kind": "mesh", "at": [0, 0, 0] }),
        json!({ "kind": "mesh", "at": [0, 0, 0], "set": { "mesh": "../a.glb" } }),
        json!({ "kind": "lamp", "at": [0, 0, 0] }),
        json!({ "kind": "start" }),
    ] {
        editor.refused("tickora_place_object", arguments);
    }
    assert_eq!(editor.done("tickora_list_objects", json!({})), placed);

    let changed = editor.done(
        "tickora_set_object",
        json!({
            "id": id, "name": "Lamp", "at": [1.234, 2, 3],
            "set": { "intensity": 4, "color": [1, 0.5, 0] },
        }),
    );
    assert_eq!(changed["object"]["at"], json!([1.23, 2, 3]));
    assert_eq!(changed["object"]["set"]["intensity"], 4);
    let same = editor.done("tickora_set_object", json!({ "id": id, "name": "Lamp" }));
    assert_eq!(same["step"], Value::Null);
    let back = editor.done(
        "tickora_set_object",
        json!({ "id": id, "set": { "intensity": null } }),
    );
    assert_eq!(back["object"]["set"], json!({ "color": [1, 0.5, 0] }));
    editor.done("tickora_undo", json!({}));
    editor.done("tickora_undo", json!({}));
    assert_eq!(editor.done("tickora_list_objects", json!({})), placed);

    let world = json!({ "name": "Hall", "set": { "fog_density": 0.5 } });
    editor.done("tickora_set_level", world);
    let listed = editor.done(
        "tickora_list_objects",
        json!({ "folder": "Lights", "limit": 0 }),
    );
    assert_eq!(listed["world"], json!({ "fog_density": 0.5 }));
    assert_eq!(listed["name"], "Hall");
    assert_eq!(
        (&listed["total"], &listed["truncated"]),
        (&json!(1), &json!(true))
    );
    let deleted = editor.done("tickora_delete_object", json!({ "id": id }));
    assert_eq!(deleted["object"], Value::Null);
    editor.refused("tickora_delete_object", json!({ "id": id }));
    editor.done("tickora_undo", json!({}));
    let undone = editor.done("tickora_undo", json!({}));
    assert_eq!(undone["steps_to_redo"], 2);
    assert_eq!(editor.done("tickora_list_objects", json!({})), placed);
}

#[test]
fn a_hand_written_level_is_left_alone_and_foreign_changes_are_not_lost() {
    let folder = Folder::new("by-hand");
    let write = |file: &str, text: &str| {
        let path = folder.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    let read = |file: &str| fs::read_to_string(folder.path().join(file)).unwrap();
    write("game/tickora.json", r#"{"format": "tickora-project 0"}"#);
    write("game/levels/hand.level.json", DOUBLE_LAMP);
    let mut editor = Editor::start(&folder.path());
    let error = editor.refused("tickora_open_project", json!({}));
    assert!(error.contains("tickora.json is missing"), "{error}");
    let game = json!({ "path": "game" });
    let opened = editor.done("tickora_open_project", game.clone());
    assert_eq!(opened["warnings"].as_array().unwrap().len(), 1);
    let id = json!({ "id": "point_light-aaaa" });
    editor.done("tickora_delete_object", id.clone());
    editor.done("tickora_undo", json!({}));
    editor.done("tickora_save_project", json!({}));
    assert_eq!(read("game/levels/hand.level.json"), DOUBLE_LAMP);

    editor.done("tickora_delete_object", id);
    let error = editor.refused("tickora_open_project", game);
    assert!(error.contains("unsaved"), "{error}");
    let theirs = DOUBLE_LAMP.replace("By hand", "By another program");
    write("game/levels/hand.level.json", &theirs);
    let error = editor.refused("tickora_save_project", json!({}));
    assert!(error.contains("another program"), "{error}");
    assert_eq!(read("game/levels/hand.level.json"), theirs);
    let again = json!({ "path": "game", "discard": true });
    let opened = editor.done("tickora_open_project", again);
    assert_eq!(opened["levels"][0]["name"], "By another program");
}
