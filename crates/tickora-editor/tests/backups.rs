#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "shared/hands.rs"]
#[allow(dead_code)]
mod hands;

use std::path::Path;
use std::process::{Command as Program, Stdio};
use std::time::{Duration, Instant};

use common::Folder;
use egui::{Key, Modifiers, PointerButton, vec2};
use hands::Hands;
use tickora_core::path::AssetPath;
use tickora_editor::settings::SettingsFile;
use tickora_project::{
    Author, BACKUP_FOLDER, Backup, Backups, Command, Edit, Field, Keep, Kinds, Level, ObjectId,
    Why, script_of,
};

const LETTERS: &str = r#######"{
  "format": "tickora-level 0",
  "name": "Old cellar",
  "objects": [
    {
      "id": "tiles-abqy",
      "kind": "tiles",
      "at": [0, 0, 0],
      "set": {
        "rows": [
          "#####",
          "#S.E#"
        ]
      }
    }
  ]
}
"#######;
const FRAMES_IN_A_SECOND: usize = 12;
const UNTIL_KEPT: usize = 11 * FRAMES_IN_A_SECOND;
const MINE: &str = "Renamed by me";
const WORDS: &str = "fn mine(me, who) {}";
const LIVES_IN: &str = "TICKORA_EDITOR_THAT_IS_KILLED";
const PATIENCE: Duration = Duration::from_secs(120);
const OFFER: &str = "Bring back what was not saved?";
const CLASH: &str = "Another program changed what you changed too. Which one stays?";

fn opened(folder: &Path) -> Hands {
    let size = (1280, 720);
    let mut hands = Hands::with(Some(folder), SettingsFile::default(), size);
    hands.editor.app_mut().keep_backups();
    hands.idle(4);
    hands
}

fn room(name: &str) -> (Folder, Hands) {
    let folder = Folder::new(name);
    cellar::write(folder.path()).unwrap();
    let hands = opened(folder.path());
    (folder, hands)
}

fn level_file() -> AssetPath {
    AssetPath::new(cellar::LEVEL).unwrap()
}

fn runs(hands: &mut Hands, name: &str, commands: Vec<Command>) {
    let project = hands.editor.app_mut().project_mut().unwrap();
    project.run(Author::Person, name, commands).unwrap();
    hands.idle(1);
}

fn first_object(hands: &Hands) -> ObjectId {
    hands.objects()[0].id().clone()
}

fn rename(hands: &mut Hands, name: &str) {
    let edit = Edit::Change(first_object(hands), Field::Name(name.to_string()));
    let command = Command::new(&level_file(), edit);
    runs(hands, "Rename", vec![command]);
}

fn first_name(hands: &Hands) -> String {
    hands.objects()[0].name.clone()
}

fn on_disk(folder: &Folder) -> Level {
    let bytes = std::fs::read(folder.file(cellar::LEVEL)).unwrap();
    Level::read(&Kinds::engine(), &bytes).unwrap()
}

fn changes_on_disk(folder: &Folder, change: impl FnOnce(&mut Level)) -> String {
    let mut level = on_disk(folder);
    change(&mut level);
    let text = level.write();
    std::fs::write(folder.file(cellar::LEVEL), &text).unwrap();
    text
}

fn renamed_on_disk(folder: &Folder, id: &ObjectId, name: &str) -> String {
    changes_on_disk(folder, |level| {
        level.object_mut(id).unwrap().name = name.to_string();
    })
}

fn whys(folder: &Folder) -> Vec<Why> {
    let all = Backups::open(folder.path()).unwrap().all().unwrap();
    all.iter().map(Backup::why).collect()
}

#[test]
fn a_level_edited_by_another_program_becomes_one_step() {
    let (folder, mut hands) = room("backups-outside");
    let before = std::fs::read_to_string(folder.file(cellar::LEVEL)).unwrap();
    let id = first_object(&hands);
    let theirs = changes_on_disk(&folder, |level| {
        level.name = "Attic".to_string();
        level.object_mut(&id).unwrap().name = "Theirs".to_string();
    });
    hands.idle(FRAMES_IN_A_SECOND);
    let shown = |hands: &Hands| hands.app().project().unwrap().level().unwrap().write();
    assert_eq!(shown(&hands), theirs);
    assert_eq!(hands.steps(), [format!("Read {} again", cellar::LEVEL)]);
    assert!(hands.shows(&format!("Read {} again", cellar::LEVEL)));
    assert!(!hands.app().project().unwrap().has_unsaved_changes());
    assert!(whys(&folder).contains(&Why::Opened));
    hands.key(Modifiers::COMMAND, Key::Z);
    assert_eq!(shown(&hands), before);
}

