mod support;

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use support::{Client, Era, Folder};
use tickora_assets::{AssetPath, AssetSet};
use tickora_level::Lens;
use tickora_project::{Backups, Hundredths, Why};
use tickora_render::{Camera, MeshInstance, Rotator};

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
    assert_eq!(files_in(&folder.path()), ["levels", "tickora.json", "work"]);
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
    let undrawn = json!(["prefab-prf7: is not drawn yet"]);
    assert_eq!(before["warnings"], undrawn);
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
        (
            json!({ "id": id, "at": [1_000_000_000, 0, 0] }),
            "\"at\" should be from -10000000 to 10000000, found 1000000000",
        ),
        (
            json!({ "id": id, "turn": [0, 100_000_000, 0] }),
            "\"turn\" should be from -10000000 to 10000000, found 100000000",
        ),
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

#[test]
fn no_tool_writes_its_output_over_a_file_of_the_project() {
    let folder = Folder::new("overwrite");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "Room" }));
    editor.done("tickora_save_project", json!({}));
    let read = |file: &str| fs::read(folder.path().join(file)).unwrap();
    for file in [LEVEL, "tickora.json"] {
        let before = read(file);
        for (tool, arguments) in [
            (
                "tickora_level_picture",
                json!({ "width": 64, "height": 64, "path": file }),
            ),
            (
                "tickora_screenshot",
                json!({ "width": 64, "height": 64, "path": file }),
            ),
            ("tickora_listen", json!({ "path": file })),
            ("tickora_listen", json!({ "sheet": file })),
            ("tickora_save_log", json!({ "path": file })),
            ("tickora_export_scenario", json!({ "path": file })),
        ] {
            let error = editor.refused(tool, arguments);
            assert!(error.contains(file), "{tool}: {error}");
            assert_eq!(read(file), before, "{tool} changed {file}");
        }
    }
    let picture = json!({ "width": 64, "height": 64, "path": "shots/room.PNG" });
    editor.done("tickora_level_picture", picture);
    assert!(read("shots/room.PNG").starts_with(b"\x89PNG"));
    editor.done("tickora_open_project", json!({}));
}

#[test]
fn a_number_too_large_to_hold_stops_no_tool() {
    let folder = Folder::new("huge");
    let write = |file: &str, text: &str| fs::write(folder.path().join(file), text).unwrap();
    fs::create_dir_all(folder.path().join("levels")).unwrap();
    write("tickora.json", r#"{"format": "tickora-project 0"}"#);
    let huge = r#"{"format": "tickora-level 0", "objects": [
        {"id": "start-zz", "kind": "start", "at": [0, 0, 0], "set": {"later": 1e999}}]}"#;
    write(LEVEL, huge);
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({}));
    let listed = editor.done("tickora_list_objects", json!({}));
    assert_eq!(listed["objects"][0]["set"], json!({ "later": "1e999" }));
    let moved = json!({ "id": "start-zz", "at": [5, 5, 5] });
    let moved = editor.done("tickora_set_object", moved);
    assert_eq!(moved["object"]["at"], json!([5, 5, 5]));
    let undone = editor.done("tickora_undo", json!({}));
    assert_eq!(undone["unsaved"], json!([]));
    assert_eq!(editor.done("tickora_list_objects", json!({})), listed);
    editor.done("tickora_redo", json!({}));
    editor.done("tickora_save_project", json!({}));
    let saved = fs::read_to_string(folder.path().join(LEVEL)).unwrap();
    assert!(saved.contains("\"later\": 1e999"), "{saved}");
}

fn assert_all_seen(editor: &mut Editor, points: &[[f64; 3]]) {
    for (width, height) in [(640, 360), (1024, 256), (256, 1024), (128, 128)] {
        for view in [
            json!({}),
            json!({ "fov": 30 }),
            json!({ "fov": 150, "rotation": [10, 200, 20] }),
        ] {
            let mut arguments = view.clone();
            arguments["width"] = json!(width);
            arguments["height"] = json!(height);
            let picture = editor.done("tickora_level_picture", arguments);
            let camera = picture["camera"].as_str().unwrap();
            let Camera::Perspective(camera) = camera.parse().unwrap() else {
                panic!("{camera}");
            };
            let lens = Lens::new(camera, width, height);
            for point in points {
                let inside = lens.see(*point).is_some_and(|seen| {
                    let [x, y] = seen.at;
                    (0.0..=f64::from(width)).contains(&x) && (0.0..=f64::from(height)).contains(&y)
                });
                assert!(inside, "{point:?} at {width}x{height}, {view}: {picture}");
            }
        }
    }
}

fn corners(low: [f64; 3], high: [f64; 3]) -> Vec<[f64; 3]> {
    (0..8)
        .map(|corner| {
            [0, 1, 2].map(|i| {
                if corner >> i & 1 == 0 {
                    low[i]
                } else {
                    high[i]
                }
            })
        })
        .collect()
}

#[test]
fn the_picture_from_outside_holds_every_corner_of_a_wide_room() {
    let folder = Folder::new("outside");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "Hall" }));
    for at in corners([0.0; 3], [1000.0, 1000.0, 300.0]) {
        let area = json!({ "kind": "area", "at": at, "set": { "size": [200, 100, 50] } });
        editor.done("tickora_place_object", area);
    }
    let far = corners([-100.0, -50.0, -25.0], [1100.0, 1050.0, 325.0]);
    assert_all_seen(&mut editor, &far);
}

#[test]
fn the_picture_from_outside_holds_a_large_mesh() {
    let folder = Folder::new("large-mesh");
    let assets = folder.path().join("assets");
    copy_all(&repository("templates/starter/assets"), &assets);
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "Wall" }));
    let wall = json!({
        "kind": "mesh", "at": [50, 20, 0], "turn": [0, 30, 0],
        "set": { "mesh": "meshes/wall_a.glb", "scale": 10 },
    });
    editor.done("tickora_place_object", wall);
    let set = AssetSet::from_folder(&assets).unwrap();
    let file = AssetPath::new("meshes/wall_a.glb").unwrap();
    let mut wall = MeshInstance::new(set.mesh_in(&file).unwrap().clone(), [50.0, 20.0, 0.0]);
    wall.rotation = Rotator::new(0.0, 30.0, 0.0);
    wall.scale = 10.0;
    let (low, high) = wall.mesh.bounds().unwrap();
    let far: Vec<[f64; 3]> = corners(low.map(f64::from), high.map(f64::from))
        .into_iter()
        .map(|[x, y, z]| wall.model().apply([x, y, z, 1.0]))
        .map(|[x, y, z, _]| [x, y, z])
        .collect();
    assert_all_seen(&mut editor, &far);
}

