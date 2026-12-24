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