#[test]
fn a_save_by_the_editor_makes_no_step() {
    let (folder, mut hands) = room("backups-own-save");
    rename(&mut hands, MINE);
    hands.key(Modifiers::COMMAND, Key::S);
    hands.idle(3 * FRAMES_IN_A_SECOND);
    assert_eq!(on_disk(&folder).objects().next().unwrap().name, MINE);
    assert_eq!(hands.steps(), ["Rename"]);
    assert!(hands.shows(&format!("Saved {}", cellar::LEVEL)));
}

#[test]
fn the_same_setting_changed_on_both_sides_asks_which_one_stays() {
    for (answer, stays) in [("Keep Mine", MINE), ("Take the Other", "Theirs")] {
        let (folder, mut hands) = room("backups-clash");
        rename(&mut hands, MINE);
        let theirs = renamed_on_disk(&folder, &first_object(&hands), "Theirs");
        hands.idle(FRAMES_IN_A_SECOND);
        assert!(hands.shows(CLASH), "{:?}", hands.all_texts());
        hands.keep_picture("backups-clash");
        assert_eq!(hands.steps(), ["Rename"]);
        hands.choose(&["Decide Later"]);
        hands.idle(3 * FRAMES_IN_A_SECOND);
        assert!(!hands.shows(CLASH));
        hands.key(Modifiers::COMMAND, Key::S);
        assert!(hands.shows(CLASH));
        let now = std::fs::read_to_string(folder.file(cellar::LEVEL)).unwrap();
        assert_eq!(now, theirs);
        hands.choose(&[answer]);
        assert!(!hands.shows(CLASH));
        assert_eq!(first_name(&hands), stays);
        hands.key(Modifiers::COMMAND, Key::S);
        assert_eq!(on_disk(&folder).objects().next().unwrap().name, stays);
    }
}

#[test]
#[ignore = "the editor that the test below kills"]
fn an_editor_works_until_it_is_killed() {
    let Some(folder) = std::env::var_os(LIVES_IN) else {
        return;
    };
    let mut hands = opened(Path::new(&folder));
    rename(&mut hands, MINE);
    let script = script_of(&level_file()).unwrap();
    let words = Edit::Script(Some(WORDS.to_string()));
    runs(&mut hands, "Write", vec![Command::new(&script, words)]);
    let start = Instant::now();
    while start.elapsed() < PATIENCE {
        hands.idle(1);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn killed_while_working(name: &str) -> Folder {
    let folder = Folder::new(name);
    cellar::write(folder.path()).unwrap();
    let mut editor = Program::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "an_editor_works_until_it_is_killed"])
        .env(LIVES_IN, folder.path())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while !whys(&folder).contains(&Why::Unsaved) && start.elapsed() < PATIENCE {
        std::thread::sleep(Duration::from_millis(20));
    }
    let was_running = editor.try_wait().unwrap().is_none();
    editor.kill().unwrap();
    editor.wait().unwrap();
    assert!(was_running, "it ended by itself");
    folder
}

#[test]
fn a_killed_editor_offers_what_was_not_saved() {
    let folder = killed_while_working("backups-killed");
    let before = std::fs::read_to_string(folder.file(cellar::LEVEL)).unwrap();
    let mut hands = opened(folder.path());
    let old = first_name(&hands);
    assert!(hands.shows(OFFER), "{:?}", hands.all_texts());
    hands.keep_picture("backups-offer");
    assert_ne!(old, MINE);
    hands.choose(&["Bring It Back"]);
    assert_eq!(first_name(&hands), MINE);
    assert_eq!(hands.steps(), ["Bring back a backup"]);
    let script = script_of(&level_file()).unwrap();
    let project = hands.app().project().unwrap();
    assert_eq!(project.project().script(&script), Some(WORDS));
    assert!(project.has_unsaved_changes());
    let now = std::fs::read_to_string(folder.file(cellar::LEVEL)).unwrap();
    assert_eq!(now, before);
    let whys = whys(&folder);
    assert!(whys.contains(&Why::Unsaved) && whys.contains(&Why::Left));
    hands.key(Modifiers::COMMAND, Key::Z);
    assert_eq!(first_name(&hands), old);
    assert!(!hands.app().project().unwrap().has_unsaved_changes());
    drop(hands);
    assert!(!opened(folder.path()).shows(OFFER));
}

