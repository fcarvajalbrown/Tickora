use tickora_project::{Hundredths, Kinds, Level, ObjectId, Value};

const LEVEL: &str = r#"{
  "format": "tickora-level 0",
  "name": "Cellar",
  "world": {
    "ambient": [0.0022, 0.0026, 0.0032],
    "fog_end": 2200
  },
  "objects": [
    {
      "id": "area-b2c3",
      "kind": "area",
      "at": [0, 0, 0]
    },
    {
      "id": "lamp-k3f9",
      "kind": "spot_light",
      "name": "Lamp by the stairs",
      "folder": "Lights",
      "at": [420, 150.5, 198],
      "turn": [-90, 0, 0],
      "set": {
        "attenuation_radius": 640,
        "color": [1, 0.72, 0.4],
        "intensity": 4.6,
        "shadow_resolution": "low"
      }
    },
    {
      "id": "mesh-p4q5",
      "kind": "mesh",
      "at": [0, 0, 0],
      "set": {
        "mesh": "meshes/stack.glb"
      }
    }
  ]
}
"#;

fn read(text: &str) -> Result<Level, String> {
    Level::read(&Kinds::engine(), text.as_bytes()).map_err(|error| error.to_string())
}

fn with(old: &str, new: &str) -> String {
    assert_eq!(LEVEL.matches(old).count(), 1, "{old}");
    LEVEL.replace(old, new)
}

#[test]
fn the_level_of_the_design_is_already_in_its_final_form() {
    let kinds = Kinds::engine();
    let level = read(LEVEL).unwrap();
    assert_eq!(level.write(), LEVEL);
    assert!(level.warnings(&kinds).is_empty());

    let lamp = level.object(&ObjectId::new("lamp-k3f9").unwrap()).unwrap();
    assert_eq!(lamp.at[1], Hundredths::new(15050).unwrap());
    assert_eq!(lamp.get(&kinds, "intensity"), Some(&Value::Real(4.6)));
    assert_eq!(lamp.get(&kinds, "cast_shadows"), Some(&Value::Flag(false)));
    assert_eq!(lamp.get(&kinds, "speed"), None);
    let world = level.world();
    assert_eq!(
        world.get(kinds.world(), "exposure"),
        Some(&Value::Real(1.0))
    );
}

#[test]
fn a_value_equal_to_its_default_is_left_out() {
    let text = with("\"intensity\": 4.6", "\"intensity\": 1.0");
    let level = read(&text).unwrap();
    assert_eq!(level.write(), with("        \"intensity\": 4.6,\n", ""));
    let text = with("\"turn\": [-90, 0, 0]", "\"turn\": [-0.001, 0, 0]");
    assert_eq!(
        read(&text).unwrap().write(),
        with("      \"turn\": [-90, 0, 0],\n", "")
    );
}

#[test]
fn moving_an_object_changes_one_line() {
    let mut level = read(LEVEL).unwrap();
    let id = ObjectId::new("lamp-k3f9").unwrap();
    level.object_mut(&id).unwrap().at[0] = Hundredths::whole(421);
    let text = level.write();
    let changed = LEVEL.lines().zip(text.lines()).filter(|(a, b)| a != b);
    assert_eq!(changed.count(), 1);
}

#[test]
fn windows_line_ends_and_a_byte_order_mark_change_nothing() {
    let text = format!("\u{feff}{}", LEVEL.replace('\n', "\r\n"));
    assert_eq!(read(&text).unwrap().write(), LEVEL);
}

#[test]
fn what_a_newer_editor_wrote_is_kept_and_warned_about() {
    let newer = LEVEL
        .replace("\"fog_end\": 2200\n", "\"fog_end\": 2200,\n    \"rain\": 0.10\n")
        .replace(
            "\"intensity\": 4.6,\n",
            "\"intensity\": 4.6,\n        \"rays\": {\n          \"count\": 1e2,\n          \"far\": null\n        },\n",
        )
        .replace("\"low\"\n      }\n", "\"low\"\n      },\n      \"parent\": \"mesh-p4q5\"\n")
        .replace("\"kind\": \"area\"", "\"kind\": \"river\"")
        .replace("  ]\n}\n", "  ],\n  \"weather\": [\n    \"storm\"\n  ]\n}\n");
    let level = read(&newer).unwrap();
    assert_eq!(level.write(), newer);
    let warnings = level.warnings(&Kinds::engine());
    let warnings: Vec<String> = warnings.iter().map(ToString::to_string).collect();
    assert_eq!(
        warnings,
        [
            "the level holds an unknown \"weather\"",
            "the world has an unknown setting \"rain\"",
            "area-b2c3: is of the unknown kind \"river\"",
            "lamp-k3f9: holds an unknown \"parent\"",
            "lamp-k3f9: has an unknown setting \"rays\"",
        ]
    );
}

