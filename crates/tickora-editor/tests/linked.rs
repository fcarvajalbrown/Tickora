#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "shared/roomy.rs"]
mod roomy;

use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use common::Folder;
use egui::{Event, Key, Modifiers, PointerButton};
use tickora_core::path::AssetPath;
use tickora_editor::fields::Target;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_link::{Client, Failed, Found, LinkFile, Question};
use tickora_project::{Author, Command, Edit, Field, Hundredths, Level, Object, ObjectId};
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::{AdapterChoice, GraphicsDevice, PerspectiveCamera, Rotator};

const HEAD: &str = "mesh-head";
const NEW: &str = "mesh-agnt";
const NAME: &str = "Head from the agent";

static GRAPHICS: LazyLock<GraphicsDevice> =
    LazyLock::new(|| GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap());

struct Desk {
    folder: Folder,
    editor: Screenless,
}

fn id(text: &str) -> ObjectId {
    ObjectId::new(text).unwrap()
}

fn file() -> AssetPath {
    AssetPath::new(cellar::LEVEL).unwrap()
}

fn at(x: f64, y: f64, z: f64) -> [Hundredths; 3] {
    [x, y, z].map(|part| Hundredths::nearest(part).unwrap())
}

impl Desk {
    fn new(name: &str) -> Desk {
        let folder = Folder::new(name);
        cellar::write(folder.path()).unwrap();
        let project = OpenProject::open(folder.path()).unwrap();
        let size = (1280, 960);
        let mut editor = Screenless::new(&GRAPHICS, roomy::layout(), Some(project), size).unwrap();
        let turn = Rotator::new(-16.0, -39.0, 0.0);
        let camera = PerspectiveCamera::new([-420.0, 330.0, 230.0], turn, DEFAULT_FOV).unwrap();
        editor.app_mut().view_mut().stand_at(camera);
        editor.app_mut().link_agents();
        let mut desk = Desk { folder, editor };
        desk.idle(4);
        desk
    }

    fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.editor.frame(Vec::new());
        }
    }

    fn press(&mut self, modifiers: Modifiers, key: Key) {
        for pressed in [true, false] {
            self.editor.frame(vec![
                Event::ModifiersChanged(modifiers),
                Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                },
            ]);
        }
        self.idle(3);
    }

    fn click(&mut self, words: &str) {
        let texts = self.editor.texts();
        let button = texts.iter().rev().find(|text| text.text == words);
        let pos = button.unwrap().place.center();
        self.editor.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.editor.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.idle(4);
    }

    fn link(&self) -> Client {
        match Client::find(self.folder.path()) {
            Found::Linked(client) => client,
            Found::Nothing => panic!("the editor wrote no link file"),
            Found::Dead(reason) => panic!("{reason}"),
        }
    }

    fn while_asked<T: Send>(&mut self, asks: impl FnOnce() -> T + Send) -> T {
        std::thread::scope(|scope| {
            let asking = scope.spawn(asks);
            let began = Instant::now();
            while !asking.is_finished() {
                assert!(began.elapsed() < Duration::from_secs(30), "the link hangs");
                self.editor.frame(Vec::new());
                std::thread::sleep(Duration::from_millis(1));
            }
            asking.join().unwrap()
        })
    }

    fn project(&self) -> &OpenProject {
        self.editor.app().project().unwrap()
    }

    fn level(&self) -> &Level {
        self.project().level().unwrap()
    }

    fn steps(&self) -> Vec<(Author, String)> {
        let done = self.project().project().done();
        done.map(|step| (step.by(), step.name().to_string()))
            .collect()
    }

    fn shows(&self, part: &str) -> bool {
        self.editor
            .texts()
            .iter()
            .any(|text| text.text.contains(part))
    }

    fn new_head(&self) -> Command {
        let mut head = self.level().object(&id(HEAD)).unwrap().copied(id(NEW));
        head.name = NAME.to_string();
        head.at = at(-60.0, 120.0, 90.0);
        Command::new(&file(), Edit::Create(head))
    }

    fn person_moves(&mut self, name: &str, to: [Hundredths; 3]) {
        let project = self.editor.app_mut().project_mut().unwrap();
        let moved = Command::new(&file(), Edit::Change(id(name), Field::At(to)));
        project
            .run(Author::Person, &format!("Move {name}"), vec![moved])
            .unwrap();
        self.idle(3);
    }
}

