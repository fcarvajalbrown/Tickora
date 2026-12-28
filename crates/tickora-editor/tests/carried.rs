mod common;

use std::path::Path;

use common::Folder;
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use tickora_core::path::AssetPath;
use tickora_editor::app::EditorApp;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::panel::Panel;
use tickora_link::Shared;
use tickora_project::member_text::with_member;
use tickora_project::{
    Author, Command, Edit, Effect, Field, Gives, Going, Hundredths, Item, Json, Keep, Kinds, Level,
    Mark, Meter, Move, ObjectId, OnScreen, Pair, Show, Then, Value, While, Why,
};

const LEVEL: &str = "levels/room.level.json";
const SCRIPT: &str = "levels/room.rhai";
const RAG: &str = "items/rag.item.json";
const CLOTH: &str = "items/cloth.item.json";
const TORCH: &str = "items/torch.item.json";
const FEAR: &str = "meters/fear.meter.json";
const PROJECT: &str = r#"{
  "format": "tickora-project 0",
  "name": "Room",
  "first_level": "levels/room.level.json"
}
"#;
const ROOM: &str = r#"{"format": "tickora-level 0", "name": "Room", "objects": [
  {"id": "item-aaaa", "kind": "item", "name": "On the floor", "at": [0, 0, 0], "set": {"item": "rag"}}
]}"#;
const GIVES_A_RAG: &str = "fn found(me, who) {\n    give(\"rag\", 1);\n}\n";
const OLD_RAG: &str = "{\n    \"format\": \"tickora-item 0\",\n    \"mine\": { \"keep\": [1, 2] },\n    \"label\": \"rag\",\n    \"model\": \"meshes/flask.glb\"\n}\n";

struct Desk {
    folder: Folder,
    window: Harness<'static, EditorApp>,
}

fn whole(value: i16) -> Hundredths {
    Hundredths::whole(value)
}

fn torch() -> String {
    let mut torch = Item::new("torch", "meshes/flask.glb");
    torch.made_from = vec![Pair::new(["rag", "stick"], &["stick"]).unwrap()];
    torch.write()
}