#[test]
fn an_agent_gives_an_object_and_the_level_lines_and_takes_them_back() {
    let folder = Folder::new("lines");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "Cellar" }));
    editor.done("tickora_save_project", json!({}));
    let file = folder.path().join(LEVEL);
    let before = fs::read(&file).unwrap();
    let line = |when: &str| json!([{ "when": when, "run": "lights_out", "once": true }]);
    let trigger = json!({ "kind": "trigger", "at": [0, 0, 0], "on": line("entered") });
    let id = editor.id_of("tickora_place_object", trigger);
    let listed = editor.done("tickora_list_objects", json!({}));
    assert_eq!(listed["objects"][0]["on"], line("entered"));
    editor.done(
        "tickora_set_object",
        json!({ "id": id, "on": line("left") }),
    );
    editor.done("tickora_set_level", json!({ "on": line("started") }));
    let said = editor.refused(
        "tickora_set_object",
        json!({ "id": id, "on": line("opened") }),
    );
    assert!(said.contains("it has entered, left, looked_at and used"));
    editor.done("tickora_save_project", json!({}));
    let after = fs::read_to_string(&file).unwrap();
    assert!(after.contains("\"started\"") && after.contains("\"left\""));
    for _ in 0..3 {
        editor.done("tickora_undo", json!({}));
    }
    editor.done("tickora_save_project", json!({}));
    assert_eq!(fs::read(&file).unwrap(), before);
    for _ in 0..3 {
        editor.done("tickora_redo", json!({}));
    }
    editor.done("tickora_save_project", json!({}));
    assert_eq!(fs::read_to_string(&file).unwrap(), after);

    let door = editor.done("tickora_describe_kind", json!({ "kind": "door" }));
    let door = &door["kinds"][0];
    assert_eq!(door["events"][0]["name"], "opened");
    assert_eq!(door["actions"].as_array().unwrap().len(), 7);
    assert_eq!(door["readings"][1]["answers"], "true or false");
    let settings = door["settings"].as_array().unwrap();
    let key = settings.iter().find(|it| it["name"] == "key").unwrap();
    assert_eq!(key["kinds"], json!(["key"]));
    let world = editor.done("tickora_describe_kind", json!({ "kind": "world" }));
    assert_eq!(world["kinds"][0]["events"][0]["name"], "started");
    assert!(editor.0.finish().success());
}

#[test]
fn an_agent_finds_and_places_a_kind_of_the_project() {
    let folder = Folder::new("own-kinds");
    fs::create_dir_all(folder.path().join("kinds")).unwrap();
    fs::write(
        folder.path().join("kinds/iron_door.kind.json"),
        r#"{"format": "tickora-kind 0", "name": "iron_door", "from": "door", "help": "Heavy",
            "set": {"model": "meshes/iron_door.glb"},
            "on": [{"when": "tried_locked", "run": "rattle"}]}"#,
    )
    .unwrap();
    let mut editor = Editor::start(&folder.path());
    editor.refused("tickora_describe_kind", json!({ "kind": "iron_door" }));
    editor.done("tickora_open_project", json!({ "create": "Cellar" }));
    let told = editor.done("tickora_describe_kind", json!({ "kind": "iron_door" }));
    let kind = &told["kinds"][0];
    assert_eq!(
        (&kind["from"], &kind["help"]),
        (&json!("door"), &json!("Heavy"))
    );
    assert_eq!(kind["on"][0]["run"], "rattle");
    let door = json!({ "kind": "iron_door", "at": [0, 0, 0] });
    let id = editor.id_of("tickora_place_object", door);
    assert!(id.starts_with("iron_door-"));
    assert!(editor.0.finish().success());
}

#[test]
fn an_agent_wires_a_trigger_to_a_door_a_lamp_and_a_sound_with_the_checks_of_a_person() {
    let folder = Folder::new("events");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "Cellar" }));
    let mut place = |kind: &str, name: &str, set: Value| {
        let wanted = json!({ "kind": kind, "name": name, "at": [0, 0, 0], "set": set });
        editor.id_of("tickora_place_object", wanted)
    };
    let trigger = place("trigger", "Half way", json!({}));
    let door = place("door", "Cellar door", json!({ "model": "meshes/door.glb" }));
    let lamp = place("point_light", "Lamp", json!({}));
    place("sound", "Bang", json!({ "sound": "audio/bang.wav" }));
    let steps = json!([
        { "object": door, "action": "shut" },
        { "wait": 0.5 },
        { "object": "Lamp", "action": "put_out" },
        { "object": "Bang", "action": "play" },
    ]);
    let event = json!({ "id": trigger, "when": "entered", "once": true, "do": steps });
    let done = editor.done("tickora_set_event", event);
    let told = &done["events"][0]["do"];
    assert_eq!(
        told[0],
        json!({ "object": "Cellar door", "action": "shut" })
    );
    assert_eq!(told[1], json!({ "wait": 0.5 }));
    assert_eq!(told.as_array().unwrap().len(), 4);
    let checked = editor.done("tickora_check", json!({}));
    let mistakes = checked["mistakes"].to_string();
    assert!(!mistakes.contains("Half way"), "{mistakes}");
    assert_eq!(checked["functions"][0]["run_by"], json!(["\"Half way\""]));

    let mut refused = |when: &str, step: Value| {
        let event = json!({ "id": trigger, "when": when, "do": [step] });
        editor.refused("tickora_set_event", event)
    };
    let gone = refused("left", json!({ "object": "Lamb", "action": "put_out" }));
    assert!(
        gone.contains("Nothing in this level is called \"Lamb\""),
        "{gone}"
    );
    let cannot = refused("left", json!({ "object": "Lamp", "action": "shut" }));
    assert!(cannot.contains("cannot shut"), "{cannot}");
    let never = refused("opened", json!({ "say": "No." }));
    assert!(never.contains("which a trigger does not have"), "{never}");

    let careful = json!([
        {
            "only_if": { "object": "Lamp", "reads": "is_lit", "not": true },
            "otherwise": [{ "say": "Too bright." }],
        },
        { "remember": "the dark" },
        { "only_if": { "remembered": "the dark" } },
        { "object": "Cellar door", "action": "open" },
    ]);
    let event = json!({ "id": trigger, "when": "left", "do": careful });
    let done = editor.done("tickora_set_event", event);
    assert_eq!(done["events"][1]["do"], careful);
    let items = folder.path().join("items");
    fs::create_dir_all(&items).unwrap();
    let fuse = r#"{"format": "tickora-item 0", "label": "fuse", "model": "meshes/fuse.glb"}"#;
    fs::write(items.join("fuse.item.json"), fuse).unwrap();
    let pack = json!([
        { "only_if": { "has": "fuse" } },
        { "only_if": { "has": "fuse", "least": 3, "not": true } },
    ]);
    let event = json!({ "id": trigger, "when": "left", "do": pack });
    let done = editor.done("tickora_set_event", event);
    assert_eq!(done["events"][1]["do"], pack);
    let unknown = json!([{ "only_if": { "has": "rope" } }]);
    let event = json!({ "id": trigger, "when": "left", "do": unknown });
    let unknown = editor.refused("tickora_set_event", event);
    assert!(unknown.contains("no items/rope.item.json"), "{unknown}");
    editor.done("tickora_undo", json!({}));
    let deep = json!({ "only_if": { "remembered": "a" }, "otherwise": [{ "wait": 1 }] });
    let deep = editor.refused(
        "tickora_set_event",
        json!({ "id": trigger, "when": "left", "do": [deep] }),
    );
    assert!(deep.contains("can hold no wait"), "{deep}");
    editor.done("tickora_undo", json!({}));

    editor.done(
        "tickora_set_object",
        json!({ "id": lamp, "name": "Old lamp" }),
    );
    let script = editor.done("tickora_read_script", json!({}));
    let text = script["text"].as_str().unwrap();
    assert!(text.contains("object(\"Old lamp\").put_out()"), "{text}");
    let broken = json!({ "text": "fn half_way_entered(me, who) {" });
    let broken = editor.refused("tickora_write_script", broken);
    assert!(broken.starts_with("levels/main.rhai line 1"), "{broken}");
    let function = "fn half_way_entered(me, who) { object(\"Nobody\").shut(); }";
    let write = json!({ "function": "half_way_entered", "text": function });
    let written = editor.done("tickora_write_script", write);
    let mistakes = written["mistakes"].to_string();
    assert!(mistakes.contains("no object is called"), "{mistakes}");
    editor.done("tickora_undo", json!({}));
    let remove = json!({ "id": trigger, "when": "entered", "remove": true });
    let removed = editor.done("tickora_set_event", remove);
    assert_eq!(removed["events"], json!([]));
    assert_eq!(editor.done("tickora_read_script", json!({}))["text"], "");
}