fn pictures() -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/live");
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn read(client_levels: &[(AssetPath, String)], desk: &Desk) -> Level {
    let kinds = desk.project().project().kinds();
    let text = &client_levels
        .iter()
        .find(|(known, _)| *known == file())
        .unwrap()
        .1;
    Level::read(kinds, text.as_bytes()).unwrap()
}

fn object<'a>(level: &'a Level, name: &str) -> Option<&'a Object> {
    level.object(&id(name))
}

#[test]
fn what_the_agent_places_shows_at_once_and_the_person_takes_it_back() {
    let mut desk = Desk::new("linked-places");
    let mut client = desk.link();
    desk.idle(3);
    assert_eq!(desk.editor.app().links(), 1);
    assert!(desk.shows("Agent linked"));
    assert!(!desk.shows(NAME));
    let folder = pictures();
    let before = desk.editor.picture().unwrap();
    std::fs::write(folder.join("1-before.png"), before.to_png().unwrap()).unwrap();

    let head = desk.new_head();
    let name = format!("Place {NEW}");
    let ran = desk.while_asked(|| client.run(&name, &[head]).unwrap());
    assert!(ran.0);
    desk.idle(4);
    assert!(object(desk.level(), NEW).is_some());
    assert_eq!(desk.steps(), vec![(Author::Agent, name.clone())]);
    assert!(desk.shows(NAME), "the Outliner lists it");
    assert!(
        desk.shows(&format!("Agent: {name}")),
        "the status bar names the author"
    );
    assert!(desk.shows("Show"));
    assert!(desk.project().has_unsaved_changes());
    let after = desk.editor.picture().unwrap();
    assert!(after.pixels != before.pixels);
    std::fs::write(folder.join("2-agent-placed.png"), after.to_png().unwrap()).unwrap();

    desk.editor.app_mut().select(Some(Target::Object(id(NEW))));
    desk.idle(4);
    assert!(desk.shows(NEW), "Details shows its id");
    let selected = desk.editor.picture().unwrap();
    std::fs::write(
        folder.join("2b-agent-placed-selected.png"),
        selected.to_png().unwrap(),
    )
    .unwrap();
    desk.editor.app_mut().select(None);
    desk.idle(2);

    desk.press(Modifiers::COMMAND, Key::Z);
    assert!(object(desk.level(), NEW).is_none());
    assert!(!desk.shows(NAME));
    assert!(desk.shows(&format!("Undone: Agent: {name}")));
    let undone = desk.editor.picture().unwrap();
    std::fs::write(folder.join("3-undone.png"), undone.to_png().unwrap()).unwrap();
    let seen = desk.while_asked(|| client.state(None).unwrap());
    assert!(object(&read(&seen.content.unwrap().levels, &desk), NEW).is_none());
    assert_eq!((seen.done, seen.undone), (0, 1));
}

#[test]
fn the_agent_reads_what_the_person_moved_and_undoes_only_its_own_last_step() {
    let mut desk = Desk::new("linked-undo");
    let mut client = desk.link();
    let head = desk.new_head();
    desk.while_asked(|| client.run("Place", &[head]).unwrap());
    let to = at(-10.0, 40.0, 90.0);
    desk.person_moves(NEW, to);
    let seen = desk.while_asked(|| client.state(None).unwrap());
    let level = read(&seen.content.unwrap().levels, &desk);
    assert_eq!(object(&level, NEW).unwrap().at, to);

    let refused = desk.while_asked(|| client.undo());
    let Err(Failed::Refused(why)) = refused else {
        panic!("the agent took back the person's step");
    };
    assert!(why.contains("only a person"), "{why}");
    assert_eq!(object(desk.level(), NEW).unwrap().at, to);
    assert_eq!(desk.steps().len(), 2);

    let lower = Command::new(&file(), Edit::Change(id(NEW), Field::At(at(0.0, 0.0, 0.0))));
    desk.while_asked(|| client.run("Lower", &[lower]).unwrap());
    let taken = desk.while_asked(|| client.undo().unwrap());
    assert_eq!(taken.step, "Lower");
    assert_eq!(object(desk.level(), NEW).unwrap().at, to);
    desk.idle(2);
    assert!(desk.shows("Agent took back: Lower"));
    desk.press(Modifiers::COMMAND, Key::Z);
    desk.press(Modifiers::COMMAND, Key::Z);
    assert!(object(desk.level(), NEW).is_none());
    assert!(desk.steps().is_empty());
}