fn folder(name: &str, files: &[(&str, &str)]) -> Folder {
    let folder = Folder::new(name);
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/starter/assets");
    for (from, to) in [
        ("meshes/flask.glb", "meshes/flask.glb"),
        ("meshes/chest.glb", "meshes/chest.glb"),
        ("audio/lamp.wav", "audio/lamp.wav"),
    ] {
        let to = folder.file("assets").join(to);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(assets.join(from), to).unwrap();
    }
    for (file, text) in [("tickora.json", PROJECT), (LEVEL, ROOM)]
        .iter()
        .chain(files)
    {
        let path = folder.file(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    folder
}

impl Desk {
    fn new(name: &str, files: &[(&str, &str)]) -> Desk {
        let folder = folder(name, files);
        let project = OpenProject::open(folder.path()).unwrap();
        let mut window = Harness::builder()
            .with_size(vec2(1920.0, 2600.0))
            .with_accessibility_check(false)
            .build_eframe(|creation| {
                let app = EditorApp::new(&creation.egui_ctx, LayoutFile::none());
                app.with_project(Some(project))
            });
        window.run_steps(4);
        Desk { folder, window }
    }

    fn with_panel(name: &str, files: &[(&str, &str)], panel: Panel) -> Desk {
        let mut desk = Desk::new(name, files);
        desk.window.get_by_label("Window").click();
        desk.window.run_steps(4);
        desk.click(Role::CheckBox, panel.name());
        assert!(desk.window.state().is_open(panel));
        desk
    }

    fn click(&mut self, role: Role, label: &str) {
        self.window.get_by_role_and_label(role, label).click();
        self.window.run_steps(4);
    }

    fn write(&mut self, role: Role, label: &str, text: &str) {
        self.click(role, label);
        self.window.key_press_modifiers(Modifiers::COMMAND, Key::A);
        self.window.event(Event::Text(text.to_string()));
        self.window.run_steps(2);
    }

    fn press(&mut self, modifiers: Modifiers, key: Key) {
        self.window.key_press_modifiers(modifiers, key);
        self.window.run_steps(4);
    }

    fn enter(&mut self, role: Role, label: &str, text: &str) {
        self.write(role, label, text);
        self.press(Modifiers::NONE, Key::Enter);
    }

    fn pick(&mut self, list: &str, choice: &str) {
        self.click(Role::ComboBox, list);
        self.window.get_by_label(choice).click();
        self.window.run_steps(4);
    }

    fn undo(&mut self) {
        self.press(Modifiers::COMMAND, Key::Z);
    }

    fn redo(&mut self) {
        self.press(Modifiers::COMMAND, Key::Y);
    }

    fn save(&mut self) {
        self.press(Modifiers::COMMAND, Key::S);
        let project = self.project();
        assert!(!project.has_unsaved_changes(), "{:?}", self.steps());
    }

    fn project(&self) -> &OpenProject {
        self.window.state().project().unwrap()
    }

    fn steps(&self) -> Vec<String> {
        let done = self.project().project().done();
        done.map(|step| step.name().to_string()).collect()
    }

    fn text(&self, file: &str) -> Option<String> {
        let project = self.project().project();
        let file = AssetPath::new(file).unwrap();
        let text = project.text(&file).or_else(|| project.script(&file));
        text.map(str::to_string)
    }

    fn on_disk(&self, file: &str) -> Option<String> {
        std::fs::read_to_string(self.folder.file(file)).ok()
    }

    fn placed(&self) -> Value {
        let project = self.project();
        let mut objects = project.level().unwrap().objects();
        let kinds = project.project().kinds();
        let object = objects.find(|object| object.kind() == "item").unwrap();
        object.get(kinds, "item").unwrap().clone()
    }

    fn warns(&self, words: &str) -> bool {
        self.project().warnings().any(|it| it.contains(words))
    }

    fn agent_sets(&mut self, file: &str, member: &str, value: Json) {
        let text = with_member(&self.text(file).unwrap(), member, &value).unwrap();
        let file = AssetPath::new(file).unwrap();
        let commands = vec![Command::new(&file, Edit::Text(Some(text)))];
        let project = self.window.state_mut().project_mut().unwrap();
        project.run(Author::Agent, "By an agent", commands).unwrap();
    }

    fn all_back_and_again(&mut self, file: &str, first: &str) {
        let last = self.text(file).unwrap();
        let steps = self.steps().len();
        for _ in 0..steps {
            self.undo();
        }
        assert!(self.steps().is_empty(), "{:?}", self.steps());
        assert_eq!(self.text(file).as_deref(), Some(first));
        for _ in 0..steps {
            self.redo();
        }
        assert_eq!(self.steps().len(), steps);
        assert_eq!(self.text(file).unwrap(), last);
    }
}

#[test]
fn a_new_item_and_a_new_meter_are_made_undone_and_saved() {
    let mut desk = Desk::with_panel("carried-new", &[], Panel::Item);
    desk.click(Role::Button, "New");
    desk.write(Role::TextInput, "Name of the item", "Wet Cloth");
    desk.window.get_by_label("Choose a model");
    desk.pick("Model of the New Item", "meshes/flask.glb");
    desk.click(Role::Button, "Create");
    let file = "items/wet_cloth.item.json";
    let made = Item::new("Wet Cloth", "meshes/flask.glb").write();
    assert_eq!(desk.text(file).as_deref(), Some(made.as_str()));
    assert_eq!(desk.steps(), ["New item wet_cloth"]);
    desk.undo();
    assert_eq!(desk.text(file), None);
    desk.redo();

    desk.click(Role::Button, "New");
    desk.write(Role::TextInput, "Name of the item", "wet cloth");
    desk.pick("Model of the New Item", "meshes/chest.glb");
    desk.click(Role::Button, "Create");
    desk.window.get_by_label_contains("is already there");
    assert_eq!(desk.text(file).as_deref(), Some(made.as_str()));

    desk.window.get_by_label("Window").click();
    desk.window.run_steps(4);
    desk.click(Role::CheckBox, Panel::Meter.name());
    desk.click(Role::Button, "New");
    desk.enter(Role::TextInput, "Name of the meter", "Fear");
    assert_eq!(desk.text(FEAR), Some(Meter::new("Fear").write()));
    assert_eq!(desk.steps(), ["New item wet_cloth", "New meter fear"]);
    assert_eq!(desk.on_disk(file), None);
    desk.save();
    assert_eq!(desk.on_disk(file), Some(made));
    assert_eq!(desk.on_disk(FEAR), desk.text(FEAR));
}

#[test]
fn every_value_of_an_item_is_changed_in_the_panel() {
    let stick = Item::new("stick", "meshes/flask.glb").write();
    let fear = Meter::new("Fear").write();
    let air = Meter::new("Air").write();
    let files = [
        (RAG, OLD_RAG),
        (CLOTH, stick.as_str()),
        ("items/stick.item.json", stick.as_str()),
        (FEAR, fear.as_str()),
        ("meters/air.meter.json", air.as_str()),
    ];
    let mut desk = Desk::with_panel("carried-item", &files, Panel::Item);
    desk.pick("File of the item", "rag");
    desk.enter(Role::TextInput, "Name", "old rag");
    desk.write(Role::MultilineTextInput, "Text", "Dry.");
    desk.press(Modifiers::NONE, Key::Enter);
    desk.window.event(Event::Text("Torn.".to_string()));
    desk.window.run_steps(2);
    desk.press(Modifiers::NONE, Key::Tab);
    desk.pick("Model", "meshes/chest.glb");
    desk.enter(Role::SpinButton, "Most in One Place", "6");
    desk.click(Role::CheckBox, "Can Be Dropped");
    desk.enter(Role::TextInput, "Run", "wipe");
    desk.pick("Sound", "audio/lamp.wav");
    desk.enter(Role::SpinButton, "Loudness", "12.5");
    desk.click(Role::Button, "Add Change");
    desk.pick("Meter", "fear");
    desk.enter(Role::SpinButton, "By", "-20");
    desk.click(Role::Button, "Add Pair");
    desk.pick("First", "stick");
    desk.pick("Second", "cloth");
    desk.click(Role::CheckBox, "Keep Second");
    desk.enter(Role::TextInput, "Run When Made", "torn");

    let text = desk.text(RAG).unwrap();
    assert!(text.contains("\"mine\": { \"keep\": [1, 2] }"), "{text}");
    let item = Item::read(text.as_bytes()).unwrap();
    assert_eq!(item.label, "old rag");
    assert_eq!(item.text, "Dry.\nTorn.");
    assert_eq!(item.model, "meshes/chest.glb");
    assert_eq!((item.at_most, item.can_drop), (6, false));
    assert_eq!((item.run.as_str(), item.on_made.as_str()), ("wipe", "torn"));
    assert_eq!(item.sound, "audio/lamp.wav");
    assert_eq!(item.loudness, Hundredths::new(1250).unwrap());
    let fear = Gives {
        meter: "fear".to_string(),
        by: whole(-20),
    };
    assert_eq!(item.gives, [fear]);
    let pair = Pair::new(["stick", "cloth"], &["cloth"]).unwrap();
    assert_eq!(item.made_from, [pair]);
    desk.all_back_and_again(RAG, OLD_RAG);

    desk.click(Role::Button, "Remove Pair 1");
    desk.window.get_by_label_contains("nothing under");
    assert_eq!(desk.text(RAG).unwrap(), text);
    desk.click(Role::Button, "Reset Run When Made");
    desk.click(Role::Button, "Remove Pair 1");
    desk.click(Role::Button, "Remove Change 1");
    let item = Item::read(desk.text(RAG).unwrap().as_bytes()).unwrap();
    assert!(item.made_from.is_empty() && item.gives.is_empty());
    desk.save();
    assert_eq!(desk.on_disk(RAG), desk.text(RAG));
}

#[test]
fn every_value_of_a_meter_is_changed_in_the_panel() {
    let first = Meter::new("Fear").write();
    let mut desk = Desk::with_panel("carried-meter", &[(FEAR, first.as_str())], Panel::Meter);
    desk.pick("File of the meter", "fear");
    desk.enter(Role::TextInput, "Name", "Dread");
    desk.enter(Role::SpinButton, "Lowest", "-10");
    desk.enter(Role::SpinButton, "Highest", "50");
    desk.enter(Role::SpinButton, "Starts At", "5");
    desk.pick("On Screen", "When It Moves");
    desk.click(Role::CheckBox, "Is the Lamp");
    desk.click(Role::Button, "Add Move");
    desk.pick("While", "Creature Near");
    desk.enter(Role::SpinButton, "Within", "300");
    desk.enter(Role::SpinButton, "By", "0.5");
    desk.click(Role::Button, "Add Mark");
    let asks = "Name of a function";
    desk.write(Role::TextInput, asks, "too dark");
    desk.click(Role::Button, "Add It");
    desk.enter(Role::SpinButton, "At", "40");
    desk.pick("Going", "Down");
    desk.click(Role::CheckBox, "Only Once");
    desk.pick("Then", "Ends");
    desk.enter(Role::TextInput, "Ending", "You ran.");
    desk.click(Role::Button, "Add Effect");
    desk.pick("Effect", "Sound");
    desk.enter(Role::SpinButton, "Nothing At", "20");
    desk.enter(Role::SpinButton, "Full At", "45");
    desk.enter(Role::SpinButton, "Strength", "80");

    let meter = Meter::read(desk.text(FEAR).unwrap().as_bytes()).unwrap();
    assert_eq!(meter.label, "Dread");
    let ends = [meter.from, meter.to, meter.starts_at];
    assert_eq!(ends, [whole(-10), whole(50), whole(5)]);
    assert_eq!(meter.on_screen, OnScreen::WhenItMoves);
    assert!(meter.is_the_lamp);
    let near = Move {
        when: While::CreatureNear,
        within: whole(300),
        by: Hundredths::new(50).unwrap(),
    };
    assert_eq!(meter.moves, [near]);
    let mark = Mark {
        at: whole(40),
        going: Going::Down,
        then: Then::Ends("You ran.".to_string()),
        once: true,
    };
    assert_eq!(meter.marks, [mark]);
    let heard = Show {
        effect: Effect::Sound,
        file: "audio/lamp.wav".to_string(),
        from: whole(20),
        to: whole(45),
        strength: whole(80),
    };
    assert_eq!(meter.shows, [heard]);
    desk.all_back_and_again(FEAR, &first);

    let before = desk.text(FEAR);
    desk.enter(Role::SpinButton, "Lowest", "60");
    desk.window.get_by_label_contains("Not changed");
    assert_eq!(desk.text(FEAR), before);
}

#[test]
fn a_new_name_is_followed_on_the_disk_too_and_taken_back() {
    let torch = torch();
    let files = [
        (RAG, OLD_RAG),
        (TORCH, torch.as_str()),
        (SCRIPT, GIVES_A_RAG),
    ];
    let mut desk = Desk::with_panel("carried-rename", &files, Panel::Item);
    desk.pick("File of the item", "rag");
    desk.click(Role::Button, "Rename");
    desk.write(Role::TextInput, "New name of the item", "torch");
    desk.click(Role::Button, "Rename It");
    desk.window.get_by_label_contains("is already there");
    assert!(desk.steps().is_empty());

    desk.click(Role::Button, "Rename");
    desk.write(Role::TextInput, "New name of the item", "cloth");
    desk.click(Role::Button, "Rename It");
    assert_eq!(desk.steps(), ["Rename rag to cloth"]);
    let script = GIVES_A_RAG.replace("rag", "cloth");
    let check = |desk: &Desk, is_new: bool| {
        let (here, gone) = if is_new { (CLOTH, RAG) } else { (RAG, CLOTH) };
        let name = if is_new { "cloth" } else { "rag" };
        assert_eq!(desk.text(here).as_deref(), Some(OLD_RAG));
        assert_eq!(desk.text(gone), None);
        assert_eq!(desk.placed(), Value::Text(name.to_string()));
        let torch = Item::read(desk.text(TORCH).unwrap().as_bytes()).unwrap();
        let pair = Pair::new([name, "stick"], &["stick"]).unwrap();
        assert_eq!(torch.made_from, [pair]);
        let wanted = if is_new { script.as_str() } else { GIVES_A_RAG };
        assert_eq!(desk.text(SCRIPT).as_deref(), Some(wanted));
    };
    let check_disk = |desk: &Desk, is_new: bool| {
        assert_eq!(desk.on_disk(CLOTH).is_some(), is_new);
        assert_eq!(desk.on_disk(RAG).is_some(), !is_new);
    };
    check(&desk, true);
    desk.undo();
    check(&desk, false);
    desk.redo();
    check(&desk, true);
    check_disk(&desk, false);
    for is_new in [true, false, true] {
        check(&desk, is_new);
        desk.save();
        check_disk(&desk, is_new);
        if is_new && desk.project().project().undone().len() == 0 {
            desk.undo();
        } else {
            desk.redo();
        }
    }
}

#[test]
fn a_name_that_cannot_be_followed_is_told() {
    let script = "fn found(me, who) {\n    let what = \"rag\";\n    give(what, 1);\n}\n";
    let files = [(RAG, OLD_RAG), (SCRIPT, script)];
    let mut desk = Desk::with_panel("carried-told", &files, Panel::Item);
    desk.pick("File of the item", "rag");
    desk.click(Role::Button, "Rename");
    desk.enter(Role::TextInput, "New name of the item", "cloth");
    assert_eq!(desk.text(SCRIPT).as_deref(), Some(script));
    let told = "rag may still be named in levels/room.rhai";
    desk.window.get_by_label_contains(told);
}

#[test]
fn deleting_asks_first_keeps_a_copy_and_can_be_taken_back_after_saving() {
    let torch = torch();
    let files = [(RAG, OLD_RAG), (TORCH, torch.as_str())];
    let mut desk = Desk::with_panel("carried-delete", &files, Panel::Item);
    desk.window.state_mut().keep_backups();
    desk.pick("File of the item", "rag");
    desk.enter(Role::TextInput, "Name", "not saved yet");
    let mine = desk.text(RAG).unwrap();
    desk.click(Role::Button, "Delete");
    let named = format!("It is named in {TORCH}, {LEVEL}");
    desk.window.get_by_label(&named);
    desk.click(Role::Button, "Cancel");
    assert_eq!(desk.text(RAG), Some(mine.clone()));
    desk.click(Role::Button, "Delete");
    desk.click(Role::Button, "Delete It");
    assert_eq!(desk.text(RAG), None);
    assert_eq!(desk.steps(), ["Set Name of rag", "Delete item rag"]);
    assert!(desk.warns("made from \"rag\""));
    let all = desk.project().backups().unwrap().all().unwrap();
    let kept = all.iter().any(|backup| {
        let files = backup.read_files().unwrap();
        let mut files = files.iter();
        files.any(|(file, bytes)| file.as_str() == RAG && bytes == mine.as_bytes())
    });
    assert!(kept, "no copy of what was deleted");
    assert!(all.iter().any(|backup| backup.why() == Why::Removed));
    assert!(all.iter().all(|backup| backup.why() != Why::Taken));

    desk.save();
    assert_eq!(desk.on_disk(RAG), None);
    desk.undo();
    assert_eq!(desk.text(RAG), Some(mine.clone()));
    desk.save();
    assert_eq!(desk.on_disk(RAG), Some(mine));
    desk.redo();
    desk.save();
    assert_eq!(desk.on_disk(RAG), None);
}

#[test]
fn what_an_agent_changes_at_the_same_time_is_never_written_over() {
    let files = [(RAG, OLD_RAG)];
    let mut desk = Desk::with_panel("carried-agent", &files, Panel::Item);
    desk.pick("File of the item", "rag");
    let theirs = Json::Text("theirs".to_string());
    desk.write(Role::TextInput, "Name", "mine");
    desk.agent_sets(RAG, "label", theirs);
    desk.press(Modifiers::NONE, Key::Enter);
    desk.window.get_by_label_contains("You wrote \"mine\"");
    let label = |desk: &Desk| {
        let text = desk.text(RAG).unwrap();
        Item::read(text.as_bytes()).unwrap().label
    };
    assert_eq!(label(&desk), "theirs");
    assert_eq!(desk.steps(), ["By an agent"]);

    desk.write(Role::TextInput, "Name", "mine");
    desk.agent_sets(RAG, "at_most", Json::Number("4".to_string()));
    desk.press(Modifiers::NONE, Key::Enter);
    assert_eq!(label(&desk), "mine");
    let item = Item::read(desk.text(RAG).unwrap().as_bytes()).unwrap();
    assert_eq!(item.at_most, 4);
}

#[test]
fn what_another_program_changes_at_the_same_time_is_asked_about() {
    let files = [(RAG, OLD_RAG)];
    let mut desk = Desk::with_panel("carried-outside", &files, Panel::Item);
    desk.pick("File of the item", "rag");
    desk.enter(Role::TextInput, "Name", "mine");
    let mine = desk.text(RAG).unwrap();
    let theirs = OLD_RAG.replace("\"label\": \"rag\"", "\"label\": \"theirs\"");
    std::fs::write(desk.folder.file(RAG), &theirs).unwrap();
    desk.window.run_steps(12);
    desk.click(Role::Button, "Take the Other");
    assert_eq!(desk.text(RAG), Some(theirs.clone()));
    desk.undo();
    assert_eq!(desk.text(RAG), Some(mine));
    assert_eq!(desk.on_disk(RAG), Some(theirs));
}

#[test]
fn a_broken_file_is_told_and_mended_and_the_others_work() {
    let wrong = OLD_RAG.replace("\"label\"", "\"at_most\": 0,\n    \"label\"");
    let files = [
        ("items/broken.item.json", "{\n  \"label\": oh\n}\n"),
        (RAG, wrong.as_str()),
        (FEAR, "[]"),
    ];
    let mut desk = Desk::with_panel("carried-broken", &files, Panel::Item);
    assert!(desk.warns("items/broken.item.json is not read"));
    assert!(desk.warns("meters/fear.meter.json is not read"));
    desk.pick("File of the item", "broken");
    desk.window.get_by_label_contains("Line 2:");
    desk.pick("File of the item", "rag");
    desk.window.get_by_label_contains("from 1 to 99");
    desk.enter(Role::TextInput, "Name", "still broken");
    desk.enter(Role::SpinButton, "Most in One Place", "3");
    assert!(!desk.warns("items/rag.item.json is not read"));
    let item = Item::read(desk.text(RAG).unwrap().as_bytes()).unwrap();
    assert_eq!((item.label.as_str(), item.at_most), ("still broken", 3));
    desk.save();
}

#[test]
fn a_click_on_an_item_among_the_files_opens_its_panel() {
    let files = [(RAG, OLD_RAG)];
    let mut desk = Desk::new("carried-browser", &files);
    desk.window.state_mut().browser_mut().go_to("items");
    desk.window.run_steps(4);
    desk.click(Role::Button, "rag");
    assert!(desk.window.state().is_open(Panel::Item));
    desk.enter(Role::TextInput, "Name", "soft rag");
    assert_eq!(desk.steps(), ["Set Name of rag"]);
}

const ATTIC: &str = "levels/attic.level.json";
const OLD: &str = "levels/old.level.json";
const WITH_A_DOOR: &str = r#"{"format": "tickora-level 0", "name": "Room", "objects": [
  {"id": "item-aaaa", "kind": "item", "at": [0, 0, 0], "set": {"item": "rag"}},
  {"id": "arrival-a", "kind": "arrival", "name": "Door", "at": [0, 0, 0]}
]}"#;
const DOWN: &str = r#"{"format": "tickora-level 0", "name": "Attic", "objects": [
  {"id": "exit-a", "kind": "exit", "at": [0, 0, 0], "set": {"leads_to": "levels/room.level.json", "arrives_at": "Door"}}
]}"#;
const LETTERS: &str = r##"{"format": "tickora-level 0", "name": "Old", "objects": [
  {"id": "tiles-a", "kind": "tiles", "at": [0, 0, 0], "set": {"rows": ["#S#"]}},
  {"id": "item-b", "kind": "item", "at": [0, 0, 0], "set": {"item": "rag"}},
  {"id": "exit-b", "kind": "exit", "at": [0, 0, 0], "set": {"leads_to": "levels/room.level.json", "arrives_at": "Door"}}
]}"##;

