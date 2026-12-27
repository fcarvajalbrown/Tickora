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
use tickora_editor::panel::Panel;
use tickora_editor::picture::Screenless;
use tickora_project::{
    Author, Command, Edit, Field, Hundredths, Kinds, Level, Line, Object, ObjectId, Value,
    script_of,
};
use tickora_render::{AdapterChoice, GraphicsDevice};

const LEVEL: &str = "levels/room.level.json";
const TRIGGER: &str = "trigger-aaaa";
const LAMP: &str = "point_light-aaaa";
const DOOR: &str = "door-aaaa";
const KEY: &str = "key-aaaa";
const PROJECT: &str =
    r#"{"format": "tickora-project 0", "name": "Room", "first_level": "levels/room.level.json"}"#;
const FUSE: &str = r#"{"format": "tickora-item 0", "label": "old fuse", "model": "meshes/fuse.glb", "at_most": 3}"#;
const ENTERED: &str = "Entered: somebody came in while nobody was inside";
const DO: &str = "+ Do something";
const ONLY_IF: &str = "+ Only if";
const EVENT: &str = "+ Add an event";

struct Desk {
    window: Harness<'static, EditorApp>,
    folder: Folder,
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
        ("item-aaaa", "Spare fuse", None),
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
        std::fs::create_dir_all(folder.file("items")).unwrap();
        std::fs::write(folder.file("items/fuse.item.json"), FUSE).unwrap();
        let project = OpenProject::open(folder.path()).unwrap();
        let window = Harness::builder()
            .with_size(vec2(1920.0, 1080.0))
            .with_accessibility_check(false)
            .build_eframe(|creation| {
                EditorApp::new(&creation.egui_ctx, LayoutFile::none()).with_project(Some(project))
            });
        let mut desk = Desk { window, folder };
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