#[test]
fn a_backup_older_than_the_file_never_wins_by_itself() {
    let folder = killed_while_working("backups-older");
    let mut hands = opened(folder.path());
    let id = first_object(&hands);
    let newer = renamed_on_disk(&folder, &id, "Newer");
    hands = {
        drop(hands);
        opened(folder.path())
    };
    hands.choose(&["Bring It Back"]);
    assert!(hands.shows("This was changed after the backup was made. Which one stays?"));
    assert_eq!(first_name(&hands), "Newer");
    hands.choose(&["Keep What Is There"]);
    assert_eq!(first_name(&hands), "Newer");
    let script = script_of(&level_file()).unwrap();
    let project = hands.app().project().unwrap().project();
    assert_eq!(project.script(&script), Some(WORDS));
    let now = std::fs::read_to_string(folder.file(cellar::LEVEL)).unwrap();
    assert_eq!(now, newer);
}

#[test]
fn what_is_left_on_purpose_is_not_offered_but_can_be_brought_back_from_the_list() {
    let (folder, mut hands) = room("backups-list");
    let old = first_name(&hands);
    rename(&mut hands, MINE);
    hands.idle(UNTIL_KEPT);
    assert!(whys(&folder).contains(&Why::Unsaved));
    let project = hands.editor.app_mut().project_mut().unwrap();
    project.leave_unsaved_work();
    drop(hands);
    let mut hands = opened(folder.path());
    assert!(!hands.shows(OFFER));
    assert_eq!(first_name(&hands), old);
    hands.choose(&["File", "Backups..."]);
    assert!(hands.shows("Not saved when the editor closed"));
    hands.keep_picture("backups-list");
    let row = hands.find("Not saved when the editor closed").center().y;
    let button = hands.find("Bring Back...").center();
    hands.click_with(egui::pos2(button.x, row), PointerButton::Primary);
    assert!(hands.shows("Bring back this backup?"));
    assert_eq!(first_name(&hands), old);
    hands.choose(&["Bring Back"]);
    assert_eq!(first_name(&hands), MINE);
    hands.key(Modifiers::COMMAND, Key::Z);
    assert_eq!(first_name(&hands), old);
}

#[test]
fn an_editor_that_was_not_asked_to_keeps_no_backup() {
    let folder = Folder::new("backups-none");
    cellar::write(folder.path()).unwrap();
    let size = (1280, 720);
    let mut hands = Hands::with(Some(folder.path()), SettingsFile::default(), size);
    rename(&mut hands, MINE);
    hands.idle(UNTIL_KEPT);
    hands.moves(egui::Pos2::ZERO + vec2(5.0, 5.0));
    assert!(!folder.file(BACKUP_FOLDER).exists());
}

#[test]
fn a_saved_level_taken_back_is_in_the_backup_before_it_leaves_and_redo_brings_it_back() {
    let (folder, mut hands) = room("backups-taken-back");
    hands.choose(&["File", "Save Level As..."]);
    hands.key(Modifiers::COMMAND, Key::A);
    hands.writes("Attic");
    hands.key(Modifiers::NONE, Key::Enter);
    let attic = AssetPath::new("levels/attic.level.json").unwrap();
    let bytes = std::fs::read(folder.file(attic.as_str())).unwrap();
    hands.key(Modifiers::COMMAND, Key::Z);
    rename(&mut hands, MINE);
    hands.key(Modifiers::COMMAND, Key::S);
    assert!(!folder.file(attic.as_str()).exists());
    assert_eq!(on_disk(&folder).objects().next().unwrap().name, MINE);
    let all = Backups::open(folder.path()).unwrap().all().unwrap();
    let copy = (attic.clone(), bytes.clone());
    let is_kept =
        |backup: &Backup| backup.why() == Why::Save && backup.read_files().unwrap().contains(&copy);
    assert!(all.iter().any(is_kept));

    let project = hands.editor.app_mut().project_mut().unwrap();
    let new = tickora_project::new_level(project.project(), "Yard").unwrap();
    project.run(Author::Agent, &new.step, new.commands).unwrap();
    project.save().unwrap();
    let yard = std::fs::read(folder.file(new.file.as_str())).unwrap();
    project.undo().unwrap();
    project.save().unwrap();
    assert!(!folder.file(new.file.as_str()).exists());
    project.redo().unwrap();
    project.save().unwrap();
    assert_eq!(std::fs::read(folder.file(new.file.as_str())).unwrap(), yard);
}