#[test]
fn an_agent_is_told_how_a_lamp_hangs_and_sets_it() {
    let folder = Folder::new("hangs");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "Cellar" }));
    for kind in ["point_light", "spot_light"] {
        let told = editor.done("tickora_describe_kind", json!({ "kind": kind }));
        let settings = told["kinds"][0]["settings"].as_array().unwrap();
        for (name, words) in [("hangs", "bulb"), ("wire_length", "wire")] {
            let setting = settings.iter().find(|it| it["name"] == name).unwrap();
            assert!(setting.to_string().contains(words), "{setting}");
        }
        let id = placed(&mut editor, kind, [0, 0, 200], json!({}));
        let hangs = json!({ "id": id, "set": { "hangs": true, "wire_length": 40 } });
        editor.done("tickora_set_object", hangs);
        let set = &each(&mut editor, std::slice::from_ref(&id), "set")[0];
        assert_eq!(set["hangs"], json!(true), "{set}");
        assert_eq!(set["wire_length"].as_f64(), Some(40.0), "{set}");
        let too_long = json!({ "id": id, "set": { "wire_length": 1001 } });
        editor.refused("tickora_set_object", too_long);
    }
    assert!(editor.0.finish().success());
}

#[test]
fn an_agent_leads_an_exit_to_an_arrival_of_another_level() {
    let folder = Folder::new("two-levels");
    let level = |objects: &str| {
        format!(r#"{{"format": "tickora-level 0", "name": "Room", "objects": [{objects}]}}"#)
    };
    fs::create_dir_all(folder.path().join("levels")).unwrap();
    for (file, text) in [
        (
            "tickora.json",
            r#"{"format": "tickora-project 0", "name": "House"}"#.to_string(),
        ),
        (LEVEL, level("")),
        ("levels/attic.level.json", level("")),
    ] {
        fs::write(folder.path().join(file), text).unwrap();
    }
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({}));
    let way = json!({ "leads_to": "levels/attic.level.json", "arrives_at": "Top" });
    editor.id_of(
        "tickora_place_object",
        json!({ "level": LEVEL, "kind": "exit", "at": [0, 0, 0], "set": way }),
    );
    let exits = json!({ "level": LEVEL, "kind": "exit" });
    let told = editor.done("tickora_list_objects", exits.clone());
    assert_eq!(told["levels"], json!(["levels/attic.level.json", LEVEL]));
    let warning = told["warnings"][0].as_str().unwrap();
    assert!(
        warning.contains("attic has no arrival with that name; it has none"),
        "{warning}"
    );
    editor.id_of(
        "tickora_place_object",
        json!({ "level": "levels/attic.level.json", "kind": "arrival", "name": "Top", "at": [0, 0, 0] }),
    );
    let told = editor.done("tickora_list_objects", exits);
    assert_eq!(told["warnings"], json!([]));
    assert!(editor.0.finish().success());
}

#[test]
fn an_agent_makes_a_level_and_a_copy_of_one_and_takes_them_back() {
    let folder = Folder::new("new-levels");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "House" }));
    let made = editor.done("tickora_new_level", json!({ "name": "Coal store" }));
    let store = "levels/coal_store.level.json";
    assert_eq!(
        (&made["step"], &made["level"]),
        (&json!("New level Coal store"), &json!(store))
    );
    assert!(!folder.path().join(store).exists());
    editor.id_of(
        "tickora_place_object",
        json!({ "level": store, "kind": "arrival", "name": "Top", "at": [0, 0, 0] }),
    );
    let function = json!({ "level": store, "text": "fn wake_up(me, who) {}" });
    editor.done("tickora_write_script", function);
    let graph = r#"{"format": "tickora-graph 0", "functions": {}}"#;
    let file = "levels/coal_store.graph.json";
    editor.done(
        "tickora_write_script",
        json!({ "level": store, "file": file, "text": graph }),
    );
    let copy = json!({ "name": "Attic", "copy_of": store });
    let made = editor.done("tickora_new_level", copy.clone());
    assert_eq!(made["step"], "Save level Attic");
    let attic = made["level"].as_str().unwrap().to_string();
    let listed = editor.done("tickora_list_objects", json!({ "level": attic }));
    assert_eq!(
        (&listed["name"], &listed["objects"][0]["name"]),
        (&json!("Attic"), &json!("Top"))
    );
    let beside = ["levels/attic.graph.json", "levels/attic.rhai"];
    let read = editor.done("tickora_read_script", json!({ "level": attic }));
    assert_eq!(read["text"], "fn wake_up(me, who) {}");
    let files = read["files"].to_string();
    assert!(beside.iter().all(|file| files.contains(file)), "{files}");
    for (bad, why) in [
        (copy, "is already there"),
        (json!({ "name": "coal STORE" }), "is already there"),
        (json!({ "name": "../" }), "letters or digits"),
        (
            json!({ "name": "B", "copy_of": "levels/no.level.json" }),
            "there is no level",
        ),
    ] {
        let told = editor.refused("tickora_new_level", bad);
        assert!(told.contains(why), "{told}");
    }
    let undone = editor.done("tickora_undo", json!({}));
    assert_eq!(undone["step"], "Save level Attic");
    assert_eq!(undone["levels"], json!([attic]));
    assert_eq!(undone["scripts"].as_array().unwrap().len(), 2);
    let listed = editor.done("tickora_list_objects", json!({}));
    assert_eq!(listed["levels"], json!([store, LEVEL]));
    editor.done("tickora_redo", json!({}));
    editor.done("tickora_save_project", json!({}));
    let is_there = |file: &str| folder.path().join(file).exists();
    assert!(is_there(store) && is_there(&attic) && beside.into_iter().all(is_there));
}

