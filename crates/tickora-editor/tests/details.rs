#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;

use common::Folder;
use egui::accesskit::Role;
use egui::{Key, Modifiers, PointerButton, ViewportCommand, ViewportEvent, ViewportId, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};
use tickora_core::path::AssetPath;
use tickora_editor::app::EditorApp;
use tickora_editor::fields::Target;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_project::{
    Author, Command, Edit, Field, Hundredths, Line, Object, ObjectId, Value, script_of,
};
use tickora_render::{AdapterChoice, GraphicsDevice};

const LAMP: &str = "point_light-cld4";
const NOTE: &str = "note-aaaa";

struct Desk {
    folder: Folder,
    window: Harness<'static, EditorApp>,
}

impl Desk {
    fn new(name: &str) -> Desk {
        let folder = Folder::new(name);
        cellar::write(folder.path()).unwrap();
        Desk::opened(folder)
    }

    fn opened(folder: Folder) -> Desk {
        Desk::with_layout(folder, LayoutFile::none())
    }

    fn with_layout(folder: Folder, layout: LayoutFile) -> Desk {
        let project = OpenProject::open(folder.path()).unwrap();
        let mut window = Harness::builder()
            .with_size(vec2(1920.0, 1080.0))
            .with_accessibility_check(false)
            .build_eframe(|creation| {
                EditorApp::new(&creation.egui_ctx, layout).with_project(Some(project))
            });
        window.run_steps(4);
        Desk { folder, window }
    }

    fn with_lamp(name: &str) -> Desk {
        let mut desk = Desk::new(name);
        desk.make_tall();
        desk.choose("Cold light");
        desk
    }

    fn make_tall(&mut self) {
        self.window.set_size(vec2(1920.0, 2200.0));
        self.window.run_steps(4);
    }

    fn add_a_note(&mut self) {
        let id = ObjectId::new(NOTE).unwrap();
        let mut note = Object::new(id.clone(), "note", [Hundredths::ZERO; 3]);
        let project = self.window.state_mut().project_mut().unwrap();
        let kinds = project.project().kinds();
        let model = Value::Text("meshes/flask.glb".to_string());
        note.set(kinds, "model", model).unwrap();
        note.set(kinds, "text", Value::Lines(Vec::new())).unwrap();
        let create = Command::new(&project.file().clone(), Edit::Create(note));
        let added = project.run(Author::Person, "Add a note", vec![create]);
        added.unwrap();
        self.window.state_mut().select(Some(Target::Object(id)));
        self.window.run_steps(6);
    }

    fn find<'a>(&'a self, role: Role, label: &'a str) -> Node<'a> {
        self.window.get_by_role_and_label(role, label)
    }

    fn click(&mut self, role: Role, label: &str) {
        self.find(role, label).click();
        self.window.run_steps(4);
    }

    fn choose(&mut self, name: &str) {
        self.click(Role::TreeItem, name);
    }

    fn search_for(&mut self, name: &str) {
        self.write(Role::TextInput, "Search the Outliner", name);
        self.choose(name);
        self.write(Role::TextInput, "Search the Outliner", " ");
    }

    fn write(&mut self, role: Role, label: &str, text: &str) {
        self.click(role, label);
        self.window.key_press_modifiers(Modifiers::COMMAND, Key::A);
        self.window.event(egui::Event::Text(text.to_string()));
        self.window.run_steps(2);
    }

    fn enter(&mut self, role: Role, label: &str, text: &str) {
        self.write(role, label, text);
        self.press(Modifiers::NONE, Key::Enter);
    }

    fn press(&mut self, modifiers: Modifiers, key: Key) {
        self.window.key_press_modifiers(modifiers, key);
        self.window.run_steps(4);
    }

    fn project(&self) -> &OpenProject {
        self.window.state().project().unwrap()
    }

    fn steps(&self) -> Vec<String> {
        let done = self.project().project().done();
        done.map(|step| step.name().to_string()).collect()
    }