fn arrives_at(level: &Level) -> String {
    let kinds = Kinds::engine();
    let exit = level.objects().find(|object| object.kind() == "exit");
    match exit.unwrap().get(&kinds, "arrives_at") {
        Some(Value::Text(text)) => text.clone(),
        other => panic!("{other:?}"),
    }
}

impl Desk {
    fn work_on(&mut self) -> &mut OpenProject {
        self.window.state_mut().project_mut().unwrap()
    }

    fn renames(&mut self, from: &str, to: &str) {
        self.pick("File of the item", from);
        self.click(Role::Button, "Rename");
        self.write(Role::TextInput, "New name of the item", to);
        self.click(Role::Button, "Rename It");
    }

    fn names_the_arrival(&mut self, name: &str) {
        let edit = Edit::Change(
            ObjectId::new("arrival-a").unwrap(),
            Field::Name(name.to_string()),
        );
        let command = Command::new(&AssetPath::new(LEVEL).unwrap(), edit);
        let ran = self.work_on().run(Author::Person, "Name", vec![command]);
        assert!(ran.unwrap().is_some());
        self.window.run_steps(2);
    }

    fn arrives(&self, file: &str) -> String {
        let project = self.project().project();
        arrives_at(project.level(&AssetPath::new(file).unwrap()).unwrap())
    }