#[test]
fn an_agent_copies_objects_into_another_level_and_drops_one_to_the_floor() {
    let folder = Folder::new("copies");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "House" }));
    let attic = "levels/attic.level.json";
    editor.done("tickora_new_level", json!({ "name": "Attic" }));
    let model = json!({ "model": "meshes/a.glb" });
    let key =
        json!({ "level": LEVEL, "kind": "key", "name": "Key", "at": [50, 0, 80], "set": model });
    let key = editor.id_of("tickora_place_object", key);
    let door = json!({ "model": "meshes/a.glb", "key": key });
    let door =
        json!({ "level": LEVEL, "kind": "door", "name": "Door", "at": [0, 0, 0], "set": door });
    let door = editor.id_of("tickora_place_object", door);
    let ids = json!([door, key]);
    let by_name = |told: &Value, name: &str| {
        let objects = told["objects"].as_array().unwrap().iter();
        let mut objects = objects.filter(|it| it["name"] == name);
        objects.next().unwrap_or_else(|| panic!("{told}")).clone()
    };
    for (to, names, aside) in [
        (attic, ["Key", "Door"], 0),
        (LEVEL, ["Key 2", "Door 2"], 10),
    ] {
        let copy = json!({ "level": LEVEL, "ids": ids, "to": to });
        let told = editor.done("tickora_copy_objects", copy);
        assert_eq!(
            (&told["step"], &told["level"]),
            (&json!("Copy 2 objects"), &json!(to))
        );
        let [new_key, new_door] = names.map(|name| by_name(&told, name));
        assert_eq!(new_door["set"]["key"], new_key["id"]);
        assert!(new_key["id"] != json!(key) && new_door["id"] != json!(door));
        assert_eq!(new_door["at"], json!([aside, aside, 0]));
    }
    let moved = json!({ "level": LEVEL, "ids": [key], "move_by": [0, 5, -20] });
    let told = editor.done("tickora_copy_objects", moved);
    assert_eq!(told["objects"][0]["at"], json!([50, 5, 60]));
    let told = editor.refused("tickora_copy_objects", json!({ "ids": ["key-none"] }));
    assert!(told.contains("there is no object"), "{told}");
    let told = editor.refused("tickora_copy_objects", json!({ "ids": [] }));
    assert!(told.contains("names no object"), "{told}");

    let drop = json!({ "level": LEVEL, "id": key, "at": [900, 0, 80], "drop_to_floor": true });
    let told = editor.refused("tickora_set_object", drop);
    assert!(told.contains("no surface below"), "{told}");
}

#[test]
fn an_agent_writes_a_shared_script_and_a_graph() {
    let folder = Folder::new("shared-scripts");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "House" }));
    let doors = "scripts/doors.rhai";
    let write = |file: &str, text: &str| json!({ "file": file, "text": text });
    let written = editor.done("tickora_write_script", write(doors, "fn slam() {}"));
    assert_eq!(written["file"], doors);
    let read = editor.done("tickora_read_script", json!({ "file": doors }));
    assert_eq!(
        (&read["text"], &read["files"]),
        (&json!("fn slam() {}"), &json!([doors]))
    );
    for (file, text, why) in [
        ("scripts/doors.txt", "", "a script is a file like"),
        ("graphs/doors.graph.json", "{}", "graphs/doors.graph.json"),
        (doors, "fn slam() {", "scripts/doors.rhai line 1"),
    ] {
        let told = editor.refused("tickora_write_script", write(file, text));
        assert!(told.contains(why), "{told}");
    }
    let told = editor.refused("tickora_read_script", json!({ "file": "scripts/no.rhai" }));
    assert!(told.contains("there is scripts/doors.rhai"), "{told}");
}

#[test]
fn an_agent_makes_a_function_of_boxes_renames_it_and_gives_it_a_value() {
    let folder = Folder::new("graph-functions");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "House" }));
    let file = "levels/main.graph.json";
    let text = r#"{"format": "tickora-graph 0", "functions": {"scare": {
        "boxes": {"say-aaaa": {"say": "A"}, "wait-bbbb": {"wait": 1}, "say-cccc": {"say": "C"}},
        "wires": {"start": "say-aaaa", "say-aaaa": "wait-bbbb", "wait-bbbb": "say-cccc"}}}}"#;
    editor.done(
        "tickora_write_script",
        json!({ "file": file, "text": text }),
    );
    let change = |more: Value| {
        let mut asked = json!({ "file": file, "function": "scare" });
        for (name, value) in more.as_object().unwrap() {
            asked[name] = value.clone();
        }
        asked
    };
    let read = |editor: &mut Editor| -> Value {
        let read = editor.done("tickora_read_script", json!({ "file": file }));
        serde_json::from_str(read["text"].as_str().unwrap()).unwrap()
    };
    let boxes = json!({ "boxes": ["say-aaaa", "wait-bbbb"], "name": "hush" });
    let made = editor.done("tickora_change_function", change(boxes));
    let run = made["run_box"].as_str().unwrap().to_string();
    assert_eq!(made["function"], "hush");
    assert_eq!(made["mistakes"], json!([]));
    let now = read(&mut editor);
    let scare = &now["functions"]["scare"];
    assert_eq!(
        scare["boxes"][&run],
        json!({ "run": "hush", "until": "done" })
    );
    assert_eq!(
        scare["wires"],
        json!({ "start": run, run.as_str(): "say-cccc" })
    );

    let take = json!({ "function": "hush", "take": { "name": "times", "kind": "number" } });
    editor.done("tickora_change_function", change(take));
    let renamed = json!({ "function": "hush", "rename_to": "silence" });
    let renamed = editor.done("tickora_change_function", change(renamed));
    assert_eq!(renamed["by_hand"], json!([]));
    let now = read(&mut editor);
    let wanted = json!({ "run": "silence", "until": "done", "with": { "times": 0 } });
    assert_eq!(now["functions"]["scare"]["boxes"][&run], wanted);
    assert!(now["functions"]["hush"].is_null());
    let checked = editor.done("tickora_check", json!({}));
    let functions = checked["functions"].as_array().unwrap();
    let silence = functions.iter().find(|it| it["name"] == "silence").unwrap();
    let takes = json!([{ "name": "times", "kind": "number" }]);
    assert_eq!(silence["takes"], takes);

    for (wrong, why) in [
        (json!({}), "exactly one of"),
        (json!({ "rename_to": "silence" }), "already"),
        (json!({ "rename_to": "a b" }), "no name for a function"),
        (
            json!({ "function": "gone", "gives": "text" }),
            "has no function",
        ),
        (json!({ "gives": "colour" }), "no kind of value"),
        (
            json!({ "boxes": ["say-zzzz"], "name": "x" }),
            "no box say-zzzz",
        ),
    ] {
        let told = editor.refused("tickora_change_function", change(wrong));
        assert!(told.contains(why), "{told}");
    }
    for _ in 0..3 {
        editor.done("tickora_undo", json!({}));
    }
    let back: Value = serde_json::from_str(text).unwrap();
    assert_eq!(read(&mut editor)["functions"], back["functions"]);
}

