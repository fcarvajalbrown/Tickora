#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "common/walker.rs"]
mod walker;

use common::Folder;
use tickora_core::path::AssetPath;
use tickora_editor::game::LinkedGame;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_project::{Author, Backups, Command, Edit, Why};
use tickora_render::{AdapterChoice, GraphicsDevice};
use walker::Walker;

#[test]
fn what_is_not_saved_is_on_the_disk_before_the_game_runs_its_first_tick() {
    let folder = Folder::new("before-play");
    cellar::write(folder.path()).unwrap();
    assert!(folder.file(cellar::LEVEL).is_file());
    let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
    let project = OpenProject::open(folder.path()).unwrap();
    let game = LinkedGame::new::<Walker>(folder.path());
    let mut editor = Screenless::new(&graphics, LayoutFile::none(), Some(project), (960, 540))
        .unwrap()
        .with_game(Some(game));
    editor.app_mut().keep_backups();
    editor.frame(Vec::new());
    let file = cellar::LEVEL.replace(".level.json", ".rhai");
    let script = AssetPath::new(&file).unwrap();
    let words = "fn unsaved(me, who) {}";
    let edit = Edit::Script(Some(words.to_string()));
    let project = editor.app_mut().project_mut().unwrap();
    project
        .run(Author::Person, "Write", vec![Command::new(&script, edit)])
        .unwrap();
    let unsaved = || {
        let backups = Backups::open(folder.path()).unwrap();
        backups.never_saved().unwrap()
    };
    assert!(unsaved().is_empty());
    editor.app_mut().play_from(7).unwrap();
    assert_eq!(editor.app().play().unwrap().ticks(), 0);
    let kept = unsaved();
    assert_eq!(
        kept.iter().map(|it| it.why()).collect::<Vec<_>>(),
        [Why::Unsaved]
    );
    let work = kept[0].unsaved_work().unwrap();
    let written = work.iter().find(|it| it.file == script).unwrap();
    assert_eq!(written.now, words.as_bytes());
}