    fn reads_the_files_again(&mut self) {
        let project = self.window.state_mut().project_mut().unwrap();
        project.read_again().unwrap();
        self.window.run_steps(4);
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

#[test]
fn a_mistake_in_a_script_is_among_the_warnings_until_it_is_mended() {
    let mut desk = Desk::with_the_goal("warnings");
    let warns = |desk: &Desk| {
        let mut warnings = desk.project().warnings();
        warnings.any(|it| it.contains("no object is called \"Lamp\""))
    };
    assert!(!warns(&desk));
    desk.run("Delete", vec![Edit::Delete(id(LAMP))]);
    assert!(warns(&desk));
    desk.undo();
    assert!(!warns(&desk));
}

#[test]
fn a_selected_trigger_has_a_line_to_each_thing_it_changes_and_the_things_lead_back() {
    let desk = Desk::with_the_goal("lines");
    let folder = desk.folder.path();
    let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
    let words = |project: &OpenProject, selected: &str| {
        let mut copy = OpenProject::open(folder).unwrap();
        let level = project.level().unwrap();
        let on = level.object(&id(TRIGGER)).unwrap().on().to_vec();
        let file = copy.file().clone();
        let script = script_of(&file).unwrap();
        let text = project.project().script(&script).unwrap().to_string();
        let commands = vec![
            Command::new(&file, Edit::Change(id(TRIGGER), Field::On(on))),
            Command::new(&script, Edit::Script(Some(text))),
        ];
        copy.run(Author::Person, "Copy", commands).unwrap();
        let mut editor =
            Screenless::new(&graphics, LayoutFile::none(), Some(copy), (1280, 720)).unwrap();
        editor.app_mut().select(Some(Target::Object(id(selected))));
        for _ in 0..4 {
            editor.frame(Vec::new());
        }
        let place = editor.app().view().place().unwrap();
        let texts = editor.texts().into_iter();
        let inside = texts.filter(|text| place.contains(text.place.center()));
        inside.map(|text| text.text).collect::<Vec<String>>()
    };
    let of_the_trigger = words(desk.project(), TRIGGER);
    for does in ["Shut", "Put Out", "Play"] {
        assert!(
            of_the_trigger.iter().any(|it| it.starts_with(does)),
            "{does}"
        );
    }
    let of_the_lamp = words(desk.project(), LAMP);
    assert!(of_the_lamp.iter().any(|it| it.starts_with("Put Out")));
    assert!(!of_the_lamp.iter().any(|it| it.starts_with("Shut")));
}

#[test]
fn among_many_objects_a_step_is_found_by_typing() {
    let mut desk = Desk::new("many");
    let lamps = (0..15).map(|at| {
        let lamp = id(&format!("point_light-lamp{at}"));
        let mut lamp = Object::new(lamp, "point_light", [Hundredths::ZERO; 3]);
        lamp.name = format!("Torch {at}");
        Edit::Create(lamp)
    });
    desk.run("Torches", lamps.collect());
    desk.press(&[EVENT, ENTERED, DO]);
    let offers_the_sound = |desk: &Desk| {
        let mut buttons = desk
            .window
            .query_all_by_role_and_label(Role::Button, "Bang");
        buttons.next().is_some()
    };
    assert!(offers_the_sound(&desk));
    desk.write(Role::TextInput, "Search the objects", "torch 12");
    assert!(!offers_the_sound(&desk));
    desk.press(&["Torch 12", "Light"]);
    assert!(desk.script().contains("object(\"Torch 12\").light();"));
    assert!(desk.window.query_by_label("Search the objects").is_none());
    desk.choose("Entered, step 1: object", "Cellar door");
    assert!(desk.script().contains("object(\"Cellar door\").open();"));
}

#[test]
fn a_person_makes_steps_wait_for_a_lamp_with_something_else_if_not() {
    let mut desk = Desk::new("only-if");
    desk.press(&[EVENT, ENTERED]);
    desk.press(&[ONLY_IF, "Lamp", "is lit"]);
    desk.press(&["Entered, step 1: if not", "Show words"]);
    desk.write(Role::TextInput, "Entered, step 1, if not 1", "Too dark.");
    desk.press(&["Entered, step 1: if not", "Cellar door", "Shut"]);
    desk.press(&["Earlier Entered, step 1, if not 2"]);
    desk.press(&[DO, "Cellar door", "Open"]);
    assert_eq!(
        desk.script(),
        "fn half_way_entered(me, who) {\n    if !object(\"Lamp\").is_lit {\n        object(\"Cellar door\").shut();\n        say(\"Too dark.\");\n        return;\n    }\n    object(\"Cellar door\").open();\n}\n"
    );
    desk.press(&["Remove Entered, step 1, if not 1"]);
    desk.choose("Entered, step 1: is", "is not lit");
    assert!(desk.script().contains("if object(\"Lamp\").is_lit {"));
    desk.choose("Entered, step 1: object", "Iron key");
    desk.choose("Entered, step 1: is", "the player has it");
    assert!(
        desk.script()
            .contains("if !object(\"Iron key\").is_carried {\n        say(\"Too dark.\");")
    );
    assert_eq!(desk.steps()[1], "Add Only If Lamp is lit to Half way");
    desk.run("Delete", vec![Edit::Delete(id(KEY))]);
    assert!(desk.sees("Nothing in this level is called \"Iron key\". Choose another."));
}

#[test]
fn a_person_asks_what_is_in_the_pack_and_gives_and_takes_with_clicks() {
    let mut desk = Desk::new("pack");
    desk.press(&[EVENT, ENTERED]);
    desk.press(&[ONLY_IF, "The player carries", "old fuse"]);
    desk.press(&["Entered, step 1: if not", "Spare fuse", "Give"]);
    desk.press(&[DO, "Spare fuse", "Take Away"]);
    assert_eq!(
        desk.script(),
        "fn half_way_entered(me, who) {\n    if !has(\"fuse\") {\n        object(\"Spare fuse\").give();\n        return;\n    }\n    object(\"Spare fuse\").take_away();\n}\n"
    );
    desk.choose("Entered, step 1: is", "the player has 3 or more");
    assert!(desk.script().contains("if count_of(\"fuse\") < 3 {"));
    desk.choose("Entered, step 1: is", "the player has fewer than 2");
    assert!(desk.script().contains("if count_of(\"fuse\") >= 2 {"));
    desk.choose("Entered, step 1: object", "Lamp");
    assert!(desk.script().contains("if object(\"Lamp\").is_lit {"));
    desk.undo();
    assert!(!desk.sees("There is no items/fuse.item.json"));
    desk.undo();
    desk.undo();
    std::fs::remove_file(desk.folder.file("items/fuse.item.json")).unwrap();
    desk.reads_the_files_again();
    assert!(desk.sees("There is no items/fuse.item.json in this project."));
    std::fs::write(desk.folder.file("items/fuse.item.json"), "{").unwrap();
    desk.reads_the_files_again();
    assert!(desk.sees("items/fuse.item.json is not read"));
    assert!(desk.script().contains("if !has(\"fuse\") {"));
}

#[test]
fn a_person_asks_whether_something_happened_before() {
    let mut desk = Desk::new("before");
    desk.press(&[EVENT, ENTERED]);
    desk.press(&[DO, "Bang", "Play"]);
    desk.select(DOOR);
    desk.press(&[EVENT, "Opened: it started to open"]);
    desk.press(&[ONLY_IF, "Something happened before", "Half way: Entered"]);
    let script = desk.script();
    assert!(script.contains("set(\"Half way: entered\", true);\n    object(\"Bang\").play();"));
    assert!(script.contains("if !get(\"Half way: entered\", false) {\n        return;"));
    desk.choose("Opened, step 1: is", "did not happen before");
    assert!(
        desk.script()
            .contains("if get(\"Half way: entered\", false) {")
    );
    desk.undo();
    desk.undo();
    assert!(!desk.script().contains("set("));
    let itself = "This itself, so not the first time";
    desk.press(&[ONLY_IF, "Something happened before", itself]);
    assert!(
        desk.script()
            .contains("set(\"Cellar door: opened\", true);\n        return;")
    );
}

#[test]
fn a_step_is_given_its_object_by_a_click_where_the_object_is() {
    let mut desk = Desk::new("pointing");
    desk.press(&[EVENT, ENTERED]);
    desk.press(&[DO, "Click it in the view"]);
    assert!(desk.sees("Click the thing you mean"));
    desk.click(Role::TreeItem, "Lamp");
    assert!(!desk.sees("Click the thing you mean"));
    let selected = desk.window.state().selected().cloned();
    assert_eq!(selected, Some(Target::Object(id(TRIGGER))));
    assert!(desk.script().contains("object(\"Lamp\").light();"));
    desk.press(&["Entered, step 1: point at it"]);
    desk.click(Role::TreeItem, "Cellar door");
    assert!(desk.script().contains("object(\"Cellar door\").open();"));
    assert_eq!(desk.steps().len(), 3);
    desk.press(&[ONLY_IF, "Click it in the view"]);
    desk.window.key_press(Key::Escape);
    desk.window.run_steps(4);
    assert!(!desk.sees("Click the thing you mean"));
    assert_eq!(desk.steps().len(), 3);
}

#[test]
fn a_thing_that_does_nothing_is_told_and_the_next_click_counts() {
    let mut desk = Desk::new("pointing-wrong");
    let start = Object::new(id("start-aaaa"), "start", [Hundredths::ZERO; 3]);
    desk.run("Start", vec![Edit::Create(start)]);
    desk.press(&[EVENT, ENTERED]);
    desk.press(&[DO, "Click it in the view"]);
    desk.click(Role::TreeItem, "start-aaaa");
    assert!(desk.sees("is a Start and does nothing"));
    desk.click(Role::TreeItem, "Bang");
    assert!(desk.script().contains("object(\"Bang\").play();"));
}

#[test]
fn the_script_is_written_in_its_panel_and_undone_with_the_rest() {
    let mut desk = Desk::with_the_goal("script");
    let line = Line::new("left", "by_hand", false).unwrap();
    let mut lines = desk.lines(TRIGGER);
    lines.push(line);
    desk.run("Line", vec![Edit::Change(id(TRIGGER), Field::On(lines))]);
    desk.window.state_mut().open(Panel::Script);
    desk.window.run_steps(4);
    assert!(desk.sees("No mistakes") || desk.sees("by_hand"));
    let steps = desk.steps().len();
    let text =
        "fn by_hand(me, who) {\n    if who.is_player {\n        me.switch_off();\n    }\n}\n";
    desk.write(Role::MultilineTextInput, "Script", text);
    assert_ne!(desk.script(), text);
    desk.window.run_steps(80);
    assert_eq!(desk.script(), text);
    assert_eq!(desk.steps().len(), steps + 1);
    assert!(desk.sees("by_hand is written as text in levels/room.rhai, line 1"));
    desk.undo();
    assert!(desk.script().contains("half_way_entered"));
    desk.undo();
    assert_eq!(desk.lines(TRIGGER).len(), 1);
}

#[test]
fn a_mistake_in_the_script_panel_has_its_line_and_what_was_written_is_never_lost() {
    let mut desk = Desk::with_the_goal("script-mistake");
    desk.window.state_mut().open(Panel::Script);
    desk.window.run_steps(4);
    let broken = "fn a(me, who) {\n    say(\"a\")\n    say(\"b\");\n}\n";
    desk.write(Role::MultilineTextInput, "Script", broken);
    assert!(
        desk.window
            .query_by_role_and_label(Role::Button, "Line 3")
            .is_some()
    );
    desk.click(Role::TreeItem, "Lamp");
    assert_eq!(desk.script(), broken);
    desk.select(TRIGGER);
    desk.press(&["Open the Script"]);
    assert!(desk.window.state().is_open(Panel::Script));
}