    fn object(&self, id: &str) -> &Object {
        let level = self.project().level().unwrap();
        level.object(&ObjectId::new(id).unwrap()).unwrap()
    }

    fn setting(&self, id: &str, name: &str) -> Value {
        let kinds = self.project().project().kinds();
        self.object(id).get(kinds, name).unwrap().clone()
    }

    fn intensity(&self) -> Value {
        self.setting(LAMP, "intensity")
    }

    fn text(&self) -> String {
        self.project().level().unwrap().write()
    }

    fn on_disk(&self) -> String {
        std::fs::read_to_string(self.folder.file(cellar::LEVEL)).unwrap()
    }

    fn pointer(&mut self, at: egui::Pos2, pressed: Option<bool>) {
        self.window.event(match pressed {
            None => egui::Event::PointerMoved(at),
            Some(pressed) => egui::Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        });
        self.window.run_steps(1);
    }

    fn ask_to_close(&mut self) -> bool {
        let input = self.window.input_mut();
        let window = input.viewports.entry(ViewportId::ROOT).or_default();
        window.events.push(ViewportEvent::Close);
        self.window.step();
        let stopped = self.window_said(&ViewportCommand::CancelClose);
        let window = self.window.input_mut().viewports.get_mut(&ViewportId::ROOT);
        window.unwrap().events.clear();
        self.window.run_steps(2);
        !stopped
    }

    fn window_said(&self, command: &ViewportCommand) -> bool {
        let window = &self.window.output().viewport_output[&ViewportId::ROOT];
        window.commands.contains(command)
    }
}

#[test]
fn a_new_strength_for_a_lamp_is_one_step_and_undo_brings_the_old_one_back() {
    let mut desk = Desk::with_lamp("strength");
    let before = desk.text();
    assert_eq!(before, desk.on_disk());
    desk.write(Role::SpinButton, "Intensity", "7.25");
    assert!(
        desk.steps().is_empty(),
        "a step before the text is finished"
    );
    desk.press(Modifiers::NONE, Key::Enter);
    assert_eq!(desk.steps(), ["Set Intensity of Cold light"]);
    let step = desk.project().project().done().next().unwrap();
    assert_eq!(step.by(), Author::Person);
    assert_eq!(step.changes().len(), 1);
    assert_eq!(desk.intensity(), Value::Real(7.25));
    assert_eq!(desk.on_disk(), before);

    desk.press(Modifiers::COMMAND, Key::S);
    let lamp = |text: &str| text[text.find(LAMP).unwrap()..].to_string();
    assert!(lamp(&desk.on_disk()).contains("\"intensity\": 7.25"));
    let changed = desk
        .on_disk()
        .lines()
        .zip(before.lines())
        .filter(|(new, old)| new != old)
        .count();
    assert_eq!(changed, 1);
    assert_eq!(desk.on_disk(), desk.text());

    desk.press(Modifiers::COMMAND, Key::Z);
    assert_eq!(desk.text(), before);
    assert!(desk.steps().is_empty());
    desk.press(Modifiers::COMMAND, Key::Y);
    assert_eq!(desk.intensity(), Value::Real(7.25));
    desk.click(Role::Button, "Undo");
    desk.click(Role::Button, "Save");
    assert_eq!(desk.on_disk(), before);
    desk.press(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z);
    assert_eq!(desk.intensity(), Value::Real(7.25));
}

#[test]
fn undo_belongs_to_the_text_while_it_is_being_written() {
    let mut desk = Desk::with_lamp("writing");
    desk.enter(Role::SpinButton, "Intensity", "5");
    desk.click(Role::SpinButton, "Attenuation Radius");
    desk.press(Modifiers::COMMAND, Key::Z);
    assert_eq!(desk.steps().len(), 1);
    desk.write(Role::TextInput, "Attenuation Radius", "300");
    desk.press(Modifiers::COMMAND, Key::Z);
    assert_eq!(desk.steps().len(), 1);
    assert_eq!(desk.project().project().undone().len(), 0);
    assert_eq!(desk.intensity(), Value::Real(5.0));
    desk.press(Modifiers::NONE, Key::Escape);
    assert_eq!(desk.steps().len(), 1);
    desk.press(Modifiers::COMMAND, Key::Z);
    assert_eq!(desk.intensity(), Value::Real(2.0));
}

