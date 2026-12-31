#[allow(dead_code)]
#[path = "../examples/shared/cellar.rs"]
mod cellar;
#[allow(dead_code)]
mod common;
#[path = "shared/hands.rs"]
#[allow(dead_code)]
mod hands;

use std::panic::{AssertUnwindSafe, catch_unwind};

use common::Folder;
use hands::Hands;
use tickora_core::path::AssetPath;
use tickora_editor::settings::SettingsFile;
use tickora_project::{Author, Backups, Command, Edit, Field};

#[test]
fn an_editor_that_breaks_keeps_the_unsaved_work() {
    let folder = Folder::new("editor-breaks");
    cellar::write(folder.path()).unwrap();
    let size = (640, 360);
    let mut hands = Hands::with(Some(folder.path()), SettingsFile::default(), size);
    hands.editor.app_mut().keep_backups();
    hands.idle(2);
    let id = hands.objects()[0].id().clone();
    let file = AssetPath::new(cellar::LEVEL).unwrap();
    let rename = Edit::Change(id, Field::Name("Renamed by me".to_string()));
    let project = hands.editor.app_mut().project_mut().unwrap();
    project
        .run(Author::Person, "Rename", vec![Command::new(&file, rename)])
        .unwrap();
    let never_saved = || {
        let backups = Backups::open(folder.path()).unwrap();
        backups.never_saved().unwrap().len()
    };
    assert_eq!(never_saved(), 0);
    let broken = catch_unwind(AssertUnwindSafe(move || {
        hands.idle(1);
        panic!("the editor breaks");
    }));
    assert!(broken.is_err());
    assert_eq!(never_saved(), 1);
}