#[test]
fn an_agent_makes_a_material_and_puts_it_on_a_wall() {
    let folder = Folder::new("materials");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "Room" }));
    let known = editor.done("tickora_read_material", json!({}));
    assert_eq!(known["materials"], json!([]));
    assert!(known["values"]["rough"].as_str().unwrap().contains("chalk"));
    let red = json!({ "name": "red", "set": { "color": [1, 0, 0], "rough": 0.3 } });
    let made = editor.done("tickora_set_material", red);
    assert_eq!(made["step"], "New material red");
    let wrong = json!({ "name": "red", "set": { "rough": 3 } });
    let wrong = editor.refused("tickora_set_material", wrong);
    assert!(wrong.starts_with("line 5: \"rough\""), "{wrong}");
    let unknown = json!({ "name": "red", "set": { "wet": 1 } });
    let unknown = editor.refused("tickora_set_material", unknown);
    assert!(unknown.contains("a material has no \"wet\""), "{unknown}");
    let copy = json!({ "name": "dark_red", "copy_of": "red", "set": { "color": [0.2, 0, 0] } });
    let copy = editor.done("tickora_set_material", copy);
    assert!(
        copy["text"].as_str().unwrap().contains("\"rough\": 0.3"),
        "{copy}"
    );
    let undone = editor.done("tickora_undo", json!({}));
    assert_eq!(
        undone["materials"],
        json!(["assets/materials/dark_red.material.json"])
    );
    editor.done("tickora_save_project", json!({}));
    let file = folder.path().join("assets/materials/red.material.json");
    let written = fs::read_to_string(file).unwrap();
    assert_eq!(Some(written.as_str()), made["text"].as_str());
    assert!(
        !folder
            .path()
            .join("assets/materials/dark_red.material.json")
            .exists()
    );
}

#[test]
fn an_agent_makes_an_item_and_a_meter_and_takes_them_back() {
    let folder = Folder::new("carried");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "Cellar" }));
    let known = editor.done("tickora_read_item", json!({}));
    assert_eq!(known["items"], json!([]));
    assert!(known["values"]["model"].is_string());

    let fear = json!({ "name": "fear", "set": { "label": "Fear", "moves": [{ "while": "in_the_dark", "by": 0.5 }] } });
    let made = editor.done("tickora_set_meter", fear);
    assert_eq!(made["step"], "New meter fear");
    assert_eq!(made["warnings"], json!([]));
    let pill = json!({ "name": "pill", "set": {
        "label": "pill", "model": "meshes/pill.glb",
        "gives": [{ "meter": "fear", "by": -20 }, { "meter": "air", "by": 5 }],
    } });
    let made = editor.done("tickora_set_item", pill);
    let warnings = made["warnings"].to_string();
    assert!(
        warnings.contains("meshes/pill.glb") && warnings.contains("air"),
        "{warnings}"
    );
    assert!(!warnings.contains("fear"), "{warnings}");
    assert!(!folder.path().join("items").exists());

    let place = json!({ "kind": "item", "at": [0, 0, 80], "set": { "item": "pill" } });
    editor.done("tickora_place_object", place);
    let asks =
        json!({ "when": "started", "do": [{ "only_if": { "has": "pill" } }, { "say": "Good." }] });
    editor.done("tickora_set_event", asks);

    for (tool, name, set, why) in [
        ("tickora_set_item", "pill", json!({ "weight": 3 }), "weight"),
        (
            "tickora_set_item",
            "pill",
            json!({ "at_most": 0 }),
            "at_most",
        ),
        (
            "tickora_set_item",
            "pill",
            json!({ "label": null }),
            "label",
        ),
        (
            "tickora_set_item",
            "Big Pill",
            json!({ "label": "a", "model": "a.glb" }),
            "small letters",
        ),
        ("tickora_set_meter", "air", json!({}), "label"),
        (
            "tickora_set_meter",
            "fear",
            json!({ "format": "x" }),
            "format",
        ),
        (
            "tickora_set_item",
            "../pill",
            json!({ "label": "a", "model": "a.glb" }),
            "..",
        ),
    ] {
        let told = editor.refused(tool, json!({ "name": name, "set": set }));
        assert!(told.contains(why), "{told}");
    }
    editor.done("tickora_save_project", json!({}));
    let file = folder.path().join("items/pill.item.json");
    let by_hand = fs::read_to_string(&file)
        .unwrap()
        .replace(": \"pill\"", ":   \"pill\"");
    fs::write(&file, &by_hand).unwrap();
    editor.done("tickora_open_project", json!({}));
    let more = json!({ "name": "pill", "set": { "at_most": 4 } });
    let more = editor.done("tickora_set_item", more);
    assert_eq!(more["step"], "Set item pill");
    let text = more["text"].as_str().unwrap();
    assert!(text.contains(":   \"pill\"") && text.contains("\"at_most\": 4"));
    let undone = editor.done("tickora_undo", json!({}));
    assert_eq!(undone["items"], json!(["items/pill.item.json"]));
    assert_eq!(undone["levels"], json!([]));
    assert_eq!(undone["unsaved"], json!([]));
    assert!(editor.0.finish().success());
    assert_eq!(fs::read_to_string(&file).unwrap(), by_hand);
}

#[test]
fn without_an_editor_nothing_is_deleted_set_or_played_and_the_reason_is_told() {
    let folder = Folder::new("alone");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "Cellar" }));
    let fear = json!({ "name": "fear", "set": { "label": "Fear" } });
    editor.done("tickora_set_meter", fear);
    editor.done("tickora_save_project", json!({}));
    let settings = fs::read(folder.path().join("tickora.json")).unwrap();
    for (tool, arguments, can) in [
        (
            "tickora_delete_file",
            json!({ "file": "meters/fear.meter.json" }),
            "tickora_undo",
        ),
        (
            "tickora_delete_file",
            json!({ "file": LEVEL }),
            "The game starts in this level",
        ),
        (
            "tickora_set_project",
            json!({ "set": { "name": "Attic" } }),
            "you can still change levels",
        ),
        ("tickora_play", json!({ "do": "start" }), "tickora_step"),
        (
            "tickora_play",
            json!({ "do": "start", "in": "window", "level": LEVEL }),
            "tickora_step",
        ),
        ("tickora_package", json!({}), "tickora_new_project"),
    ] {
        let told = editor.refused(tool, arguments);
        assert!(told.contains(can), "{told}");
        assert!(tool == "tickora_package" || told.contains("no Tickora editor"));
    }
    assert!(folder.path().join("meters/fear.meter.json").exists());
    assert_eq!(
        fs::read(folder.path().join("tickora.json")).unwrap(),
        settings
    );
    let left = editor.done("tickora_save_project", json!({}));
    assert_eq!(left["written"], json!([]));
}