#[test]
fn choosing_something_else_keeps_what_was_written_and_escape_drops_it() {
    let mut desk = Desk::with_lamp("elsewhere");
    desk.write(Role::SpinButton, "Intensity", "3,5");
    desk.choose("Bulb");
    assert_eq!(desk.intensity(), Value::Real(3.5));
    assert_eq!(desk.steps(), ["Set Intensity of Cold light"]);
    desk.write(Role::SpinButton, "Scale", "4");
    desk.press(Modifiers::NONE, Key::Escape);
    assert_eq!(desk.steps().len(), 1);
    desk.write(Role::SpinButton, "Scale", "4");
    desk.press(Modifiers::NONE, Key::Tab);
    assert_eq!(desk.steps()[1..], ["Set Scale of Bulb"]);
    desk.write(Role::SpinButton, "Scale", "2");
    let elsewhere = Target::Object(ObjectId::new(LAMP).unwrap());
    desk.window.state_mut().select(Some(elsewhere));
    desk.window.run_steps(6);
    assert_eq!(desk.steps()[2..], ["Set Scale of Bulb"]);
}

#[test]
fn a_value_that_is_refused_changes_nothing_and_says_why() {
    let mut desk = Desk::with_lamp("refused");
    let before = desk.text();
    for (text, reason) in [
        ("bright", "Intensity should be a number"),
        ("-1", "Intensity should be from 0 to 1000000"),
    ] {
        desk.enter(Role::SpinButton, "Intensity", text);
        desk.window.get_by_label_contains(reason);
        assert_eq!(desk.text(), before);
    }
    desk.choose("Bulb");
    desk.enter(Role::SpinButton, "Scale", "big");
    desk.window
        .get_by_label_contains("Scale should be a number");
    assert!(desk.steps().is_empty());
    desk.enter(Role::SpinButton, "Scale", "2");
    assert!(desk.window.query_by_label_contains("Not changed").is_none());
}

#[test]
fn every_type_of_setting_has_a_control_that_works() {
    let mut desk = Desk::with_lamp("types");
    desk.click(Role::CheckBox, "Cast Specular");
    assert_eq!(desk.setting(LAMP, "cast_specular"), Value::Flag(false));
    desk.enter(Role::SpinButton, "Color Green", "0.9");
    assert_eq!(desk.setting(LAMP, "color"), Value::Color([0.5, 0.9, 1.0]));
    desk.enter(Role::SpinButton, "Location Y", "-12.345");
    let [x, y, z] = desk.object(LAMP).at.map(|part| part.to_string());
    assert_eq!(
        [x.as_str(), y.as_str(), z.as_str()],
        ["-150", "-12.35", "60"]
    );
    desk.enter(Role::SpinButton, "Rotation Yaw", "90");
    let turn = desk.object(LAMP).turn.map(|part| part.to_string());
    assert_eq!(turn, ["0", "90", "0"]);
    desk.enter(Role::TextInput, "Folder", "Lights/Cold");
    desk.enter(Role::TextInput, "Name", "Moon");
    assert_eq!(desk.object(LAMP).folder, "Lights/Cold");
    desk.find(Role::TreeItem, "Moon");
    desk.find(Role::TreeItem, "Cold");

    desk.choose("Lamp under the bulb");
    desk.click(Role::Button, "When Something Happens");
    desk.click(Role::ComboBox, "Shadow Resolution");
    desk.window.get_by_label("Low").click();
    desk.window.run_steps(4);
    let sharpness = desk.setting("spot_light-blb3", "shadow_resolution");
    assert_eq!(sharpness, Value::Text("low".to_string()));

    desk.search_for("zone-tls8");
    desk.enter(Role::SpinButton, "Priority", "100");
    assert_eq!(desk.setting("zone-tls8", "priority"), Value::Whole(100));

    desk.add_a_note();
    desk.write(Role::MultilineTextInput, "Text", "Do not");
    desk.press(Modifiers::NONE, Key::Enter);
    desk.window.event(egui::Event::Text("go in.".to_string()));
    desk.window.run_steps(2);
    desk.choose("Bulb");
    let text = ["Do not", "go in."].map(str::to_string);
    assert_eq!(desk.setting(NOTE, "text"), Value::Lines(text.to_vec()));

    desk.choose("Corner of a cellar");
    desk.enter(Role::SpinButton, "Fog Density", "0.25");
    desk.enter(Role::TextInput, "Name", "Cellar");
    let level = desk.project().level().unwrap();
    assert_eq!(level.name, "Cellar");
    assert!(level.write().contains("\"fog_density\": 0.25"));
    assert_eq!(desk.steps().len(), 12);
}

