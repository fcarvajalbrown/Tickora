mod common;
#[path = "shared/hands.rs"]
#[allow(dead_code)]
mod hands;

use std::fs;
use std::path::{Path, PathBuf};

use common::Folder;
use egui::{Key, Modifiers};
use hands::Hands;
use tickora_editor::settings::SettingsFile;
use tickora_project::{Backups, Why};

const CELLAR: &str = "levels/cellar.level.json";
const ASKS: &str = "Convert game?";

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

fn old_game(name: &str) -> (Folder, PathBuf) {
    let folder = Folder::new(name);
    let root = folder.file("game");
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    copy_all(&crates.join("tickora-project/tests/old/last"), &root);
    let assets = crates.join("../templates/starter/assets");
    copy_all(&assets, &root.join("assets"));
    (folder, root)
}

fn empty_handed() -> Hands {
    let mut hands = Hands::with(None, SettingsFile::default(), (1280, 720));
    hands.editor.app_mut().keep_backups();
    hands
}

fn wishes(hands: &mut Hands, root: &Path) {
    hands.key(Modifiers::COMMAND, Key::O);
    hands
        .editor
        .app_mut()
        .take_folder(Some(root.to_path_buf()));
    hands.idle(4);
}

fn cellar(root: &Path) -> String {
    fs::read_to_string(root.join(CELLAR)).unwrap()
}

#[test]
fn a_no_opens_nothing_and_changes_nothing() {
    let (_folder, root) = old_game("old-no");
    let before = cellar(&root);
    let mut hands = empty_handed();
    wishes(&mut hands, &root);
    assert!(hands.shows(ASKS), "{:?}", hands.all_texts());
    hands.keep_picture("convert-asks");
    hands.choose(&["Do Not Open"]);
    assert!(!hands.shows(ASKS));
    wishes(&mut hands, &root);
    hands.key(Modifiers::NONE, Key::Escape);
    assert!(!hands.shows(ASKS));
    assert!(hands.app().project().is_none());
    assert_eq!(cellar(&root), before);
    assert!(!root.join("work").exists());
}

#[test]
fn a_yes_converts_opens_and_shows_what_changed() {
    let (_folder, root) = old_game("old-yes");
    let before = cellar(&root);
    let mut hands = empty_handed();
    wishes(&mut hands, &root);
    hands.choose(&["Convert and Open"]);
    hands.idle(4);
    assert!(
        hands.shows("The project was converted"),
        "{:?}",
        hands.all_texts()
    );
    assert!(hands.shows("What changed"));
    hands.keep_picture("convert-done");
    hands.choose(&["Close"]);
    assert!(!hands.shows("The project was converted"));
    let project = hands.app().project().unwrap();
    assert_eq!(project.file().as_str(), CELLAR);
    assert!(!project.has_unsaved_changes());
    assert!(hands.objects().len() > 300);
    let kept = Backups::listed(&root).unwrap();
    let kept = kept.iter().find(|it| it.why() == Why::Converted).unwrap();
    let old = fs::read_to_string(kept.folder().join(CELLAR)).unwrap();
    assert_eq!(old, before);

    let mut again = empty_handed();
    wishes(&mut again, &root);
    assert!(!again.shows(ASKS));
    assert!(again.app().project().is_some());
}

#[test]
fn a_project_of_a_newer_engine_is_not_opened_and_says_why() {
    let (_folder, root) = old_game("old-newer");
    let newer = cellar(&root).replace("tickora-level 0", "tickora-level 9");
    fs::write(root.join(CELLAR), &newer).unwrap();
    let mut hands = empty_handed();
    wishes(&mut hands, &root);
    assert!(hands.app().project().is_none());
    let texts = hands.all_texts();
    let told = |text: &String| text.contains("a newer Tickora made this project");
    assert!(texts.iter().any(told), "{texts:?}");
    assert_eq!(cellar(&root), newer);
    assert!(!root.join("work").exists());
}