#[test]
fn an_agent_makes_a_whole_new_game_and_furnishes_it() {
    let folder = Folder::new("new-game");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "Mine" }));
    let game = json!({ "name": "drowned-chapel", "path": "games/chapel" });
    let told = editor.refused("tickora_new_project", game.clone());
    assert!(told.contains("unsaved changes"), "{told}");
    assert!(files_in(&folder.path()).is_empty());
    editor.done("tickora_save_project", json!({}));
    for (bad, why) in [
        (json!({ "name": "Drowned Chapel" }), "lower case"),
        (json!({ "name": "a", "path": "../a" }), "working directory"),
    ] {
        let told = editor.refused("tickora_new_project", bad);
        assert!(told.contains(why), "{told}");
    }
    let made = editor.done("tickora_new_project", game.clone());
    assert_eq!(made["name"], "Drowned Chapel");
    assert_eq!(made["warnings"], json!([]));
    assert_eq!(made["unsaved"], json!([]));
    let root = folder.path().join("games/chapel");
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(manifest.contains("name = \"drowned-chapel\""));
    let again = editor.refused("tickora_new_project", game);
    assert!(again.contains("already exists"), "{again}");
    let lamp = json!({ "kind": "point_light", "at": [0, 0, 100] });
    editor.done("tickora_place_object", lamp);
    let told = editor.refused("tickora_package", json!({}));
    assert!(told.contains("tickora_save_project first"), "{told}");
}

#[test]
fn a_level_taken_back_after_it_was_saved_goes_with_the_next_save() {
    let folder = Folder::new("saved-and-back");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "House" }));
    let made = editor.done("tickora_new_level", json!({ "name": "Zone" }));
    let zone = folder.path().join(made["level"].as_str().unwrap());
    editor.done("tickora_save_project", json!({}));
    assert!(zone.exists());
    editor.done("tickora_undo", json!({}));
    editor.done("tickora_set_level", json!({ "name": "Hall" }));
    let saved = editor.done("tickora_save_project", json!({}));
    assert_eq!(saved["written"], json!([LEVEL, made["level"]]));
    assert!(!zone.exists());
}

fn placed(editor: &mut Editor, kind: &str, at: [i32; 3], more: Value) -> String {
    let mut place = json!({ "kind": kind, "at": at });
    for (key, value) in more.as_object().unwrap() {
        place[key] = value.clone();
    }
    editor.id_of("tickora_place_object", place)
}

fn row_of_lamps(editor: &mut Editor) -> [String; 3] {
    [(0, "Hall"), (200, "Hall/Far"), (400, "Hallway")].map(|(x, folder)| {
        placed(
            editor,
            "point_light",
            [x, 0, 100],
            json!({ "folder": folder }),
        )
    })
}

fn each(editor: &mut Editor, ids: &[String], key: &str) -> Vec<Value> {
    let listed = editor.done("tickora_list_objects", json!({}));
    let objects = listed["objects"].as_array().unwrap();
    let find = |id: &String| objects.iter().find(|object| object["id"] == json!(id));
    ids.iter()
        .map(|id| find(id).unwrap()[key].clone())
        .collect()
}

#[test]
fn several_objects_move_turn_and_change_as_one_step() {
    let folder = Folder::new("several");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "House" }));
    let lamps = row_of_lamps(&mut editor);
    let undone = |editor: &mut Editor, step: &str| {
        assert_eq!(editor.done("tickora_undo", json!({}))["step"], step);
        assert_eq!(each(editor, &lamps, "at")[1], json!([200, 0, 100]));
    };

    let shift = json!({ "ids": lamps, "move_by": [0, 50, -10] });
    let told = editor.done("tickora_set_object", shift);
    assert_eq!(
        (&told["step"], &told["object"], &told["total"]),
        (&json!("Move 3 objects"), &Value::Null, &json!(3))
    );
    let places = json!([[0, 50, 90], [200, 50, 90], [400, 50, 90]]);
    assert_eq!(json!(each(&mut editor, &lamps, "at")), places);
    undone(&mut editor, "Move 3 objects");

    let turn = json!({ "ids": lamps, "turn_by": [0, 90, 0], "move_by": [0, 0, 5] });
    let told = editor.done("tickora_set_object", turn);
    let turned = &told["objects"];
    assert_eq!(turned[2]["at"], json!([400, 0, 105]));
    assert_eq!(turned[0]["at"], json!([400, -400, 105]));
    assert_eq!(turned[0]["turn"], json!([0, 90, 0]));
    undone(&mut editor, "Set move_by, turn_by of 3 objects");

    let about = json!({ "in_folder": "Hall", "turn_by": [0, 180, 0], "about": [100, 0, 0] });
    editor.done("tickora_set_object", about);
    let places = json!([[200, 0, 100], [0, 0, 100], [400, 0, 100]]);
    assert_eq!(json!(each(&mut editor, &lamps, "at")), places);
    undone(&mut editor, "Turn 2 objects");

    let change = json!({
        "in_folder": "Hall", "folder": "House/Cellar/", "at": [null, 7, null], "set": { "intensity": 3 },
    });
    editor.done("tickora_set_object", change);
    let folders = json!(["House/Cellar", "House/Cellar/Far", "Hallway"]);
    assert_eq!(json!(each(&mut editor, &lamps, "folder")), folders);
    assert_eq!(each(&mut editor, &lamps, "at")[1], json!([200, 7, 100]));
    let bright = each(&mut editor, &lamps, "set");
    assert_eq!(
        (&bright[1]["intensity"], &bright[2]),
        (&json!(3), &Value::Null)
    );
    undone(&mut editor, "Set folder, at, intensity of 2 objects");

    let copy = json!({ "in_folder": "Hall", "move_by": [0, 300, 0], "folder": "Attic" });
    let told = editor.done("tickora_copy_objects", copy);
    let copies = told["objects"].as_array().unwrap();
    let mut folders: Vec<&str> = copies
        .iter()
        .map(|it| it["folder"].as_str().unwrap())
        .collect();
    folders.sort_unstable();
    assert_eq!(folders, ["Attic", "Attic/Far"]);
    undone(&mut editor, "Copy 2 objects");

    let told = editor.done("tickora_delete_object", json!({ "in_folder": "Hall/" }));
    assert_eq!(
        (&told["step"], &told["total"]),
        (&json!("Delete 2 objects in Main"), &json!(2))
    );
    assert_eq!(editor.done("tickora_list_objects", json!({}))["total"], 1);
    undone(&mut editor, "Delete 2 objects in Main");
}