    fn arrives_on_disk(&self, file: &str) -> String {
        let text = self.on_disk(file).unwrap();
        arrives_at(&Level::read(&Kinds::engine(), text.as_bytes()).unwrap())
    }
}

#[test]
fn a_new_name_leaves_an_old_map_of_letters_byte_for_byte_and_says_so() {
    let files = [
        (RAG, OLD_RAG),
        (LEVEL, WITH_A_DOOR),
        (ATTIC, DOWN),
        (OLD, LETTERS),
    ];
    let mut desk = Desk::with_panel("carried-letters", &files, Panel::Item);
    desk.renames("rag", "cloth");
    let told = format!("rag may still be named in {OLD}");
    desk.window.get_by_label_contains(&told);
    assert_eq!(desk.placed(), Value::Text("cloth".to_string()));
    assert!(desk.warns("names the item \"rag\""));
    desk.names_the_arrival("Landing");
    assert_eq!(desk.arrives(ATTIC), "Landing");
    assert_eq!(desk.arrives(OLD), "Door");
    assert!(desk.warns("arrives at \"Door\""));
    desk.save();
    assert_eq!(desk.on_disk(OLD).as_deref(), Some(LETTERS));
    assert_eq!(desk.arrives_on_disk(ATTIC), "Landing");
    assert_eq!(desk.on_disk(RAG), None);
    desk.undo();
    desk.undo();
    desk.save();
    assert_eq!(desk.on_disk(OLD).as_deref(), Some(LETTERS));
    assert_eq!(desk.on_disk(RAG).as_deref(), Some(OLD_RAG));
    assert_eq!(desk.on_disk(CLOTH), None);
}

