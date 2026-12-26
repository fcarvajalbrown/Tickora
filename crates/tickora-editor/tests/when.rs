mod common;

use common::Folder;
use egui::accesskit::Role;
use egui::{Key, Modifiers, vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, Node};
use tickora_core::path::AssetPath;
use tickora_editor::app::EditorApp;
use tickora_editor::fields::Target;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_project::{
    Author, Command, Edit, Field, Hundredths, Kinds, Level, Line, Object, ObjectId, Value,
    script_of,
};

const LEVEL: &str = "levels/room.level.json";
const TRIGGER: &str = "trigger-aaaa";
const LAMP: &str = "point_light-aaaa";
const DOOR: &str = "door-aaaa";
const KEY: &str = "key-aaaa";
const PROJECT: &str =
    r#"{"format": "tickora-project 0", "name": "Room", "first_level": "levels/room.level.json"}"#;
const ENTERED: &str = "Entered: the first one came in";
const DO: &str = "+ Do something";
const EVENT: &str = "+ Add an event";

struct Desk {
    window: Harness<'static, EditorApp>,
    _folder: Folder,
}

fn id(text: &str) -> ObjectId {
    ObjectId::new(text).unwrap()
}

fn level() -> Level {
    let kinds = Kinds::engine();
    let mut level = Level::new("Room");
    for (at, (name, called, file)) in [
        (TRIGGER, "Half way", None),
        (LAMP, "Lamp", None),
        (DOOR, "Cellar door", Some(("model", "meshes/door.glb"))),
        (KEY, "Iron key", Some(("model", "meshes/key.glb"))),
        ("sound-aaaa", "Bang", Some(("sound", "audio/bang.wav"))),
    ]
    .into_iter()
    .enumerate()
    {
        let kind = name.split('-').next().unwrap();
        let x = Hundredths::whole(100 * at as i16);
        let mut object = Object::new(id(name), kind, [x, Hundredths::ZERO, Hundredths::ZERO]);
        object.name = called.to_string();
        if let Some((setting, file)) = file {
            let file = Value::Text(file.to_string());
            object.set(&kinds, setting, file).unwrap();
        }
        level.insert(&kinds, object).unwrap();
    }
    level
}

impl Desk {
    fn new(name: &str) -> Desk {
        let folder = Folder::new(&format!("when-{name}"));
        std::fs::create_dir_all(folder.file("levels")).unwrap();
        std::fs::write(folder.file("tickora.json"), PROJECT).unwrap();
        std::fs::write(folder.file(LEVEL), level().write()).unwrap();
        let project = OpenProject::open(folder.path()).unwrap();
        let window = Harness::builder()
            .with_size(vec2(1920.0, 1080.0))
            .with_accessibility_check(false)
            .build_eframe(|creation| {
                EditorApp::new(&creation.egui_ctx, LayoutFile::none()).with_project(Some(project))
            });
        let mut desk = Desk {
            window,
            _folder: folder,
        };
        desk.select(TRIGGER);
        desk
    }

    fn select(&mut self, name: &str) {
        let target = Target::Object(id(name));
        self.window.state_mut().select(Some(target));
        self.window.run_steps(4);
    }

    fn find<'a>(&'a self, role: Role, label: &'a str) -> Node<'a> {
        let mut all = self.window.query_all_by_role_and_label(role, label);
        all.next_back().unwrap_or_else(|| panic!("no {label:?}"))
    }

    fn sees(&self, words: &str) -> bool {
        self.window.query_by_label_contains(words).is_some()
    }

    fn click(&mut self, role: Role, label: &str) {
        self.find(role, label).click();
        self.window.run_steps(4);
    }

    fn press(&mut self, labels: &[&str]) {
        for label in labels {
            self.click(Role::Button, label);
        }
    }

    fn choose(&mut self, list: &str, entry: &str) {
        self.click(Role::ComboBox, list);
        self.click(Role::Button, entry);
    }

    fn write(&mut self, role: Role, label: &str, text: &str) {
        self.click(role, label);
        self.window.key_press_modifiers(Modifiers::COMMAND, Key::A);
        self.window.event(egui::Event::Text(text.to_string()));
        self.window.run_steps(2);
    }

    fn undo(&mut self) {
        self.window.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        self.window.run_steps(4);
    }

    fn project(&self) -> &OpenProject {
        self.window.state().project().unwrap()
    }

    fn steps(&self) -> Vec<String> {
        let done = self.project().project().done();
        done.map(|step| step.name().to_string()).collect()
    }

    fn script(&self) -> String {
        let file = script_of(&AssetPath::new(LEVEL).unwrap()).unwrap();
        let script = self.project().project().script(&file);
        script.unwrap_or_default().to_string()
    }

    fn lines(&self, name: &str) -> Vec<Line> {
        let level = self.project().level().unwrap();
        level.object(&id(name)).unwrap().on().to_vec()
    }

    fn run(&mut self, name: &str, edits: Vec<Edit>) {
        let project = self.window.state_mut().project_mut().unwrap();
        let file = project.file().clone();
        let commands = edits.into_iter().map(|edit| Command::new(&file, edit));
        project
            .run(Author::Person, name, commands.collect())
            .unwrap();
        self.window.run_steps(4);
    }

    fn with_the_goal(name: &str) -> Desk {
        let mut desk = Desk::new(name);
        desk.press(&[EVENT, ENTERED]);
        desk.press(&[DO, "Cellar door", "Shut"]);
        desk.press(&[DO, "Lamp", "Put Out"]);
        desk.press(&[DO, "Bang", "Play"]);
        desk
    }
}