#[test]
fn every_kind_of_bad_object_fails_with_its_id() {
    let deep = format!(
        "\"rays\": {}{}, \"intensity\": 4.6",
        "[".repeat(40),
        "]".repeat(40)
    );
    for (old, new, reason) in [
        (
            "\"intensity\": 4.6",
            "\"intensity\" 4.6",
            "is not valid JSON",
        ),
        (
            "\"intensity\": 4.6",
            "\"intensity\": 04.6",
            "is not valid JSON",
        ),
        (
            "\"intensity\": 4.6",
            "<<<<<<< HEAD\n\"intensity\": 4.6",
            "is not valid JSON",
        ),
        (
            "        \"intensity\": 4.6",
            "<<<<<<< HEAD\n        \"intensity\": 4.6",
            "Git conflict",
        ),
        ("\"intensity\": 4.6", &deep, "nested more than"),
        (
            "\"intensity\": 4.6",
            "\"intensity\": 4.6, \"intensity\": 5",
            "has \"intensity\" twice",
        ),
        (
            "\"intensity\": 4.6",
            "\"intensity\": \"strong\"",
            "should be a number, found text",
        ),
        (
            "\"intensity\": 4.6",
            "\"intensity\": null",
            "should be a number, found null",
        ),
        (
            "\"intensity\": 4.6",
            "\"intensity\": -1",
            "should be from 0 to 1000000, found -1",
        ),
        (
            "\"intensity\": 4.6",
            "\"intensity\": 1e999",
            "should be a number, found 1e999",
        ),
        (
            "\"color\": [1, 0.72, 0.4]",
            "\"color\": [1, 0.72]",
            "found a list of 2",
        ),
        (
            "\"shadow_resolution\": \"low\"",
            "\"shadow_resolution\": \"soft\"",
            "should be one of low, medium, high",
        ),
        ("\"kind\": \"spot_light\",", "", "has no \"kind\""),
        (
            "\"kind\": \"spot_light\"",
            "\"kind\": 7",
            "\"kind\" should be text",
        ),
        ("\"at\": [420, 150.5, 198],", "", "has no \"at\""),
        (
            "\"at\": [420, 150.5, 198]",
            "\"at\": [420, 150.5]",
            "\"at\" should be three numbers",
        ),
        (
            "\"at\": [420, 150.5, 198]",
            "\"at\": [420, 150.5, 2e7]",
            "\"at\" should be three numbers",
        ),
        (
            "\"turn\": [-90, 0, 0]",
            "\"turn\": 90",
            "\"turn\" should be three numbers",
        ),
        (
            "\"name\": \"Lamp by the stairs\"",
            "\"name\": 3",
            "\"name\" should be text",
        ),
        (
            "\"folder\": \"Lights\"",
            "\"folder\": []",
            "\"folder\" should be text",
        ),
        ("area-b2c3", "lamp-k3f9", "is there twice"),
    ] {
        let error = read(&with(old, new)).unwrap_err();
        assert!(
            error.contains("lamp-k3f9") && error.contains(reason),
            "{error}"
        );
    }
    for (new, reason) in [
        ("\"meshes/../../stack.glb\"", "leaves the asset folder"),
        ("\"C:/stack.glb\"", "relative"),
        ("\"meshes/stack.png\"", "should end with .glb"),
        ("\"\"", "the path is empty"),
    ] {
        let error = read(&with("\"meshes/stack.glb\"", new)).unwrap_err();
        assert!(
            error.contains("mesh-p4q5") && error.contains(reason),
            "{error}"
        );
    }
    for own in ["\"meshes/own/stack.gltf\"", "\"meshes/STACK.GLB\""] {
        assert!(read(&with("\"meshes/stack.glb\"", own)).is_ok(), "{own}");
    }
    let error = read(&with("\"mesh\": \"meshes/stack.glb\"", "")).unwrap_err();
    assert_eq!(
        error,
        "mesh-p4q5: has no \"mesh\", which should be the path of a file"
    );
}