#[test]
fn a_new_name_of_an_arrival_is_saved_and_taken_back_in_every_level() {
    let files = [(LEVEL, WITH_A_DOOR), (ATTIC, DOWN)];
    let mut desk = Desk::new("carried-arrival", &files);
    desk.names_the_arrival("Landing");
    assert_eq!(desk.steps(), ["Name"]);
    assert_eq!(desk.arrives_on_disk(ATTIC), "Door");
    desk.save();
    assert_eq!(desk.arrives_on_disk(ATTIC), "Landing");
    assert!(desk.on_disk(LEVEL).unwrap().contains("Landing"));
    desk.undo();
    desk.save();
    assert_eq!(desk.arrives_on_disk(ATTIC), "Door");
    assert!(!desk.on_disk(LEVEL).unwrap().contains("Landing"));
    desk.redo();
    desk.save();
    assert_eq!(desk.arrives_on_disk(ATTIC), "Landing");
}

#[test]
fn new_names_that_were_undone_come_back_after_an_agent_or_another_program() {
    let torch = torch();
    let files = [
        (RAG, OLD_RAG),
        (TORCH, torch.as_str()),
        (SCRIPT, GIVES_A_RAG),
        (LEVEL, WITH_A_DOOR),
        (ATTIC, DOWN),
    ];
    for by_agent in [false, true] {
        let name = format!("carried-undone-{by_agent}");
        let mut desk = Desk::with_panel(&name, &files, Panel::Item);
        desk.window.state_mut().keep_backups();
        desk.renames("rag", "cloth");
        desk.names_the_arrival("Landing");
        let all = [CLOTH, TORCH, SCRIPT];
        let held = all.map(|file| desk.text(file).unwrap());
        desk.undo();
        desk.undo();
        assert_eq!(desk.text(CLOTH), None);

        if by_agent {
            let edit = Edit::NameLevel("Loft".to_string());
            let commands = vec![Command::new(&AssetPath::new(ATTIC).unwrap(), edit)];
            let ran = Shared::run(desk.work_on(), Author::Agent, "By an agent", commands);
            assert_eq!(ran, Ok(true));
        } else {
            let loft = DOWN.replace("Attic", "Loft");
            std::fs::write(desk.folder.file(ATTIC), loft).unwrap();
            desk.window.run_steps(16);
        }
        assert_eq!(desk.project().project().undone().len(), 0);
        let kept = desk.project().backups().unwrap().all().unwrap();
        let removed = kept.iter().filter(|it| it.why() == Why::Removed);
        assert_eq!(removed.count(), 1);
        let mut kept = kept.into_iter().filter(|it| it.why() == Why::Taken);
        let backup = kept.next().unwrap();
        assert!(kept.next().is_none());

        assert_eq!(desk.work_on().bring_back(&backup, Keep::Mine), Ok(true));
        assert_eq!(all.map(|file| desk.text(file).unwrap()), held);
        assert_eq!(desk.placed(), Value::Text("cloth".to_string()));
        assert_eq!(desk.arrives(ATTIC), "Landing");
        desk.undo();
        assert_eq!(desk.text(CLOTH), None);
        assert_eq!(desk.arrives(ATTIC), "Door");
    }
}

