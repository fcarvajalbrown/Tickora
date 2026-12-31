#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "common/walker.rs"]
mod walker;

use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use common::Folder;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2};
use tickora_core::path::AssetPath;
use tickora_editor::game::LinkedGame;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_editor::play::SESSION;
use tickora_editor::settings::SettingsFile;
use tickora_link::{Client, Failed, Found, ManyDeletes, PlayOrder, Question, Reply, Rule};
use tickora_project::{
    Author, Backup, Backups, Command, Edit, Field, Hundredths, Json, Keep, Kinds, Level, Named,
    Object, ObjectId, Saving, Value, Why,
};
use tickora_render::{AdapterChoice, GraphicsDevice};
use walker::Walker;

const ITEM: &str = "items/fuse.item.json";
const FUSE: &str = r#"{"format": "tickora-item 0", "label": "fuse", "model": "a.glb"}"#;
const ATTIC: &str = "levels/attic.level.json";
const PATIENCE: Duration = Duration::from_secs(60);
const UNTIL_WORK_IS_KEPT: usize = 120;
const THREE_LOOKS_AT_THE_DISK: usize = 40;
const FILES: &str = "Another program changed what you changed too. Which one stays?";
const OFFER: &str = "Bring back what was not saved?";
const DELETES: &str = "The agent wants to delete:";

static GRAPHICS: LazyLock<GraphicsDevice> =
    LazyLock::new(|| GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap());

struct Desk {
    editor: Screenless,
    folder: Folder,
}

fn about(file: &str) -> Question {
    Question::DeleteFile(AssetPath::new(file).unwrap())
}

impl Desk {
    fn new(name: &str) -> Desk {
        let folder = Folder::new(name);
        cellar::write(folder.path()).unwrap();
        std::fs::create_dir_all(folder.file("items")).unwrap();
        std::fs::write(folder.file(ITEM), FUSE).unwrap();
        std::fs::copy(folder.file(cellar::LEVEL), folder.file(ATTIC)).unwrap();
        Desk::open(folder)
    }

    fn with_backups(name: &str) -> Desk {
        Desk::new(name).keeping_backups()
    }

    fn keeping_backups(mut self) -> Desk {
        self.editor.app_mut().keep_backups();
        self.idle(4);
        self
    }

    fn killed_and_opened_again(self) -> Desk {
        let Desk { editor, folder } = self;
        drop(editor);
        Desk::open(folder).keeping_backups()
    }

    fn open(folder: Folder) -> Desk {
        let project = OpenProject::open(folder.path()).unwrap();
        let game = LinkedGame::new::<Walker>(folder.path());
        let size = (1280, 720);
        let editor = Screenless::new(&GRAPHICS, LayoutFile::none(), Some(project), size);
        let mut editor = editor.unwrap().with_game(Some(game));
        let app = editor.app_mut();
        app.let_agents_ask_again_after(Duration::ZERO);
        app.link_agents();
        let mut desk = Desk { editor, folder };
        desk.idle(4);
        desk
    }

    fn with_many(name: &str, rule: Rule, above: u32) -> Desk {
        let Desk { editor, folder } = Desk::new(name);
        let mut settings = SettingsFile::default();
        settings.change(|it| it.agent_deletes = ManyDeletes { rule, above });
        let editor = editor.with_settings(settings);
        Desk { editor, folder }
    }

    fn ids(&mut self) -> Vec<ObjectId> {
        let level = AssetPath::new(cellar::LEVEL).unwrap();
        let level = self.project().project().level(&level).unwrap();
        level.objects().map(|object| object.id().clone()).collect()
    }

    fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.editor.frame(Vec::new());
        }
    }

    fn link(&self) -> Client {
        match Client::find(self.folder.path()) {
            Found::Linked(client) => client,
            _ => panic!("the editor does not listen"),
        }
    }

    fn while_asked<T: Send>(&mut self, asks: impl FnOnce() -> T + Send) -> T {
        std::thread::scope(|scope| {
            let asking = scope.spawn(asks);
            let began = Instant::now();
            while !asking.is_finished() {
                assert!(began.elapsed() < PATIENCE, "the link hangs");
                self.editor.frame(Vec::new());
                std::thread::sleep(Duration::from_millis(1));
            }
            asking.join().unwrap()
        })
    }

    fn asks(&mut self, client: &mut Client, about: &Question, again: Option<u64>) -> Reply {
        self.while_asked(|| client.ask_the_person(about, again).unwrap())
    }

    fn sees(&self, words: &str) -> bool {
        let texts = self.editor.texts();
        texts.iter().any(|text| text.text.contains(words))
    }

    fn keeps_a_picture(&self, name: &str) {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/live");
        std::fs::create_dir_all(&folder).unwrap();
        let picture = self.editor.picture().unwrap().to_png().unwrap();
        std::fs::write(folder.join(name), picture).unwrap();
    }

    fn click(&mut self, at: Pos2) {
        self.editor.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            self.editor.frame(vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.idle(3);
    }

    fn press(&mut self, words: &str) {
        let texts = self.editor.texts();
        let button = texts.iter().rev().find(|text| text.text == words);
        let at = button.unwrap_or_else(|| panic!("no {words:?}")).place;
        self.click(at.center());
    }

    fn press_twice(&mut self, words: &str) {
        let texts = self.editor.texts();
        let button = texts.iter().rev().find(|text| text.text == words).unwrap();
        let pos = button.place.center();
        self.editor.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false, true, false] {
            if pressed {
                self.idle(3);
            }
            self.editor.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.editor.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
        self.idle(3);
    }

    fn project(&mut self) -> &mut OpenProject {
        self.editor.app_mut().project_mut().unwrap()
    }

    fn steps(&mut self) -> Vec<(Author, String)> {
        let done = self.project().project().done();
        done.map(|step| (step.by(), step.name().to_string()))
            .collect()
    }

    fn backups(&self, why: Why) -> Vec<Backup> {
        let all = Backups::open(self.folder.path()).unwrap().all().unwrap();
        all.into_iter().filter(|it| it.why() == why).collect()
    }

    fn person(&mut self, file: &str, edits: Vec<Edit>) {
        let file = AssetPath::new(file).unwrap();
        let commands = edits.into_iter().map(|edit| Command::new(&file, edit));
        let ran = self
            .project()
            .run(Author::Person, "Work", commands.collect());
        assert!(ran.unwrap().is_some());
    }

    fn renames(&mut self, level: &str, id: &ObjectId, name: &str) {
        let edit = Edit::Change(id.clone(), Field::Name(name.to_string()));
        self.person(level, vec![edit]);
    }

    fn agent_renames(&mut self, client: &mut Client, id: &ObjectId, name: &str) {
        let level = AssetPath::new(cellar::LEVEL).unwrap();
        let edit = Edit::Change(id.clone(), Field::Name(name.to_string()));
        let commands = vec![Command::new(&level, edit)];
        self.while_asked(|| client.run("Rename", &commands).unwrap());
    }

    fn agent_works_for_a_night(&mut self, client: &mut Client, id: &ObjectId) {
        for turn in 0..30 {
            self.agent_renames(client, id, &format!("Turn {turn}"));
            self.while_asked(|| client.save().unwrap());
        }
    }

    fn closes_and_has(self, words: &str) -> bool {
        let Desk { editor, folder } = self;
        drop(editor);
        let all = Backups::open(folder.path()).unwrap().all().unwrap();
        let has = |bytes: &[u8]| String::from_utf8_lossy(bytes).contains(words);
        all.iter()
            .flat_map(|backup| backup.read_files().unwrap())
            .any(|(_, bytes)| has(&bytes))
    }

    fn has_a_backup_of(&self, words: &str) -> bool {
        let all = Backups::open(self.folder.path()).unwrap().all().unwrap();
        let mut files = all.iter().flat_map(|backup| backup.read_files().unwrap());
        files.any(|(_, bytes)| String::from_utf8_lossy(&bytes).contains(words))
    }

    fn name_of(&mut self, id: &ObjectId) -> String {
        let level = AssetPath::new(cellar::LEVEL).unwrap();
        let level = self.project().project().level(&level).unwrap();
        level.object(id).unwrap().name.clone()
    }

    fn is_on_disk(&self, file: &str) -> bool {
        self.folder.file(file).exists()
    }
}