#[test]
fn an_object_without_a_good_id_is_named_by_its_place_in_the_file() {
    let error = read(&with("\"id\": \"lamp-k3f9\",", "")).unwrap_err();
    assert!(
        error.starts_with(
            "object number 2 kind \"spot_light\" name \"Lamp by the stairs\": has no \"id\""
        ),
        "{error}"
    );
    let error = read(&with("lamp-k3f9", "Lamp 1")).unwrap_err();
    assert!(
        error.starts_with("object number 2") && error.contains("\"Lamp 1\""),
        "{error}"
    );
}

#[test]
fn a_file_cut_short_anywhere_fails_and_says_near_which_object() {
    for end in 0..LEVEL.len() - 2 {
        let error = read(&LEVEL[..end]).unwrap_err();
        assert!(error.starts_with("line "), "{end}: {error}");
    }
    let end = LEVEL.find("intensity").unwrap();
    assert!(read(&LEVEL[..end]).unwrap_err().contains("near lamp-k3f9"));
}

#[test]
fn bytes_that_are_not_text_fail_near_the_object() {
    let mut bytes = LEVEL.as_bytes().to_vec();
    bytes[LEVEL.find("stairs").unwrap()] = 0xff;
    let error = Level::read(&Kinds::engine(), &bytes).unwrap_err();
    assert_eq!(error.object.as_deref(), Some("lamp-k3f9"));
    assert_eq!(error.line, Some(17));
}

#[test]
fn faults_outside_the_objects_are_named_too() {
    for (old, new, reason) in [
        ("tickora-level 0", "tickora-level 1", "reads format 0"),
        ("tickora-level 0", "godot scene", "is not a Tickora level"),
        ("\"format\": \"tickora-level 0\",", "", "has no \"format\""),
        (
            "\"fog_end\": 2200",
            "\"fog_end\": 0",
            "the world: \"fog_end\" should be from 0.01",
        ),
        (
            "\"fog_end\": 2200",
            "\"fog_end\": 1, \"fog_end\": 2",
            "has \"fog_end\" twice",
        ),
        (
            "\"name\": \"Cellar\"",
            "\"name\": \"Cellar\", \"name\": \"Attic\"",
            "has \"name\" twice",
        ),
    ] {
        let error = read(&with(old, new)).unwrap_err();
        assert!(error.contains(reason), "{error}");
    }
    for text in [
        "",
        "[]",
        "7",
        "{\"format\": \"tickora-level 0\", \"objects\": {}}",
    ] {
        assert!(read(text).is_err(), "{text}");
    }
}

#[test]
fn random_damage_never_panics() {
    let mut rng = tickora_core::rng::Rng::from_seed(4);
    for _ in 0..20_000 {
        let mut bytes = LEVEL.as_bytes().to_vec();
        for _ in 0..=rng.below(3) {
            let at = rng.below(bytes.len() as u32) as usize;
            match rng.below(3) {
                0 => bytes[at] = rng.below(256) as u8,
                1 => drop(bytes.remove(at)),
                _ => bytes.insert(at, b"{}[]\",:0-e\\\xc3"[rng.below(12) as usize]),
            }
        }
        if let Ok(level) = Level::read(&Kinds::engine(), &bytes) {
            let text = level.write();
            assert_eq!(read(&text).unwrap().write(), text);
        }
    }
}

