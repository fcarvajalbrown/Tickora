#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "shared/hands.rs"]
#[allow(dead_code)]
mod hands;

use common::Folder;
use egui::{Key, Modifiers};
use hands::Hands;
use tickora_core::path::AssetPath;
use tickora_editor::settings::SettingsFile;

const FRAMES_IN_A_SECOND: usize = 12;
const MATERIAL: &str = r#"{
  "format": "tickora-material",
  "version": 0,
  "color": [0.5, 0.75, 0.55],
  "rough": 0.3
}"#;

fn room(name: &str) -> (Folder, Hands) {
    let folder = Folder::new(name);
    cellar::write(folder.path()).unwrap();
    let size = (1280, 720);
    let hands = Hands::with(Some(folder.path()), SettingsFile::default(), size);
    (folder, hands)
}

fn script(hands: &Hands, file: &str) -> Option<String> {
    let project = hands.app().project().unwrap().project();
    let file = AssetPath::new(file).unwrap();
    project.script(&file).map(str::to_string)
}

#[test]
fn a_script_is_read_when_it_is_written_and_again_when_it_changes() {
    let (folder, mut hands) = room("outside-script");
    let file = cellar::LEVEL.replace(".level.json", ".rhai");
    let [first, second] = ["fn f(me, who) {}", "fn f(me, who) { say(\"Hush.\"); }"];
    std::fs::write(folder.file(&file), first).unwrap();
    hands.idle(FRAMES_IN_A_SECOND);
    assert_eq!(script(&hands, &file).as_deref(), Some(first));
    assert!(hands.steps().is_empty());
    assert!(hands.shows(&format!("Read {file} again")));
    std::fs::write(folder.file(&file), second).unwrap();
    hands.idle(FRAMES_IN_A_SECOND);
    assert_eq!(script(&hands, &file).as_deref(), Some(second));
    assert_eq!(hands.steps(), [format!("Read {file} again")]);
    assert!(!hands.app().project().unwrap().has_unsaved_changes());
    hands.key(Modifiers::COMMAND, Key::Z);
    assert_eq!(script(&hands, &file).as_deref(), Some(first));
}

#[test]
fn a_material_is_drawn_as_soon_as_its_file_is_there() {
    let (folder, mut hands) = room("outside-material");
    let rock = |hands: &Hands| {
        let assets = hands.app().project().unwrap().assets();
        assets.set().materials.get("rock").copied()
    };
    let (before, pictures) = (rock(&hands), hands.app().view().pictures());
    hands.idle(FRAMES_IN_A_SECOND);
    assert_eq!(hands.app().view().pictures(), pictures);
    std::fs::create_dir_all(folder.file("assets/materials")).unwrap();
    std::fs::write(folder.file("assets/materials/rock.material.json"), MATERIAL).unwrap();
    hands.idle(FRAMES_IN_A_SECOND);
    assert!(rock(&hands).is_some() && rock(&hands) != before);
    assert!(hands.app().view().pictures() > pictures);
    assert!(hands.shows("Read assets/materials/rock.material.json again"));
}