#[test]
fn nothing_is_deleted_before_the_person_says_yes_and_undo_brings_it_back() {
    let mut desk = Desk::new("asking-delete");
    let mut client = desk.link();
    let fuse = about(ITEM);
    let first = desk.asks(&mut client, &fuse, None);
    assert_eq!(first, Reply::Waiting(1));
    desk.idle(3);
    assert!(desk.sees("The agent wants to delete:") && desk.sees(ITEM));
    desk.keeps_a_picture("4-asks-to-delete.png");
    desk.click(pos2(5.0, 400.0));
    desk.key(Key::Enter, Modifiers::NONE);
    assert_eq!(desk.asks(&mut client, &fuse, Some(1)), Reply::Waiting(1));
    assert_eq!(desk.steps(), []);

    desk.press("Keep");
    assert!(!desk.sees("The agent wants to delete:"));
    assert_eq!(desk.asks(&mut client, &fuse, Some(1)), Reply::No);
    desk.project().save().unwrap();
    assert!(desk.steps().is_empty() && desk.is_on_disk(ITEM));

    assert_eq!(desk.asks(&mut client, &fuse, None), Reply::Waiting(2));
    desk.idle(2);
    desk.key(Key::Escape, Modifiers::NONE);
    assert_eq!(desk.asks(&mut client, &fuse, Some(2)), Reply::No);

    desk.asks(&mut client, &fuse, None);
    desk.idle(3);
    desk.press("Delete");
    let name = format!("Delete {ITEM}");
    let yes = desk.asks(&mut client, &fuse, Some(3));
    assert_eq!(yes, Reply::Yes(name.clone()));
    assert_eq!(desk.steps(), [(Author::Agent, name)]);
    assert!(desk.is_on_disk(ITEM), "saving takes it away, not the yes");
    desk.key(Key::Z, Modifiers::COMMAND);
    assert!(desk.steps().is_empty());
    assert!(!desk.project().has_unsaved_changes());
    desk.project().redo().unwrap();
    desk.project().save().unwrap();
    assert!(!desk.is_on_disk(ITEM));
    desk.key(Key::Z, Modifiers::COMMAND);
    desk.project().save().unwrap();
    let back = std::fs::read_to_string(desk.folder.file(ITEM)).unwrap();
    assert_eq!(back, FUSE);
}

#[test]
fn a_yes_ends_when_the_person_takes_the_deletion_back() {
    let mut desk = Desk::new("asking-again");
    let mut client = desk.link();
    let new = "levels/new.level.json";
    let create = Command::new(
        &AssetPath::new(new).unwrap(),
        Edit::CreateFile(Level::new("New")),
    );
    desk.while_asked(|| client.run("New", &[create]).unwrap());
    let name = Edit::NameLevel("Mine".to_string());
    let work = vec![Command::new(&AssetPath::new(new).unwrap(), name)];
    desk.project().run(Author::Person, "Work", work).unwrap();
    desk.while_asked(|| client.save().unwrap());
    desk.asks(&mut client, &about(new), None);
    desk.idle(3);
    desk.press("Delete");
    desk.key(Key::Z, Modifiers::COMMAND);

    let Err(Failed::Refused(why)) = desk.while_asked(|| client.redo()) else {
        panic!("the agent did it again");
    };
    assert!(why.contains("tickora_delete_file"), "{why}");
    desk.project().undo().unwrap();
    desk.while_asked(|| client.undo().unwrap());
    let saved = desk.while_asked(|| client.save());
    assert!(matches!(saved, Err(Failed::Refused(_))), "{saved:?}");
    assert!(desk.is_on_disk(new));

    for _ in 0..3 {
        desk.project().redo().unwrap();
    }
    desk.project().save().unwrap();
    assert!(!desk.is_on_disk(new), "the person's own redo still counts");
}

#[test]
fn the_level_on_the_screen_can_be_deleted_and_the_last_one_is_not_even_asked_about() {
    let mut desk = Desk::new("asking-level");
    let mut client = desk.link();
    let shown = desk.project().file().clone();
    desk.asks(&mut client, &about(shown.as_str()), None);
    desk.idle(3);
    desk.press("Delete");
    let left = desk.project().file().clone();
    assert_ne!(left, shown);
    let refused = desk.while_asked(|| client.ask_the_person(&about(left.as_str()), None));
    let Err(Failed::Refused(why)) = refused else {
        panic!("{refused:?}");
    };
    assert!(why.contains("the only level"), "{why}");
    let refused = desk.while_asked(|| client.ask_the_person(&about("assets/a.glb"), None));
    assert!(matches!(refused, Err(Failed::Refused(_))));
}