#[test]
fn a_person_makes_a_trigger_shut_a_door_put_out_a_lamp_and_play_a_sound() {
    let mut desk = Desk::with_the_goal("goal");
    assert_eq!(
        desk.script(),
        "fn half_way_entered(me, who) {\n    object(\"Cellar door\").shut();\n    object(\"Lamp\").put_out();\n    object(\"Bang\").play();\n}\n"
    );
    assert_eq!(
        desk.steps(),
        [
            "Add Entered to Half way",
            "Add Shut Cellar door to Half way",
            "Add Put Out Lamp to Half way",
            "Add Play Bang to Half way",
        ]
    );
    for _ in 0..4 {
        desk.undo();
    }
    assert!(desk.steps().is_empty());
    assert!(desk.lines(TRIGGER).is_empty());
    assert_eq!(desk.script(), "");
}

#[test]
fn a_step_changes_moves_and_goes_and_once_is_ticked() {
    let mut desk = Desk::with_the_goal("steps");
    desk.choose("Entered, step 1: does", "Open");
    desk.choose("Entered, step 2: object", "Cellar door");
    desk.press(&["Earlier Entered, step 3"]);
    desk.press(&["Remove Entered, step 3"]);
    assert_eq!(
        desk.script(),
        "fn half_way_entered(me, who) {\n    object(\"Cellar door\").open();\n    object(\"Bang\").play();\n}\n"
    );
    desk.click(Role::CheckBox, "Entered: Only the first time");
    assert!(desk.lines(TRIGGER)[0].once());
    desk.press(&["Remove Entered"]);
    assert!(desk.lines(TRIGGER).is_empty());
    assert_eq!(desk.script(), "");
}

#[test]
fn words_and_seconds_are_typed_and_a_wait_puts_the_rest_later() {
    let mut desk = Desk::new("words");
    desk.press(&[EVENT, ENTERED]);
    desk.press(&[DO, "Show words"]);
    desk.write(Role::TextInput, "Entered, step 1", "It is dark.");
    desk.press(&[DO, "Wait"]);
    desk.write(Role::SpinButton, "Entered, step 2", "2.5");
    desk.press(&[DO, "The player", "Loses"]);
    assert_eq!(
        desk.script(),
        "fn half_way_entered(me, who) {\n    say(\"It is dark.\");\n    after(2.5, \"half_way_entered_2\");\n}\n\nfn half_way_entered_2(me, who) {\n    level().lose();\n}\n"
    );
    let steps = desk.steps();
    assert_eq!(steps[2], "Set Show Words of Half way");
    assert_eq!(steps[4], "Set Wait of Half way");
}

#[test]
fn a_target_that_is_gone_or_there_twice_is_told_and_can_be_chosen_again() {
    let mut desk = Desk::with_the_goal("gone");
    let name = Field::Name("Old lamp".to_string());
    desk.run("Rename", vec![Edit::Change(id(LAMP), name)]);
    assert!(desk.script().contains("object(\"Old lamp\").put_out()"));
    assert!(!desk.sees("Choose another"));
    desk.run("Delete", vec![Edit::Delete(id(LAMP))]);
    assert!(desk.sees("Nothing in this level is called \"Old lamp\". Choose another."));
    desk.choose("Entered, step 2: object", "Bang");
    assert!(!desk.sees("Choose another"));
    assert!(
        desk.script().contains(
            "play();
    object(\"Bang\").play()"
        ) || desk.script().contains(
            "shut();
    object(\"Bang\").play()"
        )
    );
}

#[test]
fn a_lamp_says_who_puts_it_out_and_leads_there() {
    let mut desk = Desk::with_the_goal("reached");
    desk.select(LAMP);
    assert!(desk.sees("Entered: Put Out"));
    desk.press(&["Half way"]);
    let selected = desk.window.state().selected().cloned();
    assert_eq!(selected, Some(Target::Object(id(TRIGGER))));
}

#[test]
fn steps_written_as_text_are_named_and_left_alone() {
    let mut desk = Desk::new("text");
    let line = Line::new("entered", "by_hand", false).unwrap();
    let on = Edit::Change(id(TRIGGER), Field::On(vec![line]));
    desk.run("Line", vec![on]);
    assert!(desk.sees("The steps \"by_hand\" are in no script"));
    let file = script_of(&AssetPath::new(LEVEL).unwrap()).unwrap();
    let text = "fn by_hand(me, who) { if object(\"Lamp\").is_lit { me.switch_off(); } }";
    let project = desk.window.state_mut().project_mut().unwrap();
    let command = Command::new(&file, Edit::Script(Some(text.to_string())));
    project.run(Author::Person, "Text", vec![command]).unwrap();
    desk.window.run_steps(4);
    assert!(desk.sees("by_hand is written as text in levels/room.rhai, line 1"));
    assert!(desk.window.query_by_label(DO).is_none());
    let broken = Command::new(&file, Edit::Script(Some("fn by_hand(".to_string())));
    let project = desk.window.state_mut().project_mut().unwrap();
    project.run(Author::Person, "Broken", vec![broken]).unwrap();
    desk.window.run_steps(4);
    assert!(desk.sees("levels/room.rhai line 1 cannot be read"));
}

#[test]
fn the_key_of_a_door_is_chosen_by_name() {
    let mut desk = Desk::new("key");
    desk.select(DOOR);
    desk.choose("Key", "Iron key");
    let kinds = Kinds::engine();
    let level = desk.project().level().unwrap();
    let door = level.object(&id(DOOR)).unwrap();
    assert_eq!(door.get(&kinds, "key"), Some(&Value::Text(KEY.to_string())));
}