#[test]
fn a_setting_goes_back_to_its_default_and_leaves_the_file() {
    let mut desk = Desk::with_lamp("default");
    let resets = |desk: &Desk| {
        let found = desk.window.query_all_by_role(Role::Button);
        found
            .filter_map(|node| node.accesskit_node().label())
            .filter(|label| label.starts_with("Reset "))
            .collect::<Vec<_>>()
    };
    let changed = ["Reset Attenuation Radius", "Reset Color", "Reset Intensity"];
    assert_eq!(resets(&desk), changed);
    desk.click(Role::Button, "Reset Intensity");
    assert_eq!(desk.intensity(), Value::Real(1.0));
    assert_eq!(desk.object(LAMP).settings().written().count(), 2);
    assert_eq!(resets(&desk), changed[..2]);
    assert_eq!(desk.steps(), ["Reset Intensity of Cold light"]);
}

#[test]
fn dragging_a_number_is_one_step_made_when_the_button_is_released() {
    let mut desk = Desk::with_lamp("dragging");
    let start = desk.find(Role::SpinButton, "Location X").rect().center();
    desk.pointer(start, None);
    desk.pointer(start, Some(true));
    let mut drawn = Vec::new();
    for moved in [10.0, 20.0, 40.0] {
        desk.pointer(start + vec2(moved, 0.0), None);
        let level = desk.project().source().unwrap().level;
        let lamp = level.object(&ObjectId::new(LAMP).unwrap()).unwrap();
        drawn.push(lamp.at[0].to_f64());
    }
    assert!(desk.steps().is_empty(), "a step before the end of the drag");
    assert_eq!(desk.object(LAMP).at[0].to_f64(), -150.0);
    assert_eq!(drawn[2], -110.0, "{drawn:?}");
    assert!(drawn[1] < drawn[2]);
    desk.pointer(start + vec2(40.0, 0.0), Some(false));
    desk.window.run_steps(2);
    assert_eq!(desk.object(LAMP).at[0].to_f64(), -110.0);
    assert_eq!(desk.steps(), ["Set Location of Cold light"]);
    desk.press(Modifiers::COMMAND, Key::Z);
    assert_eq!(desk.object(LAMP).at[0].to_f64(), -150.0);
}

#[test]
fn a_picked_colour_is_one_step_when_the_picker_closes() {
    let mut desk = Desk::with_lamp("picker");
    desk.click(Role::ColorWell, "Color Picker");
    desk.window.run_steps(4);
    assert!(desk.steps().is_empty(), "opening the picker changed it");
    let red = desk.find(Role::SpinButton, "R").rect();
    for moved in [40.0, 90.0] {
        let at = red.left_bottom() + vec2(moved, 100.0);
        desk.pointer(at, None);
        desk.pointer(at, Some(true));
        desk.pointer(at, Some(false));
        desk.window.run_steps(2);
    }
    desk.write(Role::SpinButton, "R", "200");
    assert!(desk.steps().is_empty(), "a step while the picker is open");
    let shown = desk.project().source().unwrap().level.write();
    assert_ne!(shown, desk.text(), "the 3D view does not follow the picker");
    let away = desk.find(Role::TreeItem, "Bulb").rect().center();
    desk.pointer(away, None);
    desk.pointer(away, Some(true));
    desk.pointer(away, Some(false));
    desk.window.run_steps(4);
    assert_eq!(desk.steps(), ["Set Color of Cold light"]);
    assert_eq!(shown, desk.text());
}