#[test]
fn one_object_that_does_not_fit_is_named_and_nothing_changes() {
    let folder = Folder::new("several-refused");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "House" }));
    let [lamp, other, _] = row_of_lamps(&mut editor);
    let model = json!({ "model": "meshes/a.glb" });
    let key = placed(&mut editor, "key", [0, 0, 50], json!({ "set": model }));
    let door = json!({ "model": "meshes/a.glb", "key": key });
    let door = placed(&mut editor, "door", [0, 300, 0], json!({ "set": door }));
    let before = editor.done("tickora_list_objects", json!({}));
    let both = json!([lamp, door]);
    let far = Hundredths::MAX.to_f64();
    for (tool, arguments, told) in [
        (
            "tickora_set_object",
            json!({ "ids": [lamp, "door-gone"], "move_by": [1, 0, 0] }),
            "door-gone",
        ),
        (
            "tickora_copy_objects",
            json!({ "ids": [lamp, "door-gone"] }),
            "door-gone",
        ),
        (
            "tickora_delete_object",
            json!({ "ids": [lamp, "door-gone"] }),
            "door-gone",
        ),
        (
            "tickora_set_object",
            json!({ "ids": both, "set": { "intensity": 3 } }),
            door.as_str(),
        ),
        (
            "tickora_set_object",
            json!({ "ids": both, "turn_by": [30, 0, 0] }),
            door.as_str(),
        ),
        (
            "tickora_set_object",
            json!({ "ids": [lamp, other], "move_by": [far, 0, 0] }),
            other.as_str(),
        ),
        (
            "tickora_set_object",
            json!({ "ids": both, "drop_to_floor": true }),
            "no surface below",
        ),
        (
            "tickora_set_object",
            json!({ "ids": both, "name": "Same" }),
            "one object",
        ),
        (
            "tickora_set_object",
            json!({ "ids": both, "at": [1, 2, 3] }),
            "in one place",
        ),
        (
            "tickora_set_object",
            json!({ "ids": both, "turn_by": [0, 5, 5] }),
            "one way at a time",
        ),
        (
            "tickora_set_object",
            json!({ "ids": both, "turn_by": [0, 5, 0], "turn": [0, 0, 0] }),
            "cannot go",
        ),
        (
            "tickora_set_object",
            json!({ "ids": both, "about": [0, 0, 0] }),
            "goes with turn_by",
        ),
        (
            "tickora_set_object",
            json!({ "ids": both }),
            "nothing to change",
        ),
        (
            "tickora_set_object",
            json!({ "in_folder": "Hall", "turn_by": [0, 5, 0] }),
            "in about",
        ),
        (
            "tickora_set_object",
            json!({ "in_folder": "Hal", "move_by": [1, 0, 0] }),
            "no folder",
        ),
        (
            "tickora_delete_object",
            json!({ "in_folder": "" }),
            "names no folder",
        ),
        (
            "tickora_delete_object",
            json!({ "id": lamp, "in_folder": "Hall" }),
            "one of id",
        ),
        ("tickora_delete_object", json!({}), "one of id"),
    ] {
        let reason = editor.refused(tool, arguments.clone());
        assert!(reason.contains(told), "{arguments}: {reason}");
        assert_eq!(editor.done("tickora_list_objects", json!({})), before);
    }

    let told = editor.done("tickora_delete_object", json!({ "ids": [key, lamp, key] }));
    assert_eq!(told["total"], 2);
    let mistakes = told["mistakes"].to_string();
    assert!(
        mistakes.contains(&door) && mistakes.contains(&key),
        "{told}"
    );
    editor.done("tickora_undo", json!({}));
    assert_eq!(editor.done("tickora_list_objects", json!({})), before);
}

#[test]
fn the_picture_of_a_level_shows_the_leaves_of_a_door() {
    let folder = Folder::new("door-leaves");
    copy_all(
        &repository("templates/starter/assets"),
        &folder.path().join("assets"),
    );
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "House" }));
    let shot = json!({ "camera": "perspective -300 0 120 0 0 0 80", "view_mode": "unlit", "width": 160, "height": 90 });
    let before = editor.done("tickora_level_picture", shot.clone());
    let leaves = json!({ "model": "meshes/door_leaf.glb", "leaves": "both" });
    placed(&mut editor, "door", [0, 0, 0], json!({ "set": leaves }));
    let after = editor.done("tickora_level_picture", shot);
    assert_ne!(before["pixel_hash"], after["pixel_hash"]);
    assert_eq!(
        (&after["marks"], &after["warnings"]),
        (&json!([]), &json!([]))
    );
}

#[test]
fn an_emptied_level_is_told_when_it_is_saved_and_its_backup_brings_it_back() {
    let folder = Folder::new("emptied");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "House" }));
    let lamps = row_of_lamps(&mut editor);
    let first = editor.done("tickora_save_project", json!({}));
    assert_eq!(first["warnings"], json!([]));
    let full = fs::read(folder.path().join(LEVEL)).unwrap();

    editor.done("tickora_delete_object", json!({ "id": lamps[0] }));
    let told = editor.done("tickora_save_project", json!({}));
    assert_eq!(told["warnings"], json!([]));
    editor.done("tickora_undo", json!({}));
    editor.done("tickora_save_project", json!({}));
    editor.done("tickora_delete_object", json!({ "ids": lamps }));
    let told = editor.done("tickora_save_project", json!({}));
    let words = format!("{LEVEL} had 3 objects when it was last saved and has 0 now");
    assert_eq!(told["warnings"], json!([words]));
    assert!(editor.0.finish().success());

    let backups = Backups::open(&folder.path()).unwrap().all().unwrap();
    assert_eq!(backups[0].why(), Why::Save);
    let kept = backups[0].read_files().unwrap();
    assert_eq!((kept.len(), kept[0].0.as_str()), (1, LEVEL));
    assert_eq!(kept[0].1, full);
}

#[test]
fn an_agent_saves_nothing_when_what_is_there_cannot_be_kept_as_a_backup() {
    let folder = Folder::new("no-backup");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "House" }));
    editor.done("tickora_save_project", json!({}));
    fs::remove_dir_all(folder.path().join("work")).unwrap();
    fs::write(folder.path().join("work"), "in the way").unwrap();
    let [lamp, ..] = row_of_lamps(&mut editor);
    let saved = || fs::read_to_string(folder.path().join(LEVEL)).unwrap();
    let told = editor.refused("tickora_save_project", json!({}));
    assert!(told.contains("cannot be kept as a backup"), "{told}");
    assert!(!saved().contains(&lamp));
    fs::remove_file(folder.path().join("work")).unwrap();
    editor.done("tickora_save_project", json!({}));
    assert!(saved().contains(&lamp));
}

#[test]
fn a_start_that_is_gone_or_there_twice_is_a_mistake() {
    let folder = Folder::new("starts");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "House" }));
    let start = placed(&mut editor, "start", [0, 0, 0], json!({ "folder": "Hall" }));
    let copied = editor.done("tickora_copy_objects", json!({ "in_folder": "Hall" }));
    assert!(
        copied["mistakes"].to_string().contains("has 2 starts"),
        "{copied}"
    );
    editor.done("tickora_undo", json!({}));
    let gone = editor.done("tickora_delete_object", json!({ "id": start }));
    assert!(gone["mistakes"].to_string().contains("no start"), "{gone}");
}

fn person_with(folder: &Folder, agent_deletes: Value) -> PathBuf {
    let data = folder.path().join("person");
    let engine = if cfg!(windows) { "Tickora" } else { "tickora" };
    let place = data.join(engine).join("editor");
    fs::create_dir_all(&place).unwrap();
    let settings = json!({ "format": "tickora-editor-settings 0", "agent_deletes": agent_deletes });
    fs::write(place.join("editor-settings.json"), settings.to_string()).unwrap();
    data
}