#[test]
fn a_level_brought_back_after_another_program_took_it_can_be_taken_back_again() {
    let (folder, hands) = room("backups-brought-back");
    let attic = AssetPath::new("levels/attic.level.json").unwrap();
    std::fs::copy(folder.file(cellar::LEVEL), folder.file(attic.as_str())).unwrap();
    drop(hands);
    let mut hands = opened(folder.path());
    let bytes = std::fs::read(folder.file(attic.as_str())).unwrap();
    std::fs::remove_file(folder.file(attic.as_str())).unwrap();
    hands.idle(4 * FRAMES_IN_A_SECOND);
    let project = hands.editor.app_mut().project_mut().unwrap();
    assert!(project.project().level(&attic).is_none());
    let all = project.backups().unwrap().all().unwrap();
    let has_it = |backup: &&Backup| {
        let files = backup.read_files().unwrap();
        files.iter().any(|(file, _)| *file == attic)
    };
    let backup = all.iter().find(has_it).unwrap().clone();
    assert_eq!(project.bring_back(&backup, Keep::Mine), Ok(true));
    project.save().unwrap();
    assert_eq!(std::fs::read(folder.file(attic.as_str())).unwrap(), bytes);
    project.undo().unwrap();
    project.save().unwrap();
    assert!(!folder.file(attic.as_str()).exists());
    project.undo().unwrap();
    project.save().unwrap();
    assert_eq!(std::fs::read(folder.file(attic.as_str())).unwrap(), bytes);
    project.redo().unwrap();
    project.save().unwrap();
    assert!(!folder.file(attic.as_str()).exists());
}

#[test]
fn undoing_a_shared_graph_leaves_the_level_on_the_screen() {
    let (folder, mut hands) = room("backups-shared-graph");
    let attic = AssetPath::new("levels/zone.level.json").unwrap();
    std::fs::copy(folder.file(cellar::LEVEL), folder.file(attic.as_str())).unwrap();
    let project = hands.editor.app_mut().project_mut().unwrap();
    project.read_again().unwrap();
    project.show_level(&attic).unwrap();
    let graph = AssetPath::new("graphs/doors.graph.json").unwrap();
    let text = r#"{"format": "tickora-graph 0", "functions": {}}"#;
    let write = Command::new(&graph, Edit::Script(Some(text.to_string())));
    project.run(Author::Agent, "Write", vec![write]).unwrap();
    project.undo().unwrap();
    assert_eq!(*project.file(), attic);
    project.redo().unwrap();
    assert_eq!(*project.file(), attic);
}

#[test]
fn an_old_map_of_letters_keeps_its_bytes_through_save_as_and_the_backups() {
    let folder = Folder::new("backups-letters");
    cellar::write(folder.path()).unwrap();
    std::fs::write(folder.file(cellar::LEVEL), LETTERS).unwrap();
    let mut hands = opened(folder.path());
    hands.choose(&["File", "Save Level As..."]);
    hands.key(Modifiers::COMMAND, Key::A);
    hands.writes("Attic");
    hands.key(Modifiers::NONE, Key::Enter);
    let copy = std::fs::read_to_string(folder.file("levels/attic.level.json")).unwrap();
    assert_eq!(copy, LETTERS.replace("Old cellar", "Attic"));
    let old = || std::fs::read_to_string(folder.file(cellar::LEVEL)).unwrap();
    assert_eq!(old(), LETTERS);

    rename(&mut hands, MINE);
    let project = hands.editor.app_mut().project_mut().unwrap();
    project.save().unwrap();
    assert!(old().contains(MINE));
    let all = Backups::open(folder.path()).unwrap().all().unwrap();
    let kept = (level_file(), LETTERS.as_bytes().to_vec());
    let has_it = |backup: &&Backup| backup.read_files().unwrap().contains(&kept);
    let backup = all.iter().find(has_it).unwrap();
    let project = hands.editor.app_mut().project_mut().unwrap();
    assert_eq!(project.bring_back(backup, Keep::Mine), Ok(true));
    project.save().unwrap();
    assert_eq!(old(), LETTERS);
}