#[test]
fn the_outliner_searches_closes_folders_and_marks_what_is_selected() {
    let mut desk = Desk::new("outliner");
    assert_eq!(desk.window.query_all_by_label("Floor").count(), 4);
    desk.window.get_by_label("Nothing is selected");
    desk.window.get_by_label("22 objects");
    desk.choose("Room");
    assert_eq!(desk.window.query_all_by_label("Floor").count(), 0);
    let room = desk.find(Role::TreeItem, "Room");
    assert_eq!(room.accesskit_node().data().is_expanded(), Some(false));
    desk.choose("Room");
    desk.choose("Head");
    let head = Target::Object(ObjectId::new("mesh-head").unwrap());
    assert_eq!(desk.window.state().selected(), Some(&head));
    let row = desk.find(Role::TreeItem, "Head");
    assert_eq!(row.accesskit_node().data().is_selected(), Some(true));
    desk.window.get_by_label("22 objects (1 selected)");
    desk.write(Role::TextInput, "Search the Outliner", "light cold");
    desk.find(Role::TreeItem, "Cold light");
    assert!(desk.window.query_by_label("Head").is_none());
    desk.window.get_by_label("1 of 22 objects (1 selected)");
}

#[test]
fn an_object_that_goes_away_leaves_an_empty_panel_and_comes_back_with_undo() {
    let mut desk = Desk::with_lamp("gone");
    let file = AssetPath::new(cellar::LEVEL).unwrap();
    let edit = Edit::Delete(ObjectId::new(LAMP).unwrap());
    let project = desk.window.state_mut().project_mut().unwrap();
    project
        .run(Author::Agent, "Delete", vec![Command::new(&file, edit)])
        .unwrap();
    desk.window.run_steps(4);
    desk.window.get_by_label("Nothing is selected");
    assert!(desk.window.query_by_label("Cold light").is_none());
    desk.press(Modifiers::COMMAND, Key::Z);
    desk.find(Role::SpinButton, "Intensity");
}

#[test]
fn what_is_not_known_is_shown_and_kept() {
    let folder = Folder::new("unknown");
    cellar::write(folder.path()).unwrap();
    let file = folder.file(cellar::LEVEL);
    let text = std::fs::read_to_string(&file).unwrap();
    let text = text.replace(
        "\"intensity\": 2\n",
        "\"intensity\": 2,\n        \"wobble\": 3\n",
    );
    let text = text.replace("\"kind\": \"start\"", "\"kind\": \"creature\"");
    std::fs::write(&file, &text).unwrap();
    let mut desk = Desk::opened(folder);
    desk.choose("Cold light");
    desk.window.get_by_label("Wobble");
    desk.enter(Role::SpinButton, "Intensity", "3");
    desk.search_for("start-str6");
    desk.enter(Role::SpinButton, "Location Z", "5");
    desk.press(Modifiers::COMMAND, Key::S);
    let kept = desk.on_disk();
    assert!(kept.contains("\"wobble\": 3") && kept.contains("\"kind\": \"creature\""));
    assert!(kept.contains("\"at\": [-150, 30, 5]"));
}