fn room(objects: &str) -> String {
    format!(r#"{{"format": "tickora-level 0", "name": "Room", "objects": [{objects}]}}"#)
}

fn told(objects: &str) -> Vec<String> {
    let level = read(&room(objects)).unwrap();
    let warnings = level.warnings(&Kinds::engine());
    warnings.iter().map(ToString::to_string).collect()
}

fn door(set: &str) -> String {
    format!(
        r#"{{"id": "door-a", "kind": "door", "at": [0, 0, 0], "set": {{"model": "d.glb", {set}}}}}"#
    )
}

const KEY: &str = r#", {"id": "key-a", "kind": "key", "at": [0, 0, 0], "set": {"model": "k.glb"}}"#;
const NOTE: &str = r#", {"id": "note-42aa", "kind": "note", "at": [0, 0, 0], "set": {"model": "n.glb", "text": ["Hello"]}}"#;

#[test]
fn a_door_says_what_is_wrong_with_its_key_and_the_level_still_opens() {
    let good = door(r#""locked": true, "key": "key-a""#) + KEY;
    assert_eq!(told(&good), Vec::<String>::new());
    let gone = door(r#""locked": true, "key": "key-x7mp""#);
    assert_eq!(
        told(&gone),
        [r#"door-a: its key is "key-x7mp", which is not in this level"#]
    );
    let wrong = door(r#""locked": true, "key": "note-42aa""#) + NOTE;
    assert_eq!(
        told(&wrong),
        [r#"door-a: its key is "note-42aa", which is a note; a door takes a key"#]
    );
    let open = door(r#""key": "key-a""#) + KEY;
    assert_eq!(told(&open), ["door-a: has a key but is not locked"]);
    let unused = door(r#""locked": false"#) + KEY;
    assert_eq!(told(&unused), ["key-a: no door uses this key"]);
}

#[test]
fn a_creature_that_makes_no_sense_is_a_warning_and_a_ninth_is_refused() {
    let creature = |number: usize, set: &str| {
        format!(r#"{{"id": "creature-{number}", "kind": "creature", "at": [0, 0, 0]{set}}}"#)
    };
    let slow = creature(1, r#", "set": {"hunt_speed": 239.99}"#);
    assert_eq!(
        told(&slow),
        ["creature-1: is slower than a walking player and will not catch anyone"]
    );
    let waits =
        r#"{"id": "trigger-a", "kind": "trigger", "at": [0, 0, 0], "set": {"who": "creature"}}"#;
    let nobody = "trigger-a: waits for a creature, but this level has none";
    assert!(told(waits).contains(&nobody.to_string()));
    let both = format!("{waits}, {}", creature(1, ""));
    assert!(!told(&both).contains(&nobody.to_string()));
    let many = |count: usize| {
        let all: Vec<String> = (0..count).map(|number| creature(number, "")).collect();
        read(&room(&all.join(", ")))
    };
    assert_eq!(many(8).unwrap().objects().len(), 8);
    let said = many(9).unwrap_err();
    assert!(said.contains("up to 8 of the kind \"creature\""), "{said}");
}

#[test]
fn a_trigger_and_a_door_turn_around_their_upright_axis_only() {
    for (kind, set) in [("trigger", "{}"), ("door", r#"{"model": "a.glb"}"#)] {
        let turned = |turn: &str| {
            read(&room(&format!(
                r#"{{"id": "{kind}-a", "kind": "{kind}", "at": [0, 0, 0], "turn": {turn}, "set": {set}}}"#
            )))
        };
        assert!(turned("[0, 45, 0]").is_ok());
        for tilted in ["[10, 0, 0]", "[0, 45, 0.01]"] {
            let said = turned(tilted).unwrap_err();
            assert!(said.contains("stands upright"), "{said}");
        }
    }
}

#[test]
fn the_text_of_a_note_has_a_longest_length() {
    let long = NOTE
        .trim_start_matches(", ")
        .replace("Hello", &"a".repeat(4_001));
    let said = read(&room(&long)).unwrap_err();
    let wanted = "note-42aa: \"text\" is longer than 4000 letters, found 4001. ";
    assert!(said.starts_with(wanted), "{said}");
}

#[test]
fn a_save_place_and_a_checkpoint_from_before_open_unchanged() {
    let old = room(
        r#"{"id": "checkpoint-a", "kind": "checkpoint", "at": [1100, 500, 0], "set": {"size": [400, 100, 400]}},
        {"id": "save_place-h8tw", "kind": "save_place", "at": [1100, 300, 0]}"#,
    );
    let level = read(&old).unwrap();
    assert_eq!(level.warnings(&Kinds::engine()), []);
    let set: Vec<bool> = level
        .objects()
        .map(|object| object.settings().written().count() == 1)
        .collect();
    assert_eq!(set, [true, false]);
    assert_eq!(read(&level.write()), Ok(level));
}

fn trigger(rest: &str) -> String {
    format!(r#"{{"id": "trigger-m4kd", "kind": "trigger", "at": [0, 0, 0]{rest}}}"#)
}

#[test]
fn the_lines_of_an_object_stand_beside_its_settings_and_unknown_members_are_kept() {
    let text = r#"{
  "format": "tickora-level 0",
  "name": "Room",
  "on": [
    {
      "when": "started",
      "run": "wake_up"
    }
  ],
  "objects": [
    {
      "id": "trigger-m4kd",
      "kind": "trigger",
      "at": [0, 0, 0],
      "set": {
        "message": "Hello"
      },
      "on": [
        {
          "when": "entered",
          "run": "lights_out",
          "once": true,
          "after": 1.50
        },
        {
          "when": "entered",
          "run": "a_second_one"
        }
      ]
    }
  ]
}
"#;
    let level = read(text).unwrap();
    assert_eq!(level.write(), text);
    assert_eq!(level.on()[0].run(), "wake_up");
    let trigger = level.objects().next().unwrap();
    let known: Vec<_> = trigger
        .on()
        .iter()
        .map(|it| (it.run(), it.once()))
        .collect();
    assert_eq!(known, [("lights_out", true), ("a_second_one", false)]);
    let warnings = level.warnings(&Kinds::engine());
    let warnings: Vec<String> = warnings.iter().map(ToString::to_string).collect();
    assert_eq!(
        warnings,
        [r#"trigger-m4kd: holds an unknown "after" under "on""#]
    );
}

#[test]
fn lines_that_make_no_sense_are_told_and_the_level_opens() {
    let does_nothing = "trigger-m4kd: runs no function and has no message, so it does nothing";
    assert_eq!(told(&trigger("")), [does_nothing]);
    let wrong = trigger(r#", "on": [{"when": "opened", "run": "f"}]"#);
    assert_eq!(
        told(&wrong),
        [
            r#"trigger-m4kd: waits for "opened", which a trigger does not have; it has entered, left, looked_at and used"#
        ]
    );
    let song = r#"{"id": "sound-a", "kind": "sound", "at": [0, 0, 0], "set": {"sound": "a.ogg", "loop": true}, "on": [{"when": "finished", "run": "next_song"}]}"#;
    assert_eq!(
        told(song),
        [r#"sound-a: loops, so "finished" never happens, but "next_song" waits for it"#]
    );
    let start = r#"{"id": "start-a", "kind": "start", "at": [0, 0, 0], "on": [{"when": "used", "run": "f"}]}"#;
    assert_eq!(
        told(start),
        [r#"start-a: waits for "used", but a start has no events"#]
    );
}

#[test]
fn lines_that_are_not_written_as_lines_are_refused_with_the_object() {
    for (on, reason) in [
        ("{}", "\"on\" should be a list"),
        ("[7]", "line 1: should be an object"),
        (r#"[{"run": "f"}]"#, "line 1: has no \"when\""),
        (r#"[{"when": "entered"}]"#, "line 1: has no \"run\""),
        (
            r#"[{"when": "entered", "run": "f"}, {"when": "left", "run": "Lights out"}]"#,
            "line 2: \"run\" should be a name of small letters",
        ),
        (
            r#"[{"when": "entered", "run": "f", "once": 1}]"#,
            "\"once\" should be true or false",
        ),
        (
            r#"[{"when": "entered", "run": "f"}, {"when": "entered", "run": "f", "once": true}]"#,
            "runs \"f\" twice when \"entered\"",
        ),
    ] {
        let said = read(&room(&trigger(&format!(r#", "on": {on}"#)))).unwrap_err();
        assert!(said.starts_with("trigger-m4kd: "), "{said}");
        assert!(said.contains(reason), "{said}");
    }
    let level = trigger("").replace("trigger-m4kd", "level");
    assert!(read(&room(&level)).unwrap_err().contains("means the level"));
}

#[test]
fn an_old_map_of_letters_is_kept_and_says_what_to_do() {
    let old = r#"{
  "format": "tickora-level 0",
  "name": "Cellar",
  "objects": [
    {
      "id": "tiles-abqy",
      "kind": "tiles",
      "at": [0, 0, 0],
      "set": {
        "rows": [
          "S..D",
          "M..E"
        ]
      }
    }
  ]
}
"#;
    let level = read(old).unwrap();
    assert_eq!(level.write(), old);
    let warnings = level.warnings(&Kinds::engine());
    assert_eq!(warnings.len(), 1);
    let said = warnings[0].to_string();
    for words in ["tiles-abqy: is a map of letters", "then delete this object"] {
        assert!(said.contains(words), "{said}");
    }
}