#[test]
fn the_agent_may_delete_what_the_person_has_selected() {
    let mut desk = Desk::new("linked-selected");
    let mut client = desk.link();
    desk.editor.app_mut().select(Some(Target::Object(id(HEAD))));
    desk.idle(3);
    let delete = Command::new(&file(), Edit::Delete(id(HEAD)));
    desk.while_asked(|| client.run("Delete", &[delete]).unwrap());
    desk.idle(4);
    assert!(object(desk.level(), HEAD).is_none());
    desk.press(Modifiers::COMMAND, Key::Z);
    assert!(object(desk.level(), HEAD).is_some());
}

#[test]
fn the_agent_saves_through_the_editor_and_each_side_outlives_the_other() {
    let mut desk = Desk::new("linked-away");
    let mut client = desk.link();
    let head = desk.new_head();
    desk.while_asked(|| client.run("Place", &[head]).unwrap());
    let saved = desk.while_asked(|| client.save().unwrap());
    assert_eq!(saved.0, vec![cellar::LEVEL.to_string()]);
    assert!(!desk.project().has_unsaved_changes());
    let on_disk = std::fs::read(desk.folder.file(cellar::LEVEL)).unwrap();
    assert_eq!(on_disk, desk.level().write().into_bytes());
    let lower = Command::new(&file(), Edit::Change(id(NEW), Field::At(at(0.0, 0.0, 0.0))));
    desk.while_asked(|| client.run("Lower", &[lower]).unwrap());
    desk.editor.app_mut().project_mut().unwrap().save().unwrap();

    drop(client);
    let began = Instant::now();
    while desk.editor.app().links() > 0 {
        assert!(began.elapsed() < Duration::from_secs(10));
        desk.idle(1);
    }
    assert_eq!(desk.steps().len(), 2);
    desk.idle(1);
    assert!(!desk.shows("Agent linked"));

    let mut client = desk.link();
    let Desk { folder, editor } = desk;
    drop(editor);
    assert!(matches!(client.state(None), Err(Failed::Lost(_))));
    assert_eq!(LinkFile::read(folder.path()).unwrap(), None);
}

#[test]
fn when_the_agent_removes_the_open_level_another_is_shown_and_undo_brings_it_back() {
    let mut desk = Desk::new("linked-removed");
    let mut client = desk.link();
    desk.editor.app_mut().select(Some(Target::Object(id(HEAD))));
    desk.idle(3);
    let attic = AssetPath::new("levels/attic.level.json").unwrap();
    let create = Command::new(&attic, Edit::CreateFile(Level::new("Attic")));
    desk.while_asked(|| client.run("Attic", &[create]).unwrap());
    let delete = Command::new(&file(), Edit::DeleteFile);
    let refused = desk.while_asked(|| client.run("Remove", &[delete]));
    let Err(Failed::Refused(why)) = refused else {
        panic!("the level went away without a question");
    };
    assert!(why.contains("tickora_delete_file"), "{why}");
    assert_eq!(*desk.project().file(), file());
    assert_eq!(desk.steps().len(), 1);
    let about = Question::DeleteFile(file());
    desk.while_asked(|| client.ask_the_person(&about, None).unwrap());
    desk.idle(3);
    desk.click("Delete");
    assert_eq!(*desk.project().file(), attic);
    assert_eq!(desk.editor.app().selected(), None);
    desk.press(Modifiers::COMMAND, Key::Z);
    assert_eq!(*desk.project().file(), file());
    assert!(object(desk.level(), HEAD).is_some());
}