#[test]
fn saving_takes_what_is_being_written_and_keeps_what_another_program_wrote() {
    let mut desk = Desk::with_lamp("saving");
    assert!(
        desk.find(Role::Button, "Save")
            .accesskit_node()
            .is_disabled()
    );
    desk.write(Role::SpinButton, "Intensity", "6");
    desk.press(Modifiers::COMMAND, Key::S);
    assert!(desk.on_disk().contains("\"intensity\": 6\n"));
    assert_eq!(desk.steps().len(), 1);
    desk.press(Modifiers::NONE, Key::Enter);
    assert_eq!(desk.steps().len(), 1);
    assert!(
        desk.find(Role::Button, "Save")
            .accesskit_node()
            .is_disabled()
    );
    let other = desk.on_disk().replace("Cold light", "Warm light");
    std::fs::write(desk.folder.file(cellar::LEVEL), &other).unwrap();
    desk.enter(Role::SpinButton, "Intensity", "7");
    desk.click(Role::Button, "Save");
    let both = other.replace("\"intensity\": 6", "\"intensity\": 7");
    assert_eq!(desk.on_disk(), both);
}

#[test]
fn leaving_with_unsaved_changes_asks_first() {
    let mut desk = Desk::with_lamp("leaving");
    assert!(desk.ask_to_close(), "nothing has changed yet");
    desk.write(Role::SpinButton, "Intensity", "8");
    assert!(!desk.ask_to_close());
    desk.click(Role::Button, "Stay");
    assert!(desk.window.query_by_label("Stay").is_none());
    assert!(!desk.on_disk().contains("\"intensity\": 8"));
    assert!(!desk.ask_to_close());
    desk.find(Role::Button, "Save and Leave").click();
    let mut left = false;
    for _ in 0..4 {
        desk.window.step();
        left |= desk.window_said(&ViewportCommand::Close);
    }
    assert!(left && desk.ask_to_close());
    assert!(desk.on_disk().contains("\"intensity\": 8\n"));

    let mut desk = Desk::with_lamp("dropping");
    let before = desk.on_disk();
    desk.enter(Role::SpinButton, "Intensity", "8");
    assert!(!desk.ask_to_close());
    desk.click(Role::Button, "Leave Without Saving");
    assert!(desk.ask_to_close());
    assert_eq!(desk.on_disk(), before);
}

#[test]
fn the_3d_view_follows_a_drag_in_details() {
    let folder = Folder::new("follows");
    cellar::write(folder.path()).unwrap();
    let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
    let project = OpenProject::open(folder.path()).unwrap();
    let size = (1280, 720);
    let mut editor = Screenless::new(&graphics, LayoutFile::none(), Some(project), size).unwrap();
    for _ in 0..4 {
        editor.frame(Vec::new());
    }
    let lamp = ObjectId::new(LAMP).unwrap();
    let before = editor.picture().unwrap();
    let pictures = editor.app().view().pictures();
    let project = editor.app_mut().project_mut().unwrap();
    let brighter =
        tickora_project::Field::Setting("intensity".to_string(), Some(Value::Real(40.0)));
    let edit = Edit::Change(lamp, brighter);
    for _ in 0..3 {
        project.preview(vec![edit.clone()]).unwrap();
    }
    assert_eq!(project.previews(), 1);
    assert_eq!(project.project().done().len(), 0);
    editor.frame(Vec::new());
    let app = editor.app();
    assert_eq!(app.view().pictures(), pictures + 1);
    assert_ne!(editor.picture().unwrap(), before);
    editor.frame(Vec::new());
    assert_eq!(editor.app().view().pictures(), pictures + 2);
    assert_eq!(editor.picture().unwrap(), before);
}

#[test]
fn an_object_chosen_elsewhere_is_brought_into_sight_in_the_outliner() {
    let mut desk = Desk::new("scroll");
    desk.choose("Room");
    let label = "zone-tls8";
    let list = desk.find(Role::TreeItem, "Corner of a cellar").rect();
    for (id, name) in [("zone-tls8", label), ("mesh-wal3", "Wall")] {
        let chosen = Target::Object(ObjectId::new(id).unwrap());
        desk.window.state_mut().select(Some(chosen));
        desk.window.run_steps(4);
        let rows = desk.window.get_all_by_role_and_label(Role::TreeItem, name);
        let mut shown = rows.filter(|row| row.accesskit_node().is_selected() == Some(true));
        let row = shown.next().unwrap().rect();
        assert!(row.top() >= list.top() && row.bottom() < 488.0, "{row:?}");
    }
}