fn house_of_lamps(folder: &Folder, data: &Path, count: i32) -> (Editor, Vec<String>) {
    let client = Client::start_for_a_person(SERVER, &[], &folder.path(), data);
    let mut editor = Editor(client);
    editor.done("tickora_open_project", json!({ "create": "House" }));
    let lamps = (0..count).map(|x| placed(&mut editor, "point_light", [x, 0, 0], json!({})));
    let lamps = lamps.collect();
    (editor, lamps)
}

#[test]
fn without_an_editor_more_than_fifty_deletes_are_refused_also_in_small_parts() {
    let folder = Folder::new("many-alone");
    let nobody = folder.path().join("nobody");
    let (mut editor, lamps) = house_of_lamps(&folder, &nobody, 60);
    let why = editor.refused("tickora_delete_object", json!({ "ids": lamps }));
    for words in [
        "60 objects",
        "above 50",
        "nobody can be asked",
        "open it in the editor",
    ] {
        assert!(why.contains(words), "{words}: {why}");
    }
    editor.done("tickora_save_project", json!({}));
    let first = json!({ "ids": lamps[..40] });
    editor.done("tickora_delete_object", first);
    let rest = json!({ "ids": lamps[40..] });
    let why = editor.refused("tickora_delete_object", rest.clone());
    assert!(why.contains("after 40 objects"), "{why}");
    editor.done("tickora_undo", json!({}));
    let why = editor.refused("tickora_redo", json!({}));
    assert!(why.contains("40 objects"), "{why}");
    let opened = editor.done("tickora_open_project", json!({ "discard": true }));
    assert_eq!(
        opened["many_deletes"],
        json!({ "rule": "ask", "above": 50 })
    );
    let why = editor.refused("tickora_delete_object", rest);
    assert!(why.contains("after 40 objects"), "{why}");
    let total = editor.done("tickora_list_objects", json!({ "limit": 0 }))["total"].clone();
    assert_eq!(total, 60);
}

#[test]
fn without_an_editor_the_setting_of_the_person_is_read_and_never_written() {
    for (rule, words) in [("allow", None), ("deny", Some("does not let"))] {
        let folder = Folder::new(&format!("many-{rule}"));
        let data = person_with(&folder, json!({ "rule": rule, "above": 2 }));
        let (mut editor, lamps) = house_of_lamps(&folder, &data, 3);
        let own = json!({ "agent_deletes": { "rule": "allow", "above": 9_000 } });
        fs::write(folder.path().join("editor-settings.json"), own.to_string()).unwrap();
        let all = json!({ "ids": lamps });
        match words {
            None => assert_eq!(editor.done("tickora_delete_object", all)["total"], 3),
            Some(words) => {
                let why = editor.refused("tickora_delete_object", all);
                assert!(why.contains(words) && why.contains("more than 2"), "{why}");
            }
        }
        let path = json!({ "path": "person/editor-settings.json" });
        let why = editor.refused("tickora_export_scenario", path);
        assert!(why.contains("the person's own settings"), "{why}");
    }
}

#[test]
fn a_night_of_saves_leaves_the_version_of_the_person_among_the_backups() {
    let folder = Folder::new("night");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "House" }));
    editor.done("tickora_save_project", json!({}));
    assert!(editor.0.finish().success());
    let file = folder.path().join(LEVEL);
    let by_hand = fs::read_to_string(&file)
        .unwrap()
        .replace("\"Main\"", "\"By hand\"");
    let level = tickora_project::Level::read(&tickora_project::Kinds::engine(), by_hand.as_bytes());
    assert_eq!(level.unwrap().name, "By hand");
    fs::write(&file, &by_hand).unwrap();
    for session in 0..24 {
        let mut editor = Editor::start(&folder.path());
        editor.done("tickora_open_project", json!({}));
        for turn in 0..2 {
            let name = format!("Turn {session} {turn}");
            editor.done("tickora_set_level", json!({ "name": name }));
            let saved = editor.done("tickora_save_project", json!({}));
            assert_eq!(saved["warnings"], json!([]));
        }
        assert!(editor.0.finish().success());
    }
    let backups = Backups::open(&folder.path()).unwrap().all().unwrap();
    let holds = |backup: &tickora_project::Backup| {
        let files = backup.read_files().unwrap();
        files.iter().any(|(_, bytes)| *bytes == by_hand.as_bytes())
    };
    assert!(backups.iter().any(holds), "{} are left", backups.len());
}

#[test]
fn a_setting_that_cannot_be_read_allows_no_deletion_and_a_mark_at_its_start_is_no_mistake() {
    let folder = Folder::new("many-unread");
    let data = person_with(&folder, json!({ "rule": "deny", "above": 2 }));
    let engine = if cfg!(windows) { "Tickora" } else { "tickora" };
    let file = data.join(engine).join("editor/editor-settings.json");
    let whole = fs::read_to_string(&file).unwrap();
    let (mut editor, lamps) = house_of_lamps(&folder, &data, 3);
    let all = json!({ "ids": lamps });
    fs::write(&file, format!("\u{feff}{whole}")).unwrap();
    let why = editor.refused("tickora_delete_object", all);
    assert!(why.contains("more than 2"), "{why}");
    fs::write(&file, &whole[..whole.len() / 2]).unwrap();
    let why = editor.refused("tickora_delete_object", json!({ "id": lamps[0] }));
    assert!(why.contains("editor-settings.json cannot be read"), "{why}");
    editor.done("tickora_save_project", json!({}));
    let opened = editor.done("tickora_open_project", json!({}));
    assert_eq!(
        opened["many_deletes"],
        json!({ "rule": "deny", "above": 0 })
    );
}

#[test]
fn an_agent_builds_a_wall_with_a_doorway_and_moves_the_doorway() {
    let folder = Folder::new("shapes");
    let mut editor = Editor::start(&folder.path());
    editor.done("tickora_open_project", json!({ "create": "Rough" }));
    let shot = json!({
        "location": [-400, 0, 120], "rotation": [0, 0, 0], "fov": 75,
        "width": 320, "height": 180,
    });
    let wall = json!({ "kind": "box_shape", "at": [0, 0, 0], "set": { "size": [20, 500, 250] } });
    editor.done("tickora_place_object", wall);
    let whole = editor.done("tickora_level_picture", shot.clone());
    let door = json!({
        "kind": "box_shape", "at": [0, 0, 0], "set": { "size": [60, 90, 210], "hole": true },
    });
    let door = editor.id_of("tickora_place_object", door);
    let cut = editor.done("tickora_level_picture", shot);
    assert_ne!(cut["marks"], whole["marks"]);
    assert_eq!(cut["warnings"], json!([]));
    let moved = json!({ "id": door, "at": [0, 400, 0] });
    editor.done("tickora_set_object", moved);
    editor.done("tickora_undo", json!({}));
    editor.done("tickora_save_project", json!({}));
    let saved = fs::read_to_string(folder.path().join(LEVEL)).unwrap();
    assert!(saved.contains("\"size\": [60, 90, 210]") && saved.contains("\"hole\": true"));
    let kind = editor.done("tickora_describe_kind", json!({ "kind": "stair_shape" }));
    assert!(kind.to_string().contains("steps"));
    assert!(editor.0.finish().success());
}
