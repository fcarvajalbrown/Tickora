mod common;

use std::fs;

use common::Folder;
use tickora_editor::fields::{Target, sections};
use tickora_editor::open::OpenProject;
use tickora_project::ObjectId;

const PROJECT: &str = r#"{"format": "tickora-project 0", "name": "Mine"}"#;
const DOOR: &str = r#"{"format": "tickora-kind 0", "name": "iron_door", "from": "door",
  "help": "The heavy doors", "set": {"model": "meshes/iron_door.glb", "swing_time": 2.5}}"#;
const LEVEL: &str = r#"{"format": "tickora-level 0", "objects": [
  {"id": "iron_door-n7qe", "kind": "iron_door", "at": [0, 0, 0]}]}"#;

#[test]
fn a_kind_of_the_project_is_known_and_shows_its_settings() {
    let folder = Folder::new("kinds");
    for inside in ["levels", "kinds"] {
        fs::create_dir_all(folder.file(inside)).unwrap();
    }
    for (file, text) in [
        ("tickora.json", PROJECT),
        ("kinds/iron_door.kind.json", DOOR),
        ("levels/cellar.level.json", LEVEL),
    ] {
        fs::write(folder.file(file), text).unwrap();
    }
    let open = OpenProject::open(folder.path()).unwrap();
    let kinds = open.project().kinds();
    assert_eq!(kinds.get("iron_door").unwrap().help(), "The heavy doors");
    let target = Target::Object(ObjectId::new("iron_door-n7qe").unwrap());
    let shown = sections(open.level().unwrap(), kinds, &target).unwrap();
    let settings = &shown.last().unwrap().entries;
    let swing = settings.iter().find(|it| it.label == "Swing Time").unwrap();
    assert_eq!(swing.value.to_json().print().trim(), "2.5");
    assert_eq!(swing.default.as_ref(), Some(&swing.value));
}