#[test]
fn keys_that_change_objects_belong_to_the_text_while_it_is_written() {
    let mut desk = Desk::with_lamp("keys");
    let before = desk.text();
    desk.write(Role::TextInput, "Search the Outliner", "lamp");
    for key in [Key::Delete, Key::End, Key::E] {
        desk.press(Modifiers::NONE, key);
    }
    assert_eq!(desk.text(), before);
    assert_eq!(
        desk.window.state().tools().tool,
        tickora_editor::tools::Tool::Move
    );
}

#[test]
fn the_axes_cannot_be_changed_while_sizing_because_size_follows_the_object() {
    let mut desk = Desk::with_lamp("axes");
    desk.click(Role::Button, "World");
    assert!(
        !desk
            .find(Role::Button, "Object")
            .accesskit_node()
            .is_disabled()
    );
    desk.click(Role::Button, "Object");
    desk.press(Modifiers::NONE, Key::R);
    assert!(
        desk.find(Role::Button, "Object")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn escape_drops_a_dragged_number() {
    let mut desk = Desk::with_lamp("escape-number");
    let before = desk.text();
    let at = desk.find(Role::SpinButton, "Location X").rect().center();
    desk.pointer(at, None);
    desk.pointer(at, Some(true));
    desk.pointer(at + vec2(20.0, 0.0), None);
    desk.pointer(at + vec2(40.0, 0.0), None);
    let shown = |desk: &Desk| desk.project().source().unwrap().level.write();
    assert_ne!(shown(&desk), before, "the drag is not shown");
    desk.press(Modifiers::NONE, Key::Escape);
    assert_eq!(shown(&desk), before);
    desk.pointer(at + vec2(60.0, 0.0), None);
    assert_eq!(shown(&desk), before);
    desk.pointer(at + vec2(60.0, 0.0), Some(false));
    desk.window.run_steps(4);
    assert_eq!(desk.text(), before);
    assert!(desk.steps().is_empty());
}

#[test]
fn a_layout_problem_hides_neither_a_refused_value_nor_a_failed_save() {
    let folder = Folder::new("two-problems");
    cellar::write(folder.path()).unwrap();
    let layout = folder.file("editor-layout.json");
    std::fs::write(&layout, "no layout").unwrap();
    let mut desk = Desk::with_layout(folder, LayoutFile::open(&layout));
    desk.window.get_by_label_contains("was not used");
    desk.make_tall();
    desk.choose("Cold light");
    desk.enter(Role::SpinButton, "Intensity", "-1");
    desk.window.get_by_label_contains("Not changed");
    desk.enter(Role::SpinButton, "Intensity", "7");
    std::fs::write(desk.folder.file(cellar::LEVEL), "{").unwrap();
    desk.press(Modifiers::COMMAND, Key::S);
    desk.window
        .get_by_label_contains("changed in another program");
    desk.window.get_by_label_contains("2 warnings");
}

#[test]
fn escape_drops_a_picked_colour() {
    let mut desk = Desk::with_lamp("escape-colour");
    let before = desk.text();
    desk.click(Role::ColorWell, "Color Picker");
    let red = desk.find(Role::SpinButton, "R").rect();
    let at = red.left_bottom() + vec2(40.0, 100.0);
    for pressed in [None, Some(true), Some(false)] {
        desk.pointer(at, pressed);
    }
    desk.window.run_steps(2);
    let shown = |desk: &Desk| desk.project().source().unwrap().level.write();
    assert_ne!(shown(&desk), before, "the picked colour is not shown");
    desk.press(Modifiers::NONE, Key::Escape);
    assert_eq!(shown(&desk), before);
    assert_eq!(desk.text(), before);
    assert!(desk.steps().is_empty());
}

#[test]
fn undo_takes_back_a_line_and_its_function_and_keeps_the_level_that_is_shown() {
    let mut desk = Desk::with_lamp("line");
    let before = desk.text();
    let level = desk.project().file().clone();
    let script = script_of(&level).unwrap();
    let line = Line::new("lit", "lights_out", false).unwrap();
    let lamp = ObjectId::new(LAMP).unwrap();
    let text = "fn lights_out(me, who) {}\n";
    let commands = vec![
        Command::new(&level, Edit::Change(lamp, Field::On(vec![line]))),
        Command::new(&script, Edit::Script(Some(text.to_string()))),
    ];
    let project = desk.window.state_mut().project_mut().unwrap();
    project.run(Author::Person, "Lights out", commands).unwrap();
    let more = Edit::Script(Some(text.repeat(2)));
    let more = vec![Command::new(&script, more)];
    project.run(Author::Person, "More", more).unwrap();
    for _ in 0..2 {
        desk.press(Modifiers::COMMAND, Key::Z);
        assert_eq!(desk.project().file(), &level);
    }
    assert_eq!(desk.text(), before);
    assert_eq!(desk.project().project().script(&script), None);
    for _ in 0..2 {
        desk.press(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    }
    let found = desk.project().project().script(&script);
    assert_eq!(found, Some(text.repeat(2).as_str()));
}

#[test]
fn an_exit_is_given_its_level_and_its_arrival_from_lists() {
    const EXIT: &str = "exit-way1";
    let folder = Folder::new("details-leads");
    cellar::write(folder.path()).unwrap();
    let level = |objects: &str| {
        format!(r#"{{"format": "tickora-level 0", "name": "Room", "objects": [{objects}]}}"#)
    };
    let write = |file: &str, text: String| std::fs::write(folder.file(file), text).unwrap();
    write(
        cellar::LEVEL,
        level(r#"{"id": "exit-way1", "kind": "exit", "name": "Way", "at": [0, 0, 0]}"#),
    );
    write(
        "levels/attic.level.json",
        level(
            r#"{"id": "arrival-a", "kind": "arrival", "name": "Top of the stairs", "at": [0, 0, 0]},
               {"id": "arrival-b", "kind": "arrival", "at": [0, 0, 0]}"#,
        ),
    );
    let mut desk = Desk::opened(folder);
    desk.choose("Way");
    desk.click(Role::ComboBox, "Leads To");
    desk.window.get_by_label("attic").click();
    desk.window.run_steps(4);
    let text = |text: &str| Value::Text(text.to_string());
    assert_eq!(
        desk.setting(EXIT, "leads_to"),
        text("levels/attic.level.json")
    );
    desk.click(Role::ComboBox, "Arrives At");
    assert!(desk.window.query_by_label("arrival-b").is_some());
    desk.window.get_by_label("Top of the stairs").click();
    desk.window.run_steps(4);
    assert_eq!(desk.setting(EXIT, "arrives_at"), text("Top of the stairs"));
    assert_eq!(desk.project().warnings().count(), 0);
    let attic = AssetPath::new("levels/attic.level.json").unwrap();
    let arrival = ObjectId::new("arrival-a").unwrap();
    let renamed = Edit::Change(arrival, Field::Name("Landing".to_string()));
    let project = desk.window.state_mut().project_mut().unwrap();
    let commands = vec![Command::new(&attic, renamed)];
    let ran = project.run(Author::Person, "Rename", commands);
    assert_eq!(ran.unwrap().unwrap().changes().len(), 2);
    assert_eq!(desk.setting(EXIT, "arrives_at"), text("Landing"));
    desk.press(Modifiers::COMMAND, Key::Z);
    assert_eq!(desk.setting(EXIT, "arrives_at"), text("Top of the stairs"));
    desk.press(Modifiers::COMMAND, Key::Z);
    assert_eq!(desk.setting(EXIT, "arrives_at"), text(""));
}
