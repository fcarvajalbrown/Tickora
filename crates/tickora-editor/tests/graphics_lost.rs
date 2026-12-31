#[allow(dead_code)]
#[path = "../examples/shared/cellar.rs"]
mod cellar;
#[allow(dead_code)]
mod common;
#[path = "shared/hands.rs"]
#[allow(dead_code)]
mod hands;

use common::Folder;
use egui::ViewportCommand;
use hands::{GRAPHICS, Hands};
use tickora_core::path::AssetPath;
use tickora_editor::settings::SettingsFile;
use tickora_project::{Author, Backups, Command, Edit, Field};

const MINE: &str = "Renamed by me";

#[test]
fn an_editor_that_loses_its_graphics_keeps_the_unsaved_work_and_closes() {
    let folder = Folder::new("graphics-lost");
    cellar::write(folder.path()).unwrap();
    let size = (640, 360);
    let mut hands = Hands::with(Some(folder.path()), SettingsFile::default(), size);
    hands.editor.app_mut().keep_backups();
    hands.idle(2);
    let id = hands.objects()[0].id().clone();
    let file = AssetPath::new(cellar::LEVEL).unwrap();
    let rename = Edit::Change(id, Field::Name(MINE.to_string()));
    let project = hands.editor.app_mut().project_mut().unwrap();
    project
        .run(Author::Person, "Rename", vec![Command::new(&file, rename)])
        .unwrap();
    hands.idle(1);
    let never_saved = || {
        let backups = Backups::open(folder.path()).unwrap();
        backups.never_saved().unwrap().len()
    };
    assert_eq!(never_saved(), 0);

    hands.editor.do_not_wait_for_small_pictures();
    GRAPHICS.device().destroy();
    assert!(GRAPHICS.find_loss().is_some());
    let commands = hands.does(Vec::new());
    assert!(commands.contains(&ViewportCommand::Close), "{commands:?}");
    assert!(!commands.contains(&ViewportCommand::CancelClose));
    assert_eq!(never_saved(), 1);
}