#[test]
fn no_half_of_a_new_name_reaches_the_disk_when_another_program_wrote_one_of_its_files() {
    let torch = torch();
    let files = [
        (RAG, OLD_RAG),
        (TORCH, torch.as_str()),
        (SCRIPT, GIVES_A_RAG),
        (LEVEL, WITH_A_DOOR),
    ];
    let theirs = "fn found(me, who) {\n}\n";
    for written in [RAG, SCRIPT] {
        let name = format!("carried-half-{}", written == RAG);
        let mut desk = Desk::with_panel(&name, &files, Panel::Item);
        desk.renames("rag", "cloth");
        std::fs::write(desk.folder.file(written), theirs).unwrap();
        let refused = desk.work_on().save().unwrap_err();
        assert!(refused.contains("another program changed"), "{refused}");
        assert_eq!(desk.on_disk(CLOTH), None);
        for (file, text) in files {
            let wanted = if file == written { theirs } else { text };
            assert_eq!(desk.on_disk(file).as_deref(), Some(wanted), "{file}");
        }
    }
}

#[test]
fn a_new_name_that_cannot_be_written_whole_loses_nothing_and_the_next_save_finishes_it() {
    let torch = torch();
    let files = [
        (RAG, OLD_RAG),
        (TORCH, torch.as_str()),
        (SCRIPT, GIVES_A_RAG),
        (LEVEL, WITH_A_DOOR),
    ];
    let mut desk = Desk::with_panel("carried-blocked", &files, Panel::Item);
    desk.renames("rag", "cloth");
    let wanted = [CLOTH, TORCH, SCRIPT].map(|file| (file, desk.text(file)));
    let in_the_way = desk.folder.file(&format!("{LEVEL}.saving"));
    std::fs::create_dir_all(&in_the_way).unwrap();
    let told = desk.work_on().save().unwrap_err();
    let (reason, saved) = told.split_once("; already saved: ").unwrap();
    assert!(reason.starts_with(&format!("{LEVEL} cannot be written: ")));
    for (file, text) in &wanted {
        assert_eq!(desk.on_disk(file), *text, "{file}");
        assert!(saved.contains(file), "{told}");
    }
    assert_eq!(desk.on_disk(RAG).as_deref(), Some(OLD_RAG));
    assert_eq!(desk.on_disk(LEVEL).as_deref(), Some(WITH_A_DOOR));
    let project = desk.project();
    for file in [RAG, LEVEL] {
        assert!(project.is_unsaved(&AssetPath::new(file).unwrap()), "{file}");
    }

    std::fs::remove_dir(&in_the_way).unwrap();
    desk.save();
    assert_eq!(desk.on_disk(RAG), None);
    for (file, text) in wanted {
        assert_eq!(desk.on_disk(file), text);
    }
    assert!(desk.on_disk(LEVEL).unwrap().contains("\"cloth\""));
}