#[test]
fn a_setting_waits_for_the_person_too() {
    let mut desk = Desk::new("asking-set");
    let mut client = desk.link();
    let before = std::fs::read(desk.folder.file("tickora.json")).unwrap();
    let set = |text: &str| Question::Settings(Json::parse(text).unwrap());
    let menu = set(r#"{"saving": "menu"}"#);
    for (number, button) in [(1, "Leave as It Is"), (2, "Change")] {
        let asked = desk.asks(&mut client, &menu, None);
        assert_eq!(asked, Reply::Waiting(number));
        desk.idle(3);
        assert!(desk.sees("saving: from the usual to \"menu\""));
        desk.keeps_a_picture("5-asks-to-set.png");
        let now = std::fs::read(desk.folder.file("tickora.json")).unwrap();
        assert_eq!(now, before);
        desk.press(button);
        let answer = desk.asks(&mut client, &menu, Some(number));
        assert_eq!(matches!(answer, Reply::Yes(_)), button == "Change");
    }
    let about_now = desk.project().folder().about().clone();
    assert_eq!(about_now.saving, Some(Saving::Menu));
    let now = std::fs::read_to_string(desk.folder.file("tickora.json")).unwrap();
    assert!(now.contains("\"saving\": \"menu\""));
    for bad in [
        r#"{"saving": "menu"}"#,
        r#"{"first_level": "levels/no.level.json"}"#,
        r#"{"colour": 1}"#,
    ] {
        let refused = desk.while_asked(|| client.ask_the_person(&set(bad), None));
        assert!(matches!(refused, Err(Failed::Refused(_))), "{bad}");
    }
}

#[test]
fn a_backup_comes_back_after_a_yes_and_what_was_not_saved_is_kept() {
    let mut desk = Desk::with_backups("asking-back");
    let mut client = desk.link();
    let id = desk.ids().remove(0);
    let first = desk.name_of(&id);
    let backup = desk.backups(Why::Opened).remove(0).name().to_string();
    let about = Question::BringBack(backup);
    let Err(Failed::Refused(why)) = desk.while_asked(|| client.ask_the_person(&about, None)) else {
        panic!("it asks about nothing");
    };
    assert!(why.contains("there already"), "{why}");
    desk.renames(cellar::LEVEL, &id, "Saved");
    desk.project().save().unwrap();
    desk.renames(cellar::LEVEL, &id, "Not saved");
    desk.renames(cellar::LEVEL, &id, "Taken back");
    desk.project().undo().unwrap();
    let before = desk.steps();

    assert_eq!(desk.asks(&mut client, &about, None), Reply::Waiting(1));
    desk.idle(3);
    assert!(desk.sees("The agent wants to bring back a backup:"));
    assert!(desk.sees(cellar::LEVEL) && desk.sees("objects then"));
    assert_eq!(desk.steps(), before);
    assert_eq!(desk.name_of(&id), "Not saved");
    desk.press("Not Now");
    assert_eq!(desk.asks(&mut client, &about, Some(1)), Reply::No);
    assert_eq!(desk.steps(), before);
    assert_eq!(desk.name_of(&id), "Not saved");

    assert_eq!(desk.asks(&mut client, &about, None), Reply::Waiting(2));
    desk.idle(6);
    desk.press("Bring Back");
    let step = "Bring back a backup".to_string();
    let yes = desk.asks(&mut client, &about, Some(2));
    assert_eq!(yes, Reply::Yes(step.clone()));
    assert_eq!(desk.name_of(&id), first);
    assert_eq!(desk.steps().pop(), Some((Author::Agent, step)));
    assert!(desk.has_a_backup_of("Not saved") && desk.has_a_backup_of("Taken back"));
    desk.while_asked(|| client.undo().unwrap());
    assert_eq!(desk.name_of(&id), "Not saved");
}

fn three_lamps() -> (Vec<ObjectId>, Vec<Edit>) {
    let ids = (0..3).map(|number| ObjectId::new(&format!("point_light-new{number}")).unwrap());
    let ids: Vec<ObjectId> = ids.collect();
    let new = |id: &ObjectId| Object::new(id.clone(), "point_light", [Hundredths::ZERO; 3]);
    let edits = ids.iter().map(|id| Edit::Create(new(id))).collect();
    (ids, edits)
}

impl Desk {
    fn first_backup(&self) -> (PathBuf, Question) {
        let backup = self.backups(Why::Opened).remove(0);
        let about = Question::BringBack(backup.name().to_string());
        (backup.folder().to_path_buf(), about)
    }

    fn is_refused(&mut self, client: &mut Client, about: &Question, again: Option<u64>) -> String {
        match self.while_asked(|| client.ask_the_person(about, again)) {
            Err(Failed::Refused(why)) => why,
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_backup_is_no_way_round_a_no_to_deleting_objects() {
    let mut desk = Desk::with_backups("asking-back-no");
    let rests = Duration::from_secs(60);
    desk.editor.app_mut().let_agents_ask_again_after(rests);
    let mut client = desk.link();
    let (_, back) = desk.first_backup();
    let (ids, lamps) = three_lamps();
    desk.person(cellar::LEVEL, lamps);
    desk.asks(&mut client, &many(cellar::LEVEL, &ids), None);
    let why = desk.is_refused(&mut client, &back, None);
    assert!(why.contains("being asked about deleting"), "{why}");
    desk.idle(3);
    desk.press("Keep");
    let why = desk.is_refused(&mut client, &back, None);
    assert!(why.contains("said no to deleting"), "{why}");
    desk.idle(40);
    assert!(!desk.sees("The agent wants"));
    assert_eq!(desk.steps().len(), 1);
}

#[test]
fn deny_holds_for_the_objects_a_backup_takes_away() {
    for (above, is_asked) in [(2, false), (3, true)] {
        let name = format!("asking-back-deny-{above}");
        let mut desk = Desk::with_many(&name, Rule::Deny, above).keeping_backups();
        let mut client = desk.link();
        let (_, back) = desk.first_backup();
        desk.person(cellar::LEVEL, three_lamps().1);
        if is_asked {
            assert_eq!(desk.asks(&mut client, &back, None), Reply::Waiting(1));
        } else {
            let why = desk.is_refused(&mut client, &back, None);
            assert!(why.contains("delete 3 objects"), "{why}");
            assert!(why.contains("does not let an agent"), "{why}");
        }
    }
}

#[test]
fn what_a_backup_takes_away_is_told_first_and_the_rest_is_counted() {
    let Desk { editor, folder } = Desk::new("asking-back-long");
    drop(editor);
    let items: Vec<String> = (0..9).map(|at| format!("items/a{at}.item.json")).collect();
    for item in &items {
        std::fs::write(folder.file(item), FUSE).unwrap();
    }
    let mut desk = Desk::open(folder).keeping_backups();
    let mut client = desk.link();
    let (_, back) = desk.first_backup();
    for item in &items {
        let text = FUSE.replace("\"fuse\"", "\"wire\"");
        desk.person(item, vec![Edit::Text(Some(text))]);
    }
    desk.person(cellar::LEVEL, three_lamps().1);
    desk.asks(&mut client, &back, None);
    desk.idle(3);
    assert!(desk.sees("It takes away 3 objects."));
    assert!(desk.sees("and loses 3 objects"));
    assert!(desk.sees("and 2 more files"));
    let texts = desk.editor.texts();
    let mut lists = texts.iter().map(|text| text.text.as_str());
    let list = lists.find(|text| text.contains("more files")).unwrap();
    assert!(list.starts_with(cellar::LEVEL), "{list}");
}

#[test]
fn a_backup_with_a_first_level_that_is_gone_is_not_asked_about() {
    let mut desk = Desk::with_backups("asking-back-start");
    let mut client = desk.link();
    let (folder, back) = desk.first_backup();
    let about = folder.join("tickora.json");
    let text = std::fs::read_to_string(&about).unwrap();
    std::fs::write(&about, text.replace(cellar::LEVEL, ATTIC)).unwrap();
    std::fs::remove_file(folder.join(ATTIC)).unwrap();
    desk.asks(&mut client, &back, None);
    desk.idle(3);
    assert!(desk.sees("tickora.json, first_level: from"));
    desk.press("Not Now");
    desk.person(ATTIC, vec![Edit::DeleteFile]);
    let why = desk.is_refused(&mut client, &back, None);
    assert!(why.contains("there is no level levels/attic"), "{why}");
}

#[test]
fn a_backup_that_comes_back_in_part_says_what_was_done() {
    let mut desk = Desk::with_backups("asking-back-half");
    let mut client = desk.link();
    let (folder, back) = desk.first_backup();
    let about = folder.join("tickora.json");
    let text = std::fs::read_to_string(&about).unwrap();
    std::fs::write(&about, text.replace("\"Cellar\"", "\"Old\"")).unwrap();
    std::fs::create_dir_all(desk.folder.file("tickora.json.saving")).unwrap();
    let id = desk.ids().remove(0);
    let first = desk.name_of(&id);
    desk.renames(cellar::LEVEL, &id, "Mine");
    desk.asks(&mut client, &back, None);
    desk.idle(3);
    desk.press("Bring Back");
    let why = desk.is_refused(&mut client, &back, Some(1));
    assert!(why.contains("tickora.json cannot be written"), "{why}");
    let done = "already done: the step \"Bring back a backup\", which Undo takes back";
    assert!(why.contains(done), "{why}");
    assert!(!why.contains("could not be done"), "{why}");
    assert_eq!(desk.name_of(&id), first);
    desk.project().undo().unwrap();
    assert_eq!(desk.name_of(&id), "Mine");
}

#[test]
fn a_question_reads_its_backup_once_and_again_on_the_yes() {
    let mut desk = Desk::with_backups("asking-back-once");
    let mut client = desk.link();
    let (folder, back) = desk.first_backup();
    desk.person(cellar::LEVEL, three_lamps().1);
    desk.asks(&mut client, &back, None);
    desk.idle(3);
    assert!(desk.sees("It takes away 3 objects."));
    std::fs::remove_dir_all(&folder).unwrap();
    desk.idle(3);
    assert!(desk.sees("It takes away 3 objects."));
    desk.press("Bring Back");
    let why = desk.is_refused(&mut client, &back, Some(1));
    assert!(why.contains("there is no backup"), "{why}");
    assert_eq!(desk.steps().len(), 1);
}

#[test]
fn a_backup_that_is_not_there_is_not_asked_about() {
    let mut desk = Desk::with_backups("asking-back-none");
    let mut client = desk.link();
    for name in ["", "..", "2020-01-01_00-00-00_opened"] {
        let about = Question::BringBack(name.to_string());
        let refused = desk.while_asked(|| client.ask_the_person(&about, None));
        assert!(matches!(refused, Err(Failed::Refused(_))), "{refused:?}");
    }
    assert!(desk.steps().is_empty());
}

#[test]
fn the_agent_renames_an_item_and_loses_no_work_of_the_person() {
    let mut desk = Desk::with_backups("asking-rename");
    let mut client = desk.link();
    let new = "items/old_fuse.item.json";
    let text = |label: &str| Edit::Text(Some(FUSE.replace("\"fuse\"", label)));
    desk.person(ITEM, vec![text("\"mine\"")]);
    desk.person(ITEM, vec![text("\"taken back\"")]);
    desk.project().undo().unwrap();
    let rename = |client: &mut Client, to: &str| client.rename(Named::Item, "fuse", to);
    let refused = desk.while_asked(|| rename(&mut client, "fuse"));
    assert!(matches!(refused, Err(Failed::Refused(_))), "{refused:?}");
    let (taken, by_hand) = desk.while_asked(|| rename(&mut client, "old_fuse").unwrap());
    assert_eq!(taken.step, "Rename fuse to old_fuse");
    assert!(by_hand.is_empty());
    let held = |desk: &mut Desk, file: &str| {
        let file = AssetPath::new(file).unwrap();
        desk.project().project().text(&file).map(str::to_string)
    };
    assert_eq!(held(&mut desk, ITEM), None);
    assert!(held(&mut desk, new).unwrap().contains("mine"));
    assert!(desk.has_a_backup_of("mine") && desk.has_a_backup_of("taken back"));
    desk.while_asked(|| client.save().unwrap());
    assert!(desk.is_on_disk(new) && !desk.is_on_disk(ITEM));
    desk.while_asked(|| client.undo().unwrap());
    assert!(held(&mut desk, ITEM).unwrap().contains("mine"));
    desk.while_asked(|| client.save().unwrap());
    assert!(desk.is_on_disk(ITEM) && !desk.is_on_disk(new));
}

#[test]
fn a_no_to_deleting_an_item_is_not_passed_by_with_a_new_name() {
    let mut desk = Desk::new("asking-rename-no");
    let rests = Duration::from_secs(60);
    desk.editor.app_mut().let_agents_ask_again_after(rests);
    let mut client = desk.link();
    desk.asks(&mut client, &about(ITEM), None);
    desk.idle(3);
    for is_asking in [true, false] {
        let renamed = desk.while_asked(|| client.rename(Named::Item, "fuse", "old_fuse"));
        let Err(Failed::Refused(why)) = renamed else {
            panic!("{renamed:?}");
        };
        let wanted = if is_asking { "wait for" } else { "said no" };
        assert!(why.contains(wanted), "{why}");
        if is_asking {
            desk.press("Keep");
        }
    }
    assert!(desk.steps().is_empty());
}

#[test]
fn the_agent_presses_play_and_stop() {
    let mut desk = Desk::new("asking-play");
    let mut client = desk.link();
    let refused = desk.while_asked(|| client.play(PlayOrder::Stop));
    assert!(matches!(refused, Err(Failed::Refused(_))));
    let asked = desk.while_asked(|| client.play(PlayOrder::Start).unwrap());
    assert!(asked.is_starting && !asked.is_playing);
    desk.idle(1);
    let began = desk.while_asked(|| client.play(PlayOrder::Look).unwrap());
    assert!(began.is_playing && desk.editor.app().play().is_some());
    assert_eq!(began.level.as_deref(), Some(cellar::LEVEL));
    let twice = desk.while_asked(|| client.play(PlayOrder::Start));
    assert!(matches!(twice, Err(Failed::Refused(_))));
    desk.idle(30);
    let looked = desk.while_asked(|| client.play(PlayOrder::Look).unwrap());
    assert!(looked.is_playing && looked.ticks > began.ticks);
    let ended = desk.while_asked(|| client.play(PlayOrder::Stop).unwrap());
    assert!(!ended.is_playing && ended.broke.is_none());
    assert!(desk.editor.app().play().is_none());
    let kept = desk.folder.file(&ended.kept.unwrap());
    assert!(kept.join(SESSION).is_file());
}

#[test]
fn an_agreed_deletion_that_leaves_the_disk_is_no_news_and_is_not_offered_back() {
    let mut desk = Desk::with_backups("asking-backup");
    let mut client = desk.link();
    let fuse = about(ITEM);
    desk.asks(&mut client, &fuse, None);
    desk.idle(3);
    desk.press("Delete");
    let name = format!("Delete {ITEM}");
    let yes = desk.asks(&mut client, &fuse, Some(1));
    assert_eq!(yes, Reply::Yes(name.clone()));
    desk.idle(UNTIL_WORK_IS_KEPT);
    desk.key(Key::S, Modifiers::COMMAND);
    assert!(!desk.is_on_disk(ITEM));
    desk.idle(THREE_LOOKS_AT_THE_DISK);
    assert!(!desk.sees(FILES));
    assert_eq!(desk.steps(), [(Author::Agent, name)]);
    assert!(!desk.project().has_unsaved_changes());
    let first = desk.backups(Why::Opened)[0].read_files().unwrap();
    let copy = (AssetPath::new(ITEM).unwrap(), FUSE.as_bytes().to_vec());
    assert!(first.contains(&copy), "a copy of what is gone is kept");

    let mut desk = desk.killed_and_opened_again();
    desk.idle(THREE_LOOKS_AT_THE_DISK);
    assert!(!desk.sees(OFFER) && !desk.sees(FILES));
    assert!(desk.steps().is_empty() && !desk.is_on_disk(ITEM));
}

#[test]
fn an_agreed_setting_is_not_read_again_as_a_change_from_outside() {
    let mut desk = Desk::with_backups("asking-set-backup");
    let mut client = desk.link();
    let menu = Question::Settings(Json::parse(r#"{"saving": "menu"}"#).unwrap());
    desk.asks(&mut client, &menu, None);
    desk.idle(12);
    desk.press("Change");
    desk.idle(THREE_LOOKS_AT_THE_DISK);
    assert!(!desk.sees(FILES) && !desk.sees("Read tickora.json again"));
    assert!(desk.backups(Why::Outside).is_empty());
}

#[test]
fn each_setting_that_an_agent_changes_has_a_copy_of_the_one_before() {
    let mut desk = Desk::with_backups("asking-set-twice");
    let mut client = desk.link();
    let mut before = Vec::new();
    for (number, saving) in [(1, "menu"), (2, "automatic")] {
        before.push(std::fs::read(desk.folder.file("tickora.json")).unwrap());
        let set = Json::parse(&format!(r#"{{"saving": "{saving}"}}"#)).unwrap();
        desk.asks(&mut client, &Question::Settings(set.clone()), None);
        desk.idle(3);
        desk.press("Change");
        let yes = desk.asks(&mut client, &Question::Settings(set), Some(number));
        assert!(matches!(yes, Reply::Yes(_)), "{yes:?}");
    }
    let settings = AssetPath::new("tickora.json").unwrap();
    let kept = [Why::Opened, Why::Save].map(|why| {
        let files = desk.backups(why)[0].read_files().unwrap();
        files.into_iter().find(|(file, _)| *file == settings)
    });
    let kept: Vec<Vec<u8>> = kept.into_iter().flatten().map(|(_, bytes)| bytes).collect();
    assert_eq!(kept, before);
}

#[test]
fn the_question_of_the_agent_waits_behind_the_one_about_files() {
    let mut desk = Desk::with_backups("asking-both");
    let mut client = desk.link();
    let level = desk.project().file().clone();
    let on_disk = desk.folder.file(level.as_str());
    let before = std::fs::read_to_string(&on_disk).unwrap();
    let first = desk.project().level().unwrap().objects().next().unwrap();
    let (id, old) = (first.id().clone(), first.name.clone());
    let rename = Edit::Change(id, Field::Name("Mine".to_string()));
    let commands = vec![Command::new(&level, rename)];
    desk.project()
        .run(Author::Person, "Rename", commands)
        .unwrap();
    let theirs = before.replacen(&format!("\"{old}\""), "\"Theirs\"", 1);
    assert_ne!(theirs, before);
    std::fs::write(&on_disk, theirs).unwrap();
    desk.idle(THREE_LOOKS_AT_THE_DISK);
    assert!(desk.sees(FILES));

    let asked = desk.asks(&mut client, &about(ITEM), None);
    assert_eq!(asked, Reply::Waiting(1));
    desk.idle(3);
    assert!(desk.sees(FILES) && !desk.sees(DELETES));
    let played = desk.while_asked(|| client.play(PlayOrder::Start));
    assert!(matches!(played, Err(Failed::Refused(_))));
    desk.press("Decide Later");
    assert!(!desk.sees(DELETES), "a second click must not answer it");
    desk.idle(12);
    assert!(desk.sees(DELETES) && !desk.sees(FILES));
    desk.press("Keep");
    assert_eq!(desk.asks(&mut client, &about(ITEM), Some(1)), Reply::No);
}

#[test]
fn play_by_the_agent_makes_the_same_backup_as_the_button() {
    let mut kept = Vec::new();
    for by_the_agent in [true, false] {
        let mut desk = Desk::with_backups("asking-play-backup");
        let level = desk.project().file().clone();
        let first = desk.project().level().unwrap().objects().next().unwrap();
        let rename = Edit::Change(first.id().clone(), Field::Name("Mine".to_string()));
        let commands = vec![Command::new(&level, rename)];
        desk.project()
            .run(Author::Person, "Rename", commands)
            .unwrap();
        if by_the_agent {
            let mut client = desk.link();
            desk.while_asked(|| client.play(PlayOrder::Start).unwrap());
        } else {
            desk.key(Key::P, Modifiers::ALT);
        }
        desk.idle(2);
        assert!(desk.editor.app().play().is_some());
        let backups = desk.backups(Why::Play);
        assert_eq!(backups.len(), 1);
        kept.push(backups[0].read_files().unwrap());
    }
    assert_eq!(kept[0], kept[1]);
    assert_eq!(kept[0][0].0.as_str(), cellar::LEVEL);
}

#[test]
fn a_double_click_on_one_question_does_not_answer_the_next() {
    const MANY: &str = "The agent wants to delete many objects:";
    const SET: &str = "The agent wants to change";
    let mut desk = Desk::with_many("asking-double", Rule::Ask, 2);
    let mut client = desk.link();
    let ids = desk.ids();
    let menu = Question::Settings(Json::parse(r#"{"saving": "menu"}"#).unwrap());
    let here = many(cellar::LEVEL, &ids);
    let there = many(ATTIC, &ids);
    let mut number = 0;
    for (first, next, title) in [
        (about(ITEM), menu, SET),
        (here.clone(), there.clone(), MANY),
        (there, about(ATTIC), DELETES),
        (about(ATTIC), here, MANY),
    ] {
        let before = desk.steps().len();
        desk.asks(&mut client, &first, None);
        desk.asks(&mut client, &next, None);
        number += 2;
        desk.idle(12);
        desk.press_twice("Delete");
        assert!(!desk.sees(title), "{next:?}");
        desk.idle(12);
        assert!(desk.sees(title), "{next:?}");
        let answer = desk.asks(&mut client, &next, Some(number));
        assert_eq!(answer, Reply::Waiting(number));
        assert_eq!(desk.steps().len(), before + 1);
        assert_eq!(desk.project().folder().about().saving, None);
        desk.key(Key::Escape, Modifiers::NONE);
        desk.project().undo().unwrap();
    }
}

#[test]
fn the_question_says_that_the_game_starts_in_the_level() {
    const STARTS: &str = "The game starts in this level";
    let mut desk = Desk::new("asking-start");
    let mut client = desk.link();
    desk.asks(&mut client, &about(ATTIC), None);
    desk.idle(3);
    assert!(desk.sees(ATTIC) && !desk.sees(STARTS));
    desk.press("Keep");
    desk.asks(&mut client, &about(cellar::LEVEL), None);
    desk.idle(12);
    assert!(desk.sees(STARTS));
    assert!(desk.sees("until first_level in tickora.json names another one"));
    desk.keeps_a_picture("7-asks-to-delete-the-first-level.png");
}

#[test]
fn an_agreed_deletion_can_be_undone_and_done_again_with_a_save_after_each() {
    let mut desk = Desk::with_backups("asking-back-and-forth");
    let mut client = desk.link();
    let before = std::fs::read(desk.folder.file(ATTIC)).unwrap();
    desk.asks(&mut client, &about(ATTIC), None);
    desk.idle(3);
    desk.press("Delete");
    let kept = desk.backups(Why::Taken)[0].read_files().unwrap();
    let copy = (AssetPath::new(ATTIC).unwrap(), before.clone());
    assert!(kept.contains(&copy), "a copy is made before it goes");
    desk.key(Key::S, Modifiers::COMMAND);
    assert!(!desk.is_on_disk(ATTIC));
    for _ in 0..2 {
        desk.key(Key::Z, Modifiers::COMMAND);
        desk.key(Key::S, Modifiers::COMMAND);
        assert_eq!(std::fs::read(desk.folder.file(ATTIC)).unwrap(), before);
        desk.project().redo().unwrap();
        desk.project().save().unwrap();
        assert!(!desk.is_on_disk(ATTIC));
    }
}

#[test]
fn after_a_no_the_same_is_not_asked_again_for_a_while() {
    let mut desk = Desk::new("asking-rest");
    let app = desk.editor.app_mut();
    app.let_agents_ask_again_after(Duration::from_secs(60));
    let mut client = desk.link();
    desk.asks(&mut client, &about(ITEM), None);
    desk.idle(3);
    desk.press("Keep");
    let again = desk.while_asked(|| client.ask_the_person(&about(ITEM), None));
    let Err(Failed::Refused(why)) = again else {
        panic!("{again:?}");
    };
    assert!(why.contains("said no"), "{why}");
    assert!(!desk.sees(DELETES));
}

#[test]
fn a_level_that_went_away_while_the_question_waits_cannot_be_played() {
    let mut desk = Desk::new("asking-gone");
    let mut client = desk.link();
    let zone = AssetPath::new("levels/zone.level.json").unwrap();
    let new = Command::new(&zone, Edit::CreateFile(Level::new("Zone")));
    desk.while_asked(|| client.run("New", &[new]).unwrap());
    let play = Question::PlayInWindow(Some(zone));
    desk.asks(&mut client, &play, None);
    desk.while_asked(|| client.undo().unwrap());
    desk.idle(3);
    assert!(desk.sees("This can no longer be done"));
    desk.press("Play");
    assert_eq!(desk.asks(&mut client, &play, Some(1)), Reply::Waiting(1));
    assert!(desk.editor.app().apart().is_none());
    desk.press("Not Now");
    assert_eq!(desk.asks(&mut client, &play, Some(1)), Reply::No);
}

fn delete(level: &str, ids: &[ObjectId]) -> Vec<Command> {
    let level = AssetPath::new(level).unwrap();
    let ids = ids.iter().cloned();
    ids.map(|id| Command::new(&level, Edit::Delete(id)))
        .collect()
}

fn many(level: &str, ids: &[ObjectId]) -> Question {
    Question::DeleteObjects {
        level: AssetPath::new(level).unwrap(),
        ids: ids.to_vec(),
    }
}

#[test]
fn the_question_about_many_objects_names_the_level_the_number_and_what_is_left() {
    let mut desk = Desk::with_many("asking-many", Rule::Ask, 2);
    let mut client = desk.link();
    let all = desk.ids();
    let ran = desk.while_asked(|| client.run("Delete", &delete(ATTIC, &all)));
    assert!(matches!(ran, Err(Failed::MustAsk(_))), "{ran:?}");
    assert_eq!(desk.steps(), []);

    let about = many(ATTIC, &all);
    desk.asks(&mut client, &about, None);
    desk.idle(3);
    let (count, name_of_it) = (all.len(), "Corner of a cellar");
    assert!(desk.sees(&format!(
        "Delete {count} of {count} objects in {name_of_it}?"
    )));
    assert!(desk.sees("0 objects are left in it."));
    desk.keeps_a_picture("5-asks-to-delete-many.png");
    desk.press("Keep");
    assert_eq!(desk.asks(&mut client, &about, Some(1)), Reply::No);
    assert_eq!(desk.steps(), []);

    desk.asks(&mut client, &about, None);
    desk.idle(3);
    desk.press("Delete");
    let name = format!("Delete {count} objects in {name_of_it}");
    assert_eq!(
        desk.asks(&mut client, &about, Some(2)),
        Reply::Yes(name.clone())
    );
    assert_eq!(desk.steps(), [(Author::Agent, name.clone())]);
    assert!(desk.sees(&format!("Agent: {name}")));
    desk.press("Show");
    desk.idle(4);
    assert_eq!(desk.project().file().as_str(), ATTIC);
    let texts = desk.editor.texts();
    let has_show = texts.iter().any(|text| text.text == "Show");
    assert!(!has_show, "nothing is left to go to");
    desk.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(desk.steps(), []);
}

#[test]
fn small_deletes_count_together_and_a_step_done_again_counts_too() {
    let mut desk = Desk::with_many("asking-parts", Rule::Ask, 2);
    let mut client = desk.link();
    let ids = desk.ids();
    assert!(ids.len() > 3);
    let mut run = |desk: &mut Desk, ids: &[ObjectId]| {
        let commands = delete(cellar::LEVEL, ids);
        desk.while_asked(|| client.run("Delete", &commands).map(|(made, _)| made))
    };
    assert_eq!(run(&mut desk, &ids[..2]), Ok(true));
    let stopped = run(&mut desk, &ids[2..3]);
    let Err(Failed::MustAsk(why)) = stopped else {
        panic!("{stopped:?}");
    };
    assert!(why.contains("after 2 objects"), "{why}");
    desk.while_asked(|| client.undo().unwrap());
    let again = desk.while_asked(|| client.redo());
    assert!(matches!(again, Err(Failed::MustAsk(_))), "{again:?}");
    assert_eq!(desk.ids(), ids);

    let one = many(cellar::LEVEL, &ids[2..3]);
    desk.asks(&mut client, &one, None);
    desk.idle(3);
    assert!(desk.sees("It deleted 2 more in the last 5 minutes."));
}

#[test]
fn a_person_can_allow_many_deletes_or_deny_them() {
    let mut desk = Desk::with_many("asking-allow", Rule::Allow, 0);
    let mut client = desk.link();
    let all = desk.ids();
    let ran = desk.while_asked(|| client.run("Delete", &delete(cellar::LEVEL, &all)));
    assert!(ran.unwrap().0);

    let mut desk = Desk::with_many("asking-deny", Rule::Deny, 2);
    let mut client = desk.link();
    let ran = desk.while_asked(|| client.run("Delete", &delete(cellar::LEVEL, &all)));
    assert!(matches!(ran, Err(Failed::Refused(_))), "{ran:?}");
    let asked = desk.while_asked(|| client.ask_the_person(&many(cellar::LEVEL, &all), None));
    assert!(matches!(asked, Err(Failed::Refused(_))), "{asked:?}");
    let state = desk.while_asked(|| client.state(None).unwrap());
    let told = state.many_deletes.unwrap();
    assert_eq!((told.rule, told.above), (Rule::Deny, 2));
    assert_eq!(desk.ids(), all);
}

const WORK: &str = "Hours of work";

#[test]
fn unsaved_work_that_an_agent_deletes_and_saves_is_in_a_backup() {
    for asks in [false, true] {
        let above = if asks { 0 } else { 50 };
        let name = format!("asking-loss-{asks}");
        let mut desk = Desk::with_many(&name, Rule::Ask, above).keeping_backups();
        let mut client = desk.link();
        let ids = desk.ids();
        desk.renames(cellar::LEVEL, &ids[0], WORK);
        desk.idle(UNTIL_WORK_IS_KEPT);
        if asks {
            let question = many(cellar::LEVEL, &ids[..2]);
            desk.asks(&mut client, &question, None);
            desk.idle(3);
            assert!(desk.sees("is kept as a backup first"));
            desk.press("Delete");
            let answer = desk.asks(&mut client, &question, Some(1));
            assert!(matches!(answer, Reply::Yes(_)), "{answer:?}");
        } else {
            let commands = delete(cellar::LEVEL, &ids[..2]);
            desk.while_asked(|| client.run("Delete", &commands).unwrap());
        }
        desk.while_asked(|| client.save().unwrap());
        assert!(!desk.project().has_unsaved_changes());
        assert!(desk.closes_and_has(WORK), "asked: {asks}");
    }
}

#[test]
fn a_level_with_unsaved_work_that_an_agent_deletes_is_in_a_backup() {
    let mut desk = Desk::with_backups("asking-loss-level");
    let mut client = desk.link();
    let id = desk.ids()[0].clone();
    desk.renames(ATTIC, &id, WORK);
    desk.asks(&mut client, &about(ATTIC), None);
    desk.idle(3);
    assert!(desk.sees("is kept as a backup first"));
    desk.press("Delete");
    desk.while_asked(|| client.save().unwrap());
    assert!(!desk.is_on_disk(ATTIC));
    assert!(desk.closes_and_has(WORK));
}

#[test]
fn unsaved_work_that_an_agent_writes_over_is_in_a_backup() {
    let text = |words: &str| FUSE.replace("\"fuse\"", &format!("{words:?}"));
    let whole = |words: &str| Edit::Text(Some(text(words)));
    let named = |id: &ObjectId, name: &str| Edit::Change(id.clone(), Field::Name(name.to_string()));
    let script = "levels/main.rhai";
    let says = |words: &str| Edit::Script(Some(format!("fn {words}(me, who) {{}}")));
    let id = Desk::new("asking-loss-id").ids()[0].clone();
    for (file, mine, theirs, words) in [
        (ITEM, whole(WORK), whole("other"), WORK),
        (cellar::LEVEL, named(&id, WORK), named(&id, "Other"), WORK),
        (script, says("my_work"), says("other"), "my_work"),
    ] {
        let mut desk = Desk::with_backups("asking-loss-over");
        let mut client = desk.link();
        desk.person(file, vec![mine]);
        let commands = vec![Command::new(&AssetPath::new(file).unwrap(), theirs)];
        desk.while_asked(|| client.run("Write", &commands).unwrap());
        desk.while_asked(|| client.save().unwrap());
        assert!(desk.closes_and_has(words), "{file}");
    }
}

#[test]
fn work_the_person_took_back_is_in_a_backup_when_an_agent_ends_the_redo() {
    let mut desk = Desk::with_backups("asking-loss-redo");
    let mut client = desk.link();
    let ids = desk.ids();
    desk.renames(cellar::LEVEL, &ids[0], WORK);
    desk.key(Key::Z, Modifiers::COMMAND);
    let commands = delete(cellar::LEVEL, &ids[1..2]);
    desk.while_asked(|| client.run("Delete", &commands).unwrap());
    assert!(desk.project().redo().is_none());
    desk.while_asked(|| client.save().unwrap());
    assert!(desk.closes_and_has(WORK));
}

#[test]
fn what_is_being_typed_into_an_object_is_kept_when_an_agent_deletes_it() {
    let mut desk = Desk::with_backups("asking-loss-typed");
    let mut client = desk.link();
    let level = desk.project().level().unwrap();
    let bulb = level.objects().find(|object| object.name == "Bulb");
    let id = bulb.unwrap().id().clone();
    desk.press("Bulb");
    desk.key(Key::F2, Modifiers::NONE);
    desk.key(Key::A, Modifiers::COMMAND);
    desk.editor.frame(vec![Event::Text(WORK.to_string())]);
    desk.idle(2);
    assert_eq!(desk.steps(), [], "it is typed and not yet entered");
    let commands = delete(cellar::LEVEL, &[id]);
    desk.while_asked(|| client.run("Delete", &commands).unwrap());
    desk.while_asked(|| client.save().unwrap());
    assert!(desk.closes_and_has(WORK));
}

#[test]
fn an_agent_takes_nothing_unsaved_when_no_backup_can_be_made() {
    let mut desk = Desk::with_many("asking-no-backup", Rule::Ask, 1).keeping_backups();
    let mut client = desk.link();
    let ids = desk.ids();
    desk.renames(cellar::LEVEL, &ids[0], WORK);
    let desk_folder = desk.folder.path().to_path_buf();
    let place = desk.folder.file("work/editor/backups");
    std::fs::remove_dir_all(&place).unwrap();
    std::fs::write(&place, "in the way").unwrap();
    let commands = delete(cellar::LEVEL, &ids[..1]);
    let ran = desk.while_asked(|| client.run("Delete", &commands));
    let Err(Failed::Refused(why)) = ran else {
        panic!("{ran:?}");
    };
    assert!(why.contains("cannot be kept as a backup"), "{why}");
    let question = many(cellar::LEVEL, &ids);
    desk.asks(&mut client, &question, None);
    desk.idle(12);
    assert!(!desk.sees("is kept as a backup first"));
    desk.press("Delete");
    let answer = desk.while_asked(|| client.ask_the_person(&question, Some(1)));
    assert!(matches!(answer, Err(Failed::Refused(_))), "{answer:?}");
    assert_eq!(desk.ids(), ids);

    let settings = || std::fs::read(desk_folder.join("tickora.json")).unwrap();
    let before = settings();
    let menu = Question::Settings(Json::parse(r#"{"saving": "menu"}"#).unwrap());
    desk.asks(&mut client, &menu, None);
    desk.idle(12);
    desk.press("Change");
    let answer = desk.while_asked(|| client.ask_the_person(&menu, Some(2)));
    assert!(matches!(answer, Err(Failed::Refused(_))), "{answer:?}");
    assert_eq!(settings(), before);

    let level = || std::fs::read_to_string(desk_folder.join(cellar::LEVEL)).unwrap();
    let saved = desk.while_asked(|| client.save());
    assert!(matches!(saved, Err(Failed::Refused(_))), "{saved:?}");
    assert!(!level().contains(WORK));
    desk.project().save().unwrap();
    assert!(level().contains(WORK), "the person can still save");
    assert!(desk.project().backup_problem().is_some());
}

#[test]
fn many_saves_of_an_agent_leave_the_last_version_of_the_person_among_the_backups() {
    let mut desk = Desk::with_backups("asking-night");
    let mut client = desk.link();
    let ids = desk.ids();
    desk.renames(cellar::LEVEL, &ids[0], WORK);
    desk.key(Key::S, Modifiers::COMMAND);
    desk.agent_works_for_a_night(&mut client, &ids[0]);
    assert!(desk.closes_and_has(WORK));
}

#[test]
fn a_no_holds_for_a_part_of_the_same_objects_and_so_does_a_question_that_waits() {
    let mut desk = Desk::with_many("asking-parts-of-a-no", Rule::Ask, 11);
    let app = desk.editor.app_mut();
    app.let_agents_ask_again_after(Duration::from_secs(60));
    let mut client = desk.link();
    let ids = desk.ids();
    let (asked, others) = ids.split_at(12);
    let question = many(cellar::LEVEL, asked);
    let mut stops = |desk: &mut Desk, words: &str| {
        let commands = delete(cellar::LEVEL, &asked[..1]);
        let ran = desk.while_asked(|| client.run("Delete", &commands));
        let Err(Failed::Refused(why)) = ran else {
            panic!("{ran:?}");
        };
        assert!(why.contains(words), "{why}");
    };
    let mut asker = desk.link();
    desk.asks(&mut asker, &question, None);
    stops(&mut desk, "is being asked");
    desk.idle(3);
    desk.press("Keep");
    stops(&mut desk, "said no");
    assert_eq!(desk.ids(), ids);
    let commands = delete(cellar::LEVEL, &others[..1]);
    desk.while_asked(|| asker.run("Delete", &commands).unwrap());

    desk.asks(&mut asker, &about(ATTIC), None);
    desk.idle(12);
    desk.press("Keep");
    let commands = delete(ATTIC, &ids[..1]);
    let ran = desk.while_asked(|| asker.run("Delete", &commands));
    assert!(matches!(ran, Err(Failed::Refused(_))), "{ran:?}");
}

#[test]
fn work_that_an_agent_deleted_stays_after_many_rounds_of_work_by_both() {
    let mut desk = Desk::with_backups("asking-rounds");
    let mut client = desk.link();
    let ids = desk.ids();
    desk.renames(cellar::LEVEL, &ids[0], WORK);
    let commands = delete(cellar::LEVEL, &ids[..1]);
    desk.while_asked(|| client.run("Delete", &commands).unwrap());
    for round in 0..25 {
        desk.renames(cellar::LEVEL, &ids[1], &format!("Mine {round}"));
        desk.agent_renames(&mut client, &ids[1], &format!("Theirs {round}"));
    }
    desk.while_asked(|| client.save().unwrap());
    assert!(desk.closes_and_has(WORK));
}

#[test]
fn work_of_the_person_that_the_agent_saved_outlives_its_night() {
    for was_played in [false, true] {
        let mut desk = Desk::with_backups(&format!("asking-saved-by-agent-{was_played}"));
        let mut client = desk.link();
        let id = desk.ids()[0].clone();
        desk.renames(cellar::LEVEL, &id, WORK);
        if was_played {
            desk.project().back_up_before_play();
        }
        desk.while_asked(|| client.save().unwrap());
        desk.agent_works_for_a_night(&mut client, &id);
        assert!(desk.closes_and_has(WORK), "played: {was_played}");
    }
}

#[test]
fn what_undo_and_redo_of_the_person_bring_back_is_his_unsaved_work() {
    for goes_back in [1, 2] {
        let mut desk = Desk::with_backups(&format!("asking-history-{goes_back}"));
        let mut client = desk.link();
        let id = desk.ids()[0].clone();
        for name in ["First", WORK, "Later"] {
            desk.renames(cellar::LEVEL, &id, name);
        }
        desk.key(Key::S, Modifiers::COMMAND);
        for _ in 0..goes_back {
            desk.key(Key::Z, Modifiers::COMMAND);
        }
        if goes_back == 2 {
            desk.key(Key::S, Modifiers::COMMAND);
            desk.project().redo().unwrap();
        }
        desk.agent_renames(&mut client, &id, "Theirs");
        desk.while_asked(|| client.save().unwrap());
        assert!(desk.closes_and_has(WORK), "steps back: {goes_back}");
    }
}

#[test]
fn many_changes_by_another_program_leave_the_version_of_the_person() {
    let mut desk = Desk::with_backups("asking-another");
    let id = desk.ids()[0].clone();
    desk.renames(cellar::LEVEL, &id, WORK);
    desk.key(Key::S, Modifiers::COMMAND);
    let file = desk.folder.file(cellar::LEVEL);
    let mine = std::fs::read_to_string(&file).unwrap();
    for turn in 1..=30 {
        let theirs = mine.replace(WORK, &"x".repeat(turn));
        std::fs::write(&file, theirs).unwrap();
        assert!(desk.project().read_again().unwrap().is_some(), "{turn}");
    }
    assert!(desk.closes_and_has(WORK));
}

#[test]
fn what_is_typed_when_the_question_comes_is_in_the_backup_of_an_agreed_deletion() {
    let mut desk = Desk::with_backups("asking-typed-agreed");
    let mut client = desk.link();
    let level = desk.project().level().unwrap();
    let bulb = level.objects().find(|object| object.name == "Bulb");
    let id = bulb.unwrap().id().clone();
    desk.press("Bulb");
    desk.key(Key::F2, Modifiers::NONE);
    desk.key(Key::A, Modifiers::COMMAND);
    desk.editor.frame(vec![Event::Text(WORK.to_string())]);
    desk.idle(2);
    assert_eq!(desk.steps(), [], "it is typed and not yet entered");
    desk.asks(&mut client, &many(cellar::LEVEL, &[id]), None);
    desk.idle(3);
    desk.press("Delete");
    desk.while_asked(|| client.save().unwrap());
    assert!(desk.closes_and_has(WORK));
}

#[test]
fn a_file_that_is_only_on_the_disk_is_kept_before_it_goes() {
    let mut desk = Desk::with_backups("asking-only-on-disk");
    let mut client = desk.link();
    let new = "levels/new.level.json";
    let file = AssetPath::new(new).unwrap();
    let create = Command::new(&file, Edit::CreateFile(Level::new("New")));
    desk.while_asked(|| client.run("New", &[create]).unwrap());
    desk.person(new, vec![Edit::NameLevel(WORK.to_string())]);
    desk.while_asked(|| client.save().unwrap());
    desk.project().undo().unwrap();
    desk.while_asked(|| client.undo().unwrap());
    assert!(desk.backups(Why::Taken).is_empty());
    desk.asks(&mut client, &about(new), None);
    desk.idle(3);
    desk.press("Delete");
    let kept = desk.backups(Why::Taken)[0].read_files().unwrap();
    let bytes = std::fs::read(desk.folder.file(new)).unwrap();
    assert!(kept.contains(&(file, bytes)));
}

#[test]
fn a_no_holds_against_undo_and_redo_of_the_agent_too() {
    let mut desk = Desk::new("asking-no-history");
    let app = desk.editor.app_mut();
    app.let_agents_ask_again_after(Duration::from_secs(60));
    let mut client = desk.link();
    let level = AssetPath::new(cellar::LEVEL).unwrap();
    let id = ObjectId::new("point_light-aaaa").unwrap();
    let lamp = Object::new(id.clone(), "point_light", [Hundredths::ZERO; 3]);
    let place = vec![Command::new(&level, Edit::Create(lamp))];
    desk.while_asked(|| client.run("Place", &place).unwrap());
    desk.asks(&mut client, &many(cellar::LEVEL, &[id]), None);
    desk.idle(12);
    desk.press("Keep");
    let undone = desk.while_asked(|| client.undo());
    let Err(Failed::Refused(why)) = undone else {
        panic!("{undone:?}");
    };
    assert!(why.contains("said no"), "{why}");
    assert_eq!(desk.steps().len(), 1);
}

#[test]
fn a_deletion_the_agent_took_back_is_not_done_again_after_a_no() {
    let mut desk = Desk::new("asking-no-redo");
    let app = desk.editor.app_mut();
    app.let_agents_ask_again_after(Duration::from_secs(60));
    let mut client = desk.link();
    let ids = desk.ids();
    let commands = delete(cellar::LEVEL, &ids[..1]);
    desk.while_asked(|| client.run("Delete", &commands).unwrap());
    desk.while_asked(|| client.undo().unwrap());
    desk.asks(&mut client, &many(cellar::LEVEL, &ids[..1]), None);
    desk.idle(3);
    desk.press("Keep");
    let again = desk.while_asked(|| client.redo());
    let Err(Failed::Refused(why)) = again else {
        panic!("{again:?}");
    };
    assert!(why.contains("said no"), "{why}");
    assert_eq!(desk.ids(), ids);
}

const KEPT: &str = "What you had undone is in File > Backups";
const WAITS: &str = "Another program's change waits";

impl Desk {
    fn shown(&mut self) -> String {
        self.project().level().unwrap().write()
    }

    fn can_redo(&mut self) -> bool {
        self.project().project().undone().len() > 0
    }

    fn works_and_takes_it_back(&mut self) -> String {
        let id = self.ids()[0].clone();
        self.renames(cellar::LEVEL, &id, WORK);
        let work = self.shown();
        self.project().undo().unwrap();
        assert_ne!(self.shown(), work);
        work
    }

    fn another_program_renames(&mut self, id: &ObjectId, name: &str) {
        let mut level = self.project().level().unwrap().clone();
        level.object_mut(id).unwrap().name = name.to_string();
        std::fs::write(self.folder.file(cellar::LEVEL), level.write()).unwrap();
    }

    fn another_program_changes(&mut self, file: &str) {
        if file == cellar::LEVEL {
            let id = self.ids()[1].clone();
            self.another_program_renames(&id, "Theirs");
        } else {
            std::fs::write(self.folder.file(file), FUSE.replace("fuse", "wire")).unwrap();
        }
    }

    fn brings_back(&mut self, work: &str) {
        assert!(!self.can_redo());
        let kept = self.backups(Why::Taken);
        assert_eq!(kept.len(), 1);
        let level = AssetPath::new(cellar::LEVEL).unwrap();
        let copy = (level, work.as_bytes().to_vec());
        assert!(kept[0].read_files().unwrap().contains(&copy));
        assert_ne!(self.shown(), work);
        let came = self.project().bring_back(&kept[0], Keep::Mine);
        assert_eq!(came, Ok(true));
        assert_eq!(self.shown(), work);
    }
}

#[test]
fn undone_work_comes_back_after_another_program_changed_a_file() {
    for (at, file) in [cellar::LEVEL, ITEM].into_iter().enumerate() {
        let mut desk = Desk::with_backups(&format!("asking-undone-outside-{at}"));
        let work = desk.works_and_takes_it_back();
        desk.another_program_changes(file);
        desk.idle(THREE_LOOKS_AT_THE_DISK);
        assert!(desk.sees(KEPT), "{file}");
        desk.brings_back(&work);
    }
}

#[test]
fn saved_work_that_was_undone_comes_back_after_another_program_wrote_over_it() {
    let mut desk = Desk::with_backups("asking-undone-saved");
    let id = desk.ids()[0].clone();
    desk.renames(cellar::LEVEL, &id, WORK);
    desk.key(Key::S, Modifiers::COMMAND);
    let work = desk.shown();
    desk.project().undo().unwrap();
    desk.another_program_changes(cellar::LEVEL);
    desk.idle(THREE_LOOKS_AT_THE_DISK);
    desk.brings_back(&work);
}

#[test]
fn undone_work_outlives_the_answer_about_two_versions() {
    for (at, answer) in ["Keep Mine", "Take the Other"].into_iter().enumerate() {
        let mut desk = Desk::with_backups(&format!("asking-undone-clash-{at}"));
        let id = desk.ids()[1].clone();
        desk.renames(cellar::LEVEL, &id, "Mine");
        let work = desk.works_and_takes_it_back();
        desk.another_program_renames(&id, "Theirs");
        desk.idle(THREE_LOOKS_AT_THE_DISK);
        assert!(desk.sees(FILES));
        desk.press(answer);
        if at == 0 {
            assert!(desk.backups(Why::Taken).is_empty());
            desk.project().redo().unwrap();
            assert_eq!(desk.shown(), work);
        } else {
            assert!(desk.sees(KEPT));
            desk.brings_back(&work);
        }
    }
}

#[test]
fn undone_work_comes_back_after_a_step_of_an_agent() {
    let mut desk = Desk::with_backups("asking-undone-agent");
    let mut client = desk.link();
    let work = desk.works_and_takes_it_back();
    let id = desk.ids()[1].clone();
    desk.agent_renames(&mut client, &id, "Theirs");
    desk.idle(1);
    assert!(desk.sees(KEPT));
    desk.brings_back(&work);
}

#[test]
fn a_save_of_an_agent_and_an_agreed_setting_leave_redo_as_it_is() {
    let mut desk = Desk::with_backups("asking-undone-saves");
    let mut client = desk.link();
    let id = desk.ids()[1].clone();
    desk.renames(cellar::LEVEL, &id, "Mine");
    let work = desk.works_and_takes_it_back();
    desk.while_asked(|| client.save().unwrap());
    let menu = Question::Settings(Json::parse(r#"{"saving": "menu"}"#).unwrap());
    desk.asks(&mut client, &menu, None);
    desk.idle(3);
    desk.press("Change");
    desk.idle(THREE_LOOKS_AT_THE_DISK);
    assert!(desk.backups(Why::Taken).is_empty());
    desk.project().redo().unwrap();
    assert_eq!(desk.shown(), work);
}

#[test]
fn undone_work_comes_back_after_an_agreed_deletion() {
    let mut desk = Desk::with_backups("asking-undone-agreed");
    let mut client = desk.link();
    let work = desk.works_and_takes_it_back();
    let id = desk.ids()[1].clone();
    desk.asks(&mut client, &many(cellar::LEVEL, &[id]), None);
    desk.idle(12);
    desk.press("Delete");
    assert!(desk.sees(KEPT));
    assert!(!desk.can_redo());
    let kept = desk.backups(Why::Taken);
    let has_it = |backup: &&Backup| {
        let files = backup.read_files().unwrap();
        files.iter().any(|(_, bytes)| bytes == work.as_bytes())
    };
    let backup = kept.iter().find(has_it).unwrap();
    assert_eq!(desk.project().bring_back(backup, Keep::Mine), Ok(true));
    assert_eq!(desk.shown(), work);
}

#[test]
fn undone_work_outlives_play_and_comes_back_when_a_file_changed_meanwhile() {
    for is_changed in [false, true] {
        let mut desk = Desk::with_backups(&format!("asking-undone-play-{is_changed}"));
        let mut client = desk.link();
        let work = desk.works_and_takes_it_back();
        desk.while_asked(|| client.play(PlayOrder::Start).unwrap());
        desk.idle(2);
        assert!(desk.editor.app().play().is_some());
        if is_changed {
            desk.another_program_changes(cellar::LEVEL);
            desk.idle(THREE_LOOKS_AT_THE_DISK);
        }
        desk.while_asked(|| client.play(PlayOrder::Stop).unwrap());
        desk.idle(2);
        assert!(desk.editor.app().play().is_none());
        desk.idle(THREE_LOOKS_AT_THE_DISK);
        if is_changed {
            assert!(desk.sees(KEPT));
            desk.brings_back(&work);
        } else {
            assert!(desk.backups(Why::Taken).is_empty());
            desk.project().redo().unwrap();
            assert_eq!(desk.shown(), work);
        }
    }
}

#[test]
fn undone_work_comes_back_after_an_older_backup_was_brought_back() {
    let mut desk = Desk::with_backups("asking-undone-backup");
    let id = desk.ids()[1].clone();
    desk.renames(cellar::LEVEL, &id, "Mine");
    desk.key(Key::S, Modifiers::COMMAND);
    let work = desk.works_and_takes_it_back();
    let opened = desk.backups(Why::Opened)[0].clone();
    assert_eq!(desk.project().bring_back(&opened, Keep::Mine), Ok(true));
    desk.brings_back(&work);
}

#[test]
fn a_change_of_another_program_waits_until_undone_work_can_be_kept() {
    let mut desk = Desk::with_backups("asking-undone-waits");
    let work = desk.works_and_takes_it_back();
    let before = desk.shown();
    let place = desk.folder.file("work/editor/backups");
    std::fs::remove_dir_all(&place).unwrap();
    std::fs::write(&place, "in the way").unwrap();
    desk.another_program_changes(cellar::LEVEL);
    desk.idle(THREE_LOOKS_AT_THE_DISK);
    assert!(desk.sees(WAITS));
    assert_eq!(desk.shown(), before);
    assert!(desk.can_redo());
    std::fs::remove_file(&place).unwrap();
    desk.idle(THREE_LOOKS_AT_THE_DISK);
    assert!(desk.sees(KEPT));
    desk.brings_back(&work);
}

#[test]
fn nothing_is_copied_when_nothing_was_undone() {
    let mut desk = Desk::with_backups("asking-nothing-undone");
    let mut client = desk.link();
    for file in [cellar::LEVEL, ITEM] {
        desk.another_program_changes(file);
        desk.idle(THREE_LOOKS_AT_THE_DISK);
        assert!(desk.sees("Read ") && !desk.sees(KEPT), "{file}");
    }
    let id = desk.ids()[0].clone();
    desk.agent_renames(&mut client, &id, "Agent");
    desk.idle(1);
    assert!(!desk.sees(KEPT));
    assert!(desk.backups(Why::Taken).is_empty());
}

#[test]
fn undone_work_is_kept_when_a_material_changes_while_the_game_plays() {
    let mut desk = Desk::with_backups("asking-undone-material");
    let mut client = desk.link();
    let place = desk.folder.file("work/editor/backups");
    let material = desk.folder.file("assets/materials/undone.material.json");
    let paint = |rough: &str| {
        let text = format!(r#"{{"format": "tickora-material", "version": 0, "rough": {rough}}}"#);
        std::fs::write(&material, text).unwrap();
    };
    std::fs::create_dir_all(material.parent().unwrap()).unwrap();
    paint("0.9");
    desk.idle(THREE_LOOKS_AT_THE_DISK);
    assert_eq!(desk.steps(), [], "a new file is no step");
    let work = desk.works_and_takes_it_back();
    desk.while_asked(|| client.play(PlayOrder::Start).unwrap());
    desk.idle(2);

    std::fs::remove_dir_all(&place).unwrap();
    std::fs::write(&place, "in the way").unwrap();
    paint("0.5");
    desk.idle(THREE_LOOKS_AT_THE_DISK);
    assert!(desk.sees(WAITS));
    assert!(desk.can_redo());

    std::fs::remove_file(&place).unwrap();
    desk.idle(THREE_LOOKS_AT_THE_DISK);
    assert!(desk.sees(KEPT));
    assert!(desk.editor.app().play().is_some());
    desk.brings_back(&work);
}

const METER: &str = "meters/fear.meter.json";
const FEAR: &str = r#"{"format": "tickora-meter 0", "label": "fear"}"#;

#[test]
fn an_item_and_a_meter_changed_or_deleted_by_another_program_wait_until_the_game_ends() {
    for is_deleted in [false, true] {
        let mut desk = Desk::with_backups(&format!("asking-carried-play-{is_deleted}"));
        let mut client = desk.link();
        std::fs::create_dir_all(desk.folder.file("meters")).unwrap();
        std::fs::write(desk.folder.file(METER), FEAR).unwrap();
        desk.idle(THREE_LOOKS_AT_THE_DISK);
        let work = desk.works_and_takes_it_back();
        desk.while_asked(|| client.play(PlayOrder::Start).unwrap());
        desk.idle(2);
        assert!(desk.editor.app().play().is_some());

        let old = "\"label\": \"old ";
        let after = |text: &str| (!is_deleted).then(|| text.replace("\"label\": \"", old));
        for (file, text) in [(ITEM, FUSE), (METER, FEAR)] {
            let place = desk.folder.file(file);
            match after(text) {
                Some(text) => std::fs::write(place, text).unwrap(),
                None => std::fs::remove_file(place).unwrap(),
            }
        }
        let holds = |desk: &mut Desk, file: &str| {
            let file = AssetPath::new(file).unwrap();
            desk.project().project().text(&file).map(str::to_string)
        };
        desk.idle(THREE_LOOKS_AT_THE_DISK);
        assert_eq!(holds(&mut desk, ITEM).as_deref(), Some(FUSE));
        assert_eq!(holds(&mut desk, METER).as_deref(), Some(FEAR));
        assert!(desk.can_redo());

        desk.while_asked(|| client.play(PlayOrder::Stop).unwrap());
        desk.idle(THREE_LOOKS_AT_THE_DISK);
        assert_eq!(holds(&mut desk, ITEM), after(FUSE));
        assert_eq!(holds(&mut desk, METER), after(FEAR));
        assert!(desk.sees(KEPT));
        desk.brings_back(&work);
    }
}

#[test]
fn more_than_fifty_deletes_beside_a_new_name_that_is_followed_still_ask() {
    let mut desk = Desk::new("asking-fifty");
    let mut client = desk.link();
    let kinds = Kinds::engine();
    let new =
        |id: &str, kind: &str| Object::new(ObjectId::new(id).unwrap(), kind, [Hundredths::ZERO; 3]);
    let mut arrival = new("arrival-a", "arrival");
    arrival.name = "Top".to_string();
    let lamps = (0..51).map(|number| new(&format!("point_light-{number:04}"), "point_light"));
    let lamps: Vec<Object> = lamps.collect();
    let ids: Vec<ObjectId> = lamps.iter().map(|lamp| lamp.id().clone()).collect();
    let all = lamps.into_iter().chain([arrival]).map(Edit::Create);
    desk.person(ATTIC, all.collect());
    let mut exit = new("exit-a", "exit");
    for (name, text) in [("leads_to", ATTIC), ("arrives_at", "Top")] {
        exit.set(&kinds, name, Value::Text(text.to_string()))
            .unwrap();
    }
    desk.person(cellar::LEVEL, vec![Edit::Create(exit)]);
    let arrives_at = |desk: &mut Desk| {
        let level = desk.project().project().level(&main_level()).unwrap();
        let exit = level.object(&ObjectId::new("exit-a").unwrap()).unwrap();
        exit.get(&kinds, "arrives_at").unwrap().clone()
    };

    let field = Field::Name("Landing".to_string());
    let edit = Edit::Change(ObjectId::new("arrival-a").unwrap(), field);
    let rename = Command::new(&AssetPath::new(ATTIC).unwrap(), edit);
    let step = |ids: &[ObjectId]| -> Vec<Command> {
        delete(ATTIC, ids)
            .into_iter()
            .chain([rename.clone()])
            .collect()
    };
    let ran = desk.while_asked(|| client.run("Tidy", &step(&ids)));
    assert!(matches!(ran, Err(Failed::MustAsk(_))), "{ran:?}");
    assert_eq!(desk.steps().len(), 2);
    assert_eq!(arrives_at(&mut desk), Value::Text("Top".to_string()));

    let ran = desk.while_asked(|| client.run("Tidy", &step(&ids[1..])));
    assert!(ran.unwrap().0);
    assert_eq!(arrives_at(&mut desk), Value::Text("Landing".to_string()));
    desk.while_asked(|| client.undo().unwrap());
    assert_eq!(arrives_at(&mut desk), Value::Text("Top".to_string()));
}

fn main_level() -> AssetPath {
    AssetPath::new(cellar::LEVEL).unwrap()
}
