mod common;

use std::collections::BTreeSet;
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use common::Folder;
use egui::accesskit::Role;
use egui::{
    Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, Rect, TouchPhase,
    vec2,
};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, Node};
use tickora_app::BoxesRun;
use tickora_core::debugging::Mark;
use tickora_core::path::AssetPath;
use tickora_editor::app::EditorApp;
use tickora_editor::fields::Target;
use tickora_editor::graph::{ENTRY, GraphPanel, HEAD, LIT_FOR};
use tickora_editor::graph_edits;
use tickora_editor::layout::{Area, Layout, LayoutFile, Split};
use tickora_editor::open::OpenProject;
use tickora_editor::panel::Panel;
use tickora_editor::picture::Screenless;
use tickora_project::graph::{GraphFile, Number, Sort, Step};
use tickora_project::{
    Author, Command, Edit, Hundredths, Kinds, Level, Object, ObjectId, Value, script_of,
};
use tickora_render::{AdapterChoice, GraphicsDevice};

const LEVEL: &str = "levels/room.level.json";
const GRAPH: &str = "levels/room.graph.json";
const TRIGGER: &str = "trigger-aaaa";
const DOOR: &str = "door-n7qe";
const SCARE: &str = "door_scare";
const PROJECT: &str =
    r#"{"format": "tickora-project 0", "name": "Room", "first_level": "levels/room.level.json"}"#;
const SAMPLE: &str = include_str!("../../../templates/starter/levels/graph_room.graph.json");
const ENTERED: &str = "Entered: somebody came in while nobody was inside";
const EVENT: &str = "+ Add an event";
const LAMP_OUT: &str = "Corridor lamp: Put Out";
const DOOR_SHUT: &str = "Cellar door: Shut";
const HUNTING: &str = "Creature: Is Hunting?";
const WHISPER: &str = "Whisper: Play";
const EMPTY_FRAMES_FOR_300_BOXES: f64 = 28.0;

struct Desk {
    window: Harness<'static, EditorApp>,
    folder: Folder,
}

fn id(text: &str) -> ObjectId {
    ObjectId::new(text).unwrap()
}

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

fn level() -> Level {
    let kinds = Kinds::engine();
    let mut level = Level::new("Room");
    for (at, (name, called, file)) in [
        (TRIGGER, "Half way", None),
        ("point_light-w8de", "Corridor lamp", None),
        (DOOR, "Cellar door", Some(("model", "meshes/door.glb"))),
        ("creature-s7ep", "Creature", None),
        (
            "sound-v5kd",
            "Whisper",
            Some(("sound", "audio/whisper.wav")),
        ),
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

fn folder(name: &str, graph: Option<&str>) -> Folder {
    let folder = Folder::new(&format!("graph-{name}"));
    std::fs::create_dir_all(folder.file("levels")).unwrap();
    std::fs::write(folder.file("tickora.json"), PROJECT).unwrap();
    std::fs::write(folder.file(LEVEL), level().write()).unwrap();
    if let Some(graph) = graph {
        std::fs::write(folder.file(GRAPH), graph).unwrap();
    }
    folder
}

fn kept() -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("graph-panel");
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn renamed(text: &str) -> String {
    let (graph, _) = GraphFile::read(text).unwrap();
    let (name, function) = graph.functions.first_key_value().unwrap();
    let mut text = text.replace(name.as_str(), SCARE);
    let mut from = "start".to_string();
    for count in 0..function.boxes.len() {
        let next = function.wires.get(&from);
        let next = next.or_else(|| function.wires.get(&format!("{from}.no")));
        let Some(next) = next else {
            break;
        };
        let kind = next.split('-').next().unwrap();
        text = text.replace(next.as_str(), &format!("{kind}-box{count}"));
        from = next.clone();
    }
    GraphFile::read(&text).unwrap().0.write()
}

fn many(count: usize) -> String {
    let mut text = String::from(
        "{\"format\": \"tickora-graph 0\", \"functions\": {\"none\": {}, \"many\": {\"boxes\": {",
    );
    let name = |at: usize| format!("do-b{at:03}");
    for at in 0..count {
        let comma = if at == 0 { "" } else { "," };
        let one = match at % 3 {
            0 => "{\"do\": \"put_out\", \"object\": \"point_light-w8de\"}".to_string(),
            1 => "{\"wait\": 1.5}".to_string(),
            _ => "{\"ask\": \"is_hunting\", \"object\": \"creature-s7ep\"}".to_string(),
        };
        text += &format!("{comma}\"{}\": {one}", name(at));
    }
    text += "}, \"wires\": {\"start\": \"do-b000\"";
    for at in 1..count {
        let exit = if (at - 1) % 3 == 2 { ".no" } else { "" };
        text += &format!(",\"{}{exit}\": \"{}\"", name(at - 1), name(at));
    }
    text += "}}}, \"places\": {\"many\": {\"start\": [-240, 0]";
    for at in 0..count {
        let (column, row) = (at % 20, at / 20);
        text += &format!(",\"{}\": [{}, {}]", name(at), column * 240, row * 120);
    }
    text += "}}}";
    GraphFile::read(&text).unwrap().0.write()
}

impl Desk {
    fn new(name: &str, graph: Option<&str>) -> Desk {
        let folder = folder(name, graph);
        let project = OpenProject::open(folder.path()).unwrap();
        let window = Harness::builder()
            .with_size(vec2(1920.0, 1080.0))
            .with_accessibility_check(false)
            .build_eframe(|creation| {
                EditorApp::new(&creation.egui_ctx, LayoutFile::none()).with_project(Some(project))
            });
        let mut desk = Desk { window, folder };
        desk.window.state_mut().close(Panel::Terminal);
        let target = Target::Object(id(TRIGGER));
        desk.window.state_mut().select(Some(target));
        desk.window.run_steps(4);
        desk
    }

    fn with_the_panel(name: &str, graph: Option<&str>) -> Desk {
        let mut desk = Desk::new(name, graph);
        desk.window.state_mut().open(Panel::Graph);
        desk.window.run_steps(6);
        desk
    }

    fn find<'a>(&'a self, role: Role, label: &'a str) -> Node<'a> {
        let mut all = self.window.query_all_by_role_and_label(role, label);
        all.next_back().unwrap_or_else(|| panic!("no {label:?}"))
    }

    fn rect(&self, label: &str) -> Rect {
        self.find(Role::Button, label).rect()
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

    fn write(&mut self, label: &str, text: &str) {
        self.click(Role::TextInput, label);
        self.window.key_press_modifiers(Modifiers::COMMAND, Key::A);
        self.window.event(Event::Text(text.to_string()));
        self.window.run_steps(2);
    }

    fn field(&self, label: &str) -> Pos2 {
        let mut all = self.window.query_all_by_label(label);
        let place = all.next_back().map(|node| node.rect());
        let place = place.unwrap_or_else(|| panic!("no {label:?}"));
        self.panel().on_screen(place).center()
    }

    fn fill(&mut self, label: &str, text: &str) {
        self.click_at(self.field(label), Modifiers::NONE);
        self.window.key_press_modifiers(Modifiers::COMMAND, Key::A);
        self.window.event(Event::Text(text.to_string()));
        self.window.run_steps(2);
    }

    fn choose(&mut self, label: &str, choice: &str) {
        self.click_at(self.field(label), Modifiers::NONE);
        self.click(Role::Button, choice);
    }

    fn slide(&mut self, label: &str, by: f32) {
        let from = self.field(label);
        let to = from + vec2(by * self.panel().zoom(), 0.0);
        self.window.hover_at(from);
        self.window.run_steps(1);
        self.button(from, PointerButton::Primary, true, Modifiers::NONE);
        self.window.hover_at(to);
        self.window.run_steps(1);
        self.button(to, PointerButton::Primary, false, Modifiers::NONE);
        self.window.run_steps(4);
    }

    fn point_and_pick(&mut self, from: &str, to: Pos2, title: &str) {
        let from = self.rect(from).center();
        self.drag(from, to);
        let top = self.find(Role::TextInput, "Search boxes").rect().bottom() + 10.0;
        for _ in 0..200 {
            let wanted = self.rect(title).center();
            if (top..top + 300.0).contains(&wanted.y) {
                self.click(Role::Button, title);
                return;
            }
            let up = if wanted.y > top { -200.0 } else { 100.0 };
            self.wheel(Pos2::new(wanted.x, top + 100.0), up);
        }
        panic!("{title:?} is not reached with the wheel");
    }

    fn key(&mut self, held: Modifiers, key: Key) {
        self.window.key_press_modifiers(held, key);
        self.window.run_steps(4);
    }

    fn button(&mut self, at: Pos2, button: PointerButton, pressed: bool, held: Modifiers) {
        self.window.event(Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: held,
        });
        self.window.run_steps(1);
    }

    fn click_at(&mut self, at: Pos2, held: Modifiers) {
        self.window.hover_at(at);
        self.window.run_steps(1);
        self.button(at, PointerButton::Primary, true, held);
        self.button(at, PointerButton::Primary, false, held);
        self.window.run_steps(3);
    }

    fn right_click(&mut self, at: Pos2) {
        self.window.hover_at(at);
        self.window.run_steps(1);
        self.button(at, PointerButton::Secondary, true, Modifiers::NONE);
        self.button(at, PointerButton::Secondary, false, Modifiers::NONE);
        self.window.run_steps(4);
    }

    fn marks(&self) -> Vec<Mark> {
        let marks = self.window.state().stops().marks();
        marks.map(|(mark, _)| mark.clone()).collect()
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.window.hover_at(from);
        self.window.run_steps(1);
        self.button(from, PointerButton::Primary, true, Modifiers::NONE);
        for part in [0.3, 0.7, 1.0] {
            self.window.hover_at(from + (to - from) * part);
            self.window.run_steps(1);
        }
        self.button(to, PointerButton::Primary, false, Modifiers::NONE);
        self.window.run_steps(4);
    }

    fn head(&self, title: &str) -> Pos2 {
        let rect = self.rect(&format!("Box {title}"));
        rect.left_top() + vec2(rect.width() * 0.5, HEAD * self.panel().zoom() * 0.3)
    }

    fn wheel(&mut self, at: Pos2, up: f32) {
        self.window.hover_at(at);
        self.window.run_steps(1);
        self.window.event(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, up),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        self.window.run_steps(40);
    }

    fn pick(&mut self, from: &str, to: Pos2, search: &str, title: &str) {
        let from = self.rect(from).center();
        self.drag(from, to);
        self.write("Search boxes", search);
        self.click(Role::Button, title);
    }

    fn undo(&mut self) {
        self.key(Modifiers::COMMAND, Key::Z);
    }

    fn project(&self) -> &OpenProject {
        self.window.state().project().unwrap()
    }

    fn panel(&self) -> &GraphPanel {
        self.window.state().graph()
    }

    fn steps(&self) -> Vec<String> {
        let done = self.project().project().done();
        done.map(|step| step.name().to_string()).collect()
    }

    fn text(&self) -> Option<String> {
        let text = self.project().project().script(&path(GRAPH));
        text.map(str::to_string)
    }

    fn graph(&self) -> GraphFile {
        GraphFile::read(&self.text().unwrap()).unwrap().0
    }

    fn wires(&self) -> Vec<(String, String)> {
        let graph = self.graph();
        let wires = graph.functions[SCARE].wires.iter();
        wires.map(|(from, to)| (from.clone(), to.clone())).collect()
    }

    fn place(&self, id: &str) -> [i64; 2] {
        self.graph().places[SCARE][id]
    }

    fn chosen(&self) -> Vec<String> {
        self.panel().chosen().map(str::to_string).collect()
    }

    fn paste(&mut self, text: &str) {
        self.window.event(Event::Paste(text.to_string()));
        self.window.run_steps(4);
    }
}

#[test]
fn a_person_draws_the_door_scare_with_clicks_and_keys_alone() {
    let mut desk = Desk::new("scare", None);
    desk.press(&[EVENT, ENTERED, "New function"]);
    desk.write("Name of the function", SCARE);
    desk.click(Role::Button, "Graph");
    desk.window.run_steps(6);
    assert!(desk.window.state().is_open(Panel::Graph));
    assert_eq!(desk.panel().shown(), Some(SCARE));
    let level = desk.project().level().unwrap();
    assert_eq!(level.object(&id(TRIGGER)).unwrap().on()[0].run(), SCARE);
    let script = script_of(&path(LEVEL)).unwrap();
    let script = desk.project().project().script(&script);
    assert_eq!(script.unwrap_or_default(), "");
    let ground = desk.rect("Graph ground");
    desk.wheel(ground.center(), -120.0);
    let zoom = desk.panel().zoom();
    assert!((0.5..0.95).contains(&zoom), "{zoom}");
    let start = desk.rect("Box Start").min;
    let at = |x: f32, y: f32| start + vec2(x, y + ENTRY) * zoom;
    desk.pick("Exit of Start", at(200.0, 0.0), "lamp put", LAMP_OUT);
    desk.pick(
        &format!("Exit of {LAMP_OUT}"),
        at(420.0, 0.0),
        "wait",
        "Wait",
    );
    desk.fill("Wait: seconds", "1.5");
    desk.key(Modifiers::NONE, Key::Enter);
    desk.pick("Exit of Wait", at(620.0, 0.0), "door shut", DOOR_SHUT);
    desk.pick(
        &format!("Exit of {DOOR_SHUT}"),
        at(840.0, 0.0),
        "hunting",
        HUNTING,
    );
    let from = format!("Exit no of {HUNTING}");
    desk.pick(&from, at(1080.0, 60.0), "whisper play", WHISPER);
    assert_eq!(desk.panel().refused(), None);
    assert_eq!(renamed(&desk.text().unwrap()), renamed(SAMPLE));
    let steps = desk.steps();
    let named: Vec<&str> = steps.iter().map(String::as_str).collect();
    assert_eq!(
        named,
        [
            "Add Entered to Half way",
            "Draw Entered of Half way as a Graph",
            "Add a Box to door_scare",
            "Add a Box to door_scare",
            "Change a Box of door_scare",
            "Add a Box to door_scare",
            "Add a Box to door_scare",
            "Add a Box to door_scare",
        ]
    );
    desk.click_at(ground.left_top() + vec2(30.0, 30.0), Modifiers::NONE);
    for _ in 0..steps.len() {
        desk.undo();
    }
    assert!(desk.steps().is_empty());
    assert_eq!(desk.text(), None);
    let level = desk.project().level().unwrap();
    assert!(level.object(&id(TRIGGER)).unwrap().on().is_empty());
}

#[test]
fn the_door_scare_is_built_with_the_mouse_alone() {
    let mut desk = Desk::new("mouse", None);
    desk.press(&[EVENT, ENTERED, "New function", "Graph"]);
    desk.window.run_steps(6);
    let name = desk.panel().shown().unwrap().to_string();
    let ground = desk.rect("Graph ground");
    desk.wheel(ground.center(), -120.0);
    let zoom = desk.panel().zoom();
    let start = desk.rect("Box Start").min;
    let at = |x: f32, y: f32| start + vec2(x, y + ENTRY) * zoom;
    desk.point_and_pick("Exit of Start", at(200.0, 0.0), LAMP_OUT);
    desk.point_and_pick(&format!("Exit of {LAMP_OUT}"), at(420.0, 0.0), "Wait");
    desk.slide("Wait: seconds", 10.0);
    desk.point_and_pick("Exit of Wait", at(620.0, 0.0), DOOR_SHUT);
    let from = format!("Exit of {DOOR_SHUT}");
    desk.point_and_pick(&from, at(840.0, 0.0), HUNTING);
    let from = format!("Exit no of {HUNTING}");
    desk.point_and_pick(&from, at(1080.0, 60.0), WHISPER);
    assert_eq!(desk.panel().refused(), None);
    assert_eq!(renamed(&desk.text().unwrap()), renamed(SAMPLE));
    let level = desk.project().level().unwrap();
    assert_eq!(level.object(&id(TRIGGER)).unwrap().on()[0].run(), name);
}

#[test]
fn a_box_is_told_another_object_and_another_action_from_lists() {
    let mut desk = Desk::with_the_panel("pickers", Some(SAMPLE));
    let step = |desk: &Desk| desk.graph().functions[SCARE].boxes["do-k3f9"].step.clone();
    let does = |action: &str| Step::Do {
        object: DOOR.to_string(),
        action: action.to_string(),
    };
    desk.choose(&format!("{LAMP_OUT}: object"), "Cellar door");
    let Step::Do { object, .. } = step(&desk) else {
        panic!("{:?}", step(&desk));
    };
    assert_eq!(object, DOOR);
    assert_eq!(desk.steps(), ["Change a Box of door_scare"]);
    let kinds = Kinds::engine();
    let last = kinds.get("door").unwrap().actions().last().unwrap();
    let first = kinds.get("door").unwrap().actions().first().unwrap();
    assert_eq!(step(&desk), does(&first.name));
    let title = |name: &str| tickora_editor::fields::title(name);
    let label = format!("Cellar door: {}: does", title(&first.name));
    desk.choose(&label, &title(&last.name));
    assert_eq!(step(&desk), does(&last.name));
    desk.click_at(desk.head("Wait"), Modifiers::NONE);
    desk.undo();
    desk.undo();
    assert_eq!(
        desk.text().unwrap(),
        GraphFile::read(SAMPLE).unwrap().0.write()
    );
}

#[test]
fn a_cancel_box_is_told_whose_waits_stop() {
    let graph = r#"{"format": "tickora-graph 0", "functions": {
        "calm": {"boxes": {"cancel-a2b3": {"cancel": "noise"}}, "wires": {"start": "cancel-a2b3"}},
        "noise": {"boxes": {"wait-h6xs": {"wait": 1.5}}, "wires": {"start": "wait-h6xs"}}}}"#;
    let mut desk = Desk::with_the_panel("cancel", Some(graph));
    assert_eq!(desk.panel().shown(), Some("calm"));
    let step = |desk: &Desk| {
        desk.graph().functions["calm"].boxes["cancel-a2b3"]
            .step
            .clone()
    };
    let label = "Cancel the Waits of a Function: waits of";
    desk.choose(label, "all objects");
    assert_eq!(step(&desk), Step::CancelAll("noise".to_string()));
    desk.choose(label, "this object");
    assert_eq!(step(&desk), Step::Cancel("noise".to_string()));
}

#[test]
fn the_menu_of_a_box_doubles_cuts_and_pastes_with_the_mouse_alone() {
    let mut desk = Desk::with_the_panel("menu", Some(SAMPLE));
    let count = |desk: &Desk| desk.graph().functions[SCARE].boxes.len();
    let open = |desk: &mut Desk, at: Pos2| {
        desk.window.hover_at(at);
        desk.window.run_steps(1);
        desk.button(at, PointerButton::Secondary, true, Modifiers::NONE);
        desk.button(at, PointerButton::Secondary, false, Modifiers::NONE);
        desk.window.run_steps(4);
    };
    let head = desk.head("Wait");
    open(&mut desk, head);
    desk.press(&["Double"]);
    assert_eq!(count(&desk), 6);
    let head = desk.head(WHISPER);
    open(&mut desk, head);
    desk.press(&["Cut"]);
    assert_eq!(count(&desk), 5);
    let ground = desk.rect("Graph ground");
    open(&mut desk, ground.left_top() + vec2(20.0, 20.0));
    desk.press(&["Paste Boxes"]);
    assert_eq!(count(&desk), 6);
    let named = [
        "Paste Boxes Into door_scare",
        "Delete Boxes of door_scare",
        "Paste Boxes Into door_scare",
    ];
    assert_eq!(desk.steps(), named);
}

#[test]
fn a_right_click_marks_a_box_and_takes_the_mark_away_again() {
    let mut desk = Desk::with_the_panel("marks", Some(SAMPLE));
    let head = desk.head("Wait");
    desk.right_click(head);
    desk.press(&["Mark This Box"]);
    assert_eq!(desk.marks(), [Mark::of_a_box(GRAPH, SCARE, "wait-h6xs")]);
    let head = desk.head("Wait, marked");
    desk.right_click(head);
    desk.press(&["Take Its Mark Away"]);
    assert_eq!(desk.marks(), []);
    desk.head("Wait");
    assert_eq!(desk.steps(), [""; 0]);
    assert_eq!(desk.text().as_deref(), Some(SAMPLE));
}

#[test]
fn a_box_with_a_wire_behind_it_is_chosen_and_its_wire_is_not_cut() {
    let graph = r#"{"format": "tickora-graph 0", "functions": {"door_scare": {
        "boxes": {"wait-a2b3": {"wait": 1}, "say-c4d5": {"say": "It is locked."}},
        "wires": {"start": "say-c4d5"}}},
        "places": {"door_scare": {"start": [0, 0], "wait-a2b3": [300, 0], "say-c4d5": [600, 0]}}}"#;
    let mut desk = Desk::with_the_panel("behind", Some(graph));
    let zoom = desk.panel().zoom();
    let over_the_wire = desk.rect("Box Wait").min + vec2(30.0, ENTRY) * zoom;
    desk.click_at(over_the_wire, Modifiers::NONE);
    assert_eq!(desk.chosen(), ["wait-a2b3"]);
    desk.button(
        over_the_wire,
        PointerButton::Secondary,
        true,
        Modifiers::NONE,
    );
    desk.button(
        over_the_wire,
        PointerButton::Secondary,
        false,
        Modifiers::NONE,
    );
    desk.window.run_steps(4);
    assert_eq!(desk.wires().len(), 1);
    desk.press(&["Delete"]);
    assert_eq!(desk.graph().functions[SCARE].boxes.len(), 1);
    assert_eq!(desk.wires().len(), 1);
    let between = desk.rect("Exit of Start").center() + vec2(150.0 * zoom, 0.0);
    desk.window.hover_at(between);
    desk.window.run_steps(2);
    desk.button(between, PointerButton::Secondary, true, Modifiers::NONE);
    desk.button(between, PointerButton::Secondary, false, Modifiers::NONE);
    desk.window.run_steps(4);
    assert!(desk.wires().is_empty());
}

const WITH_VALUES: &str = r#"{"format": "tickora-graph 0", "functions": {
    "door_scare": {
        "takes": [{"name": "lamp", "kind": "object"}, {"name": "seconds", "kind": "number"}],
        "boxes": {
            "do-aaaa": {"do": "put_out", "object": "me"},
            "run-bbbb": {"run": "enough", "until": "done", "with": {"lamp": "me", "times": 2}},
            "compare-cccc": {"compare": true, "is": "equal", "to": true}
        },
        "wires": {"start": "do-aaaa", "do-aaaa": "run-bbbb", "run-bbbb": "compare-cccc"},
        "values": {"do-aaaa.object": "start.lamp", "run-bbbb.lamp": "start.lamp", "compare-cccc.compare": "run-bbbb"}
    },
    "enough": {
        "takes": [{"name": "lamp", "kind": "object"}, {"name": "times", "kind": "number"}],
        "gives": "yes_or_no",
        "boxes": {"give-dddd": {"give": true}},
        "wires": {"start": "give-dddd"}
    }
}}"#;
const THREE_BOXES: &str = r#"{"format": "tickora-graph 0", "functions": {"door_scare": {
    "boxes": {
        "say-aaaa": {"say": "A"},
        "wait-bbbb": {"wait": 1},
        "do-cccc": {"do": "shut", "object": "door-n7qe"}
    },
    "wires": {"start": "say-aaaa", "say-aaaa": "wait-bbbb", "wait-bbbb": "do-cccc"}
}}}"#;

#[test]
fn chosen_boxes_become_a_function_that_is_opened_and_renamed_with_its_caller() {
    let mut desk = Desk::with_the_panel("function", Some(THREE_BOXES));
    let run = |desk: &Desk| {
        let graph = desk.graph();
        let boxes = graph.functions[SCARE].boxes.values();
        let mut runs = boxes.filter_map(|one| match &one.step {
            Step::Run(run) => Some(run.clone()),
            _ => None,
        });
        runs.next()
    };
    let first = desk.head("Show Words");
    desk.click_at(first, Modifiers::NONE);
    let second = desk.head("Wait");
    desk.click_at(second, Modifiers::COMMAND);
    desk.right_click(second);
    desk.press(&["Make a Function"]);
    assert_eq!(desk.panel().refused(), None);
    assert_eq!(desk.steps(), ["Make a Function of Boxes of door_scare"]);
    let made = run(&desk).unwrap();
    assert_eq!(
        (made.function.as_str(), made.until_done),
        ("function_1", true)
    );
    assert_eq!(desk.graph().functions["function_1"].boxes.len(), 2);
    desk.undo();
    assert_eq!(desk.text().as_deref(), Some(THREE_BOXES));
    desk.key(Modifiers::COMMAND, Key::Y);
    assert!(run(&desk).is_some());

    let head = desk.head("Run a Function");
    desk.right_click(head);
    desk.press(&["Open the Function"]);
    assert_eq!(desk.panel().shown(), Some("function_1"));
    desk.find(Role::TextInput, "New name of this function")
        .scroll_to_me();
    desk.window.run_steps(6);
    desk.write("New name of this function", "hush");
    desk.find(Role::Button, "Rename This Function")
        .scroll_to_me();
    desk.window.run_steps(6);
    desk.press(&["Rename This Function"]);
    assert_eq!(desk.panel().refused(), None);
    assert_eq!(desk.panel().shown(), Some("hush"));
    assert_eq!(run(&desk).unwrap().function, "hush");
    assert!(!desk.graph().functions.contains_key("function_1"));
    desk.press(&["Back to door_scare"]);
    assert_eq!(desk.panel().shown(), Some(SCARE));
}

#[test]
fn a_function_gets_a_value_and_a_box_takes_it_instead_of_what_is_written_there() {
    let mut desk = Desk::with_the_panel("value", Some(THREE_BOXES));
    for (role, label) in [
        (Role::TextInput, "Name of the new value"),
        (Role::Button, "Add a Value"),
    ] {
        desk.find(role, label).scroll_to_me();
        desk.window.run_steps(6);
        if role == Role::TextInput {
            desk.write(label, "way");
        } else {
            desk.click(role, label);
        }
    }
    assert_eq!(desk.panel().refused(), None);
    let takes = desk.graph().functions[SCARE].takes.clone();
    assert_eq!(takes.len(), 1);
    assert_eq!(
        (takes[0].name.as_str(), takes[0].sort),
        ("way", Sort::Object)
    );
    desk.choose("Cellar door: Shut: object, where from", "way");
    let fed = |desk: &Desk| desk.graph().functions[SCARE].values.clone();
    assert_eq!(fed(&desk)["do-cccc.object"], "start.way");
    desk.choose("Cellar door: Shut: object, where from", "Written here");
    assert!(fed(&desk).is_empty());
    desk.undo();
    assert_eq!(fed(&desk).len(), 1);
}

#[test]
fn a_wire_is_moved_to_another_box_with_ctrl_held() {
    let mut desk = Desk::with_the_panel("rewire", Some(SAMPLE));
    let from = desk.rect(&format!("Entry of {WHISPER}")).center();
    let to = desk.rect(&format!("Entry of {DOOR_SHUT}")).center();
    desk.window
        .event(Event::ModifiersChanged(Modifiers::COMMAND));
    desk.drag(from, to);
    desk.window.event(Event::ModifiersChanged(Modifiers::NONE));
    desk.window.run_steps(4);
    let moved = ("ask-w3np.no".to_string(), "do-m2pq".to_string());
    assert!(desk.wires().contains(&moved), "{:?}", desk.wires());
    assert_eq!(desk.wires().len(), 5);
    assert_eq!(desk.steps(), ["Wire a Box of door_scare"]);
}

#[test]
fn a_new_function_makes_the_file_and_one_undo_takes_both_away() {
    let mut desk = Desk::with_the_panel("new", None);
    assert_eq!(desk.text(), None);
    desk.write("Name of the new function", "rattle");
    desk.press(&["Create"]);
    assert_eq!(desk.panel().shown(), Some("rattle"));
    let graph = GraphFile::read(&desk.text().unwrap()).unwrap().0;
    assert!(graph.functions["rattle"].boxes.is_empty());
    assert_eq!(graph.places["rattle"]["start"], [0, 0]);
    assert_eq!(desk.steps(), ["New Function rattle"]);
    desk.write("Name of the new function", "no name");
    desk.press(&["Create"]);
    assert!(desk.panel().refused().unwrap().contains("no name"));
    assert_eq!(desk.steps().len(), 1);
    desk.click_at(desk.rect("Graph ground").center(), Modifiers::NONE);
    desk.undo();
    assert_eq!(desk.text(), None);
    assert_eq!(desk.panel().shown(), None);
}

#[test]
fn a_wire_a_cut_a_move_of_three_and_a_delete_are_each_one_step_of_undo() {
    let mut desk = Desk::with_the_panel("acts", Some(SAMPLE));
    assert_eq!(desk.panel().shown(), Some(SCARE));
    let first = desk.text().unwrap();
    let yes = ("ask-w3np.yes".to_string(), "do-c8rt".to_string());
    let from = desk.rect(&format!("Exit yes of {HUNTING}")).center();
    desk.drag(from, desk.head(WHISPER));
    assert_eq!(desk.wires().len(), 6);
    assert!(desk.wires().contains(&yes));
    desk.find(Role::Button, &format!("Entry of {WHISPER}"))
        .click_secondary();
    desk.window.run_steps(4);
    assert_eq!(desk.wires().len(), 4);
    assert!(desk.wires().iter().all(|(_, to)| to != "do-c8rt"));
    desk.undo();
    assert_eq!(desk.wires().len(), 6);
    desk.undo();
    assert_eq!(desk.text().unwrap(), first);
    let from = desk.rect("Exit of Start").center();
    desk.drag(from, desk.head("Wait"));
    assert!(
        desk.wires()
            .contains(&("start".to_string(), "wait-h6xs".to_string()))
    );
    assert_eq!(desk.wires().len(), 5);
    desk.undo();
    desk.click_at(desk.head("Wait"), Modifiers::NONE);
    assert_eq!(desk.chosen(), ["wait-h6xs"]);
    desk.click_at(desk.head(DOOR_SHUT), Modifiers::COMMAND);
    desk.click_at(desk.head(WHISPER), Modifiers::COMMAND);
    assert_eq!(desk.chosen(), ["do-c8rt", "do-m2pq", "wait-h6xs"]);
    let zoom = desk.panel().zoom();
    let held = desk.head(DOOR_SHUT);
    desk.drag(held, held + vec2(40.0, 60.0) * zoom);
    assert_eq!(desk.place("wait-h6xs"), [460, 60]);
    assert_eq!(desk.place("do-m2pq"), [660, 60]);
    assert_eq!(desk.place("do-c8rt"), [1120, 120]);
    assert_eq!(desk.place("do-k3f9"), [200, 0]);
    assert_eq!(desk.steps(), ["Move Boxes of door_scare"]);
    desk.undo();
    assert_eq!(desk.text().unwrap(), first);
    let wait = desk.rect("Box Wait");
    desk.drag(
        wait.left_top() + vec2(-4.0, -40.0),
        wait.right_bottom() + vec2(4.0, 8.0),
    );
    assert_eq!(desk.chosen(), ["wait-h6xs"]);
    desk.key(Modifiers::NONE, Key::Delete);
    let graph = desk.graph();
    assert_eq!(graph.functions[SCARE].boxes.len(), 4);
    assert_eq!(desk.wires().len(), 3);
    assert_eq!(desk.steps(), ["Delete Boxes of door_scare"]);
    desk.undo();
    assert_eq!(desk.text().unwrap(), first);
    assert!(desk.steps().is_empty());
}

#[test]
fn boxes_are_copied_pasted_and_doubled_and_a_field_keeps_its_keys() {
    let mut desk = Desk::with_the_panel("copies", Some(SAMPLE));
    let first = desk.text().unwrap();
    desk.click_at(desk.head("Wait"), Modifiers::NONE);
    desk.click_at(desk.head(DOOR_SHUT), Modifiers::COMMAND);
    let chosen: BTreeSet<String> = desk.chosen().into_iter().collect();
    let copied = graph_edits::copy(&desk.graph(), SCARE, &chosen).unwrap();
    desk.paste(&copied);
    let once: BTreeSet<String> = desk.chosen().into_iter().collect();
    desk.paste(&copied);
    let twice: BTreeSet<String> = desk.chosen().into_iter().collect();
    assert_eq!((once.len(), twice.len()), (2, 2));
    assert!(once.is_disjoint(&twice) && once.is_disjoint(&chosen));
    assert_eq!(desk.graph().functions[SCARE].boxes.len(), 9);
    assert_eq!(desk.wires().len(), 7);
    desk.paste("It is locked.");
    assert_eq!(desk.panel().refused(), Some("That is no copy of boxes"));
    assert_eq!(desk.graph().functions[SCARE].boxes.len(), 9);
    desk.key(Modifiers::COMMAND, Key::D);
    assert_eq!(desk.graph().functions[SCARE].boxes.len(), 11);
    assert_eq!(desk.wires().len(), 8);
    assert_eq!(desk.steps().len(), 3);
    for _ in 0..3 {
        desk.undo();
    }
    assert_eq!(desk.text().unwrap(), first);
    desk.click_at(desk.head("Wait"), Modifiers::NONE);
    desk.fill("Wait: seconds", "25");
    desk.key(Modifiers::NONE, Key::Backspace);
    desk.key(Modifiers::NONE, Key::Delete);
    desk.key(Modifiers::NONE, Key::Enter);
    let graph = desk.graph();
    let wait = &graph.functions[SCARE].boxes["wait-h6xs"];
    assert_eq!(wait.step, Step::Wait(Number::Whole(2)));
    assert_eq!(graph.functions[SCARE].boxes.len(), 5);
    desk.fill("Wait: seconds", "soon");
    desk.key(Modifiers::NONE, Key::Enter);
    assert!(
        desk.panel()
            .refused()
            .unwrap()
            .contains("should be a number")
    );
    assert_eq!(desk.steps(), ["Change a Box of door_scare"]);
    desk.click_at(desk.head("Wait"), Modifiers::NONE);
    desk.key(Modifiers::NONE, Key::Home);
    assert!(
        desk.rect("Graph ground")
            .contains_rect(desk.rect(&format!("Box {WHISPER}")))
    );
}

#[test]
fn a_box_whose_object_is_gone_says_so_and_undo_clears_it() {
    let mut desk = Desk::with_the_panel("red", Some(SAMPLE));
    assert!(desk.panel().mistakes_of("do-m2pq").is_empty());
    let project = desk.window.state_mut().project_mut().unwrap();
    let commands = vec![Command::new(&path(LEVEL), Edit::Delete(id(DOOR)))];
    project.run(Author::Person, "Delete", commands).unwrap();
    desk.window.run_steps(4);
    let told = desk.panel().mistakes_of("do-m2pq").join(" ");
    assert!(told.contains(DOOR), "{told}");
    desk.click_at(
        desk.rect("Graph ground").left_top() + vec2(20.0, 20.0),
        Modifiers::NONE,
    );
    desk.undo();
    assert!(desk.panel().mistakes_of("do-m2pq").is_empty());
}

#[test]
fn a_box_that_ran_is_lit_for_half_a_second_and_a_wait_shows_what_is_left() {
    let pair = |id: &str| (SCARE.to_string(), id.to_string());
    let run = |ran: &[&str], waits: &[(&str, u32)]| BoxesRun {
        ran: ran.iter().map(|id| pair(id)).collect(),
        waits: waits
            .iter()
            .map(|(id, ticks)| (SCARE.to_string(), id.to_string(), *ticks))
            .collect(),
    };
    let mut panel = GraphPanel::default();
    panel.take_run(
        Some(run(&["do-k3f9", "wait-h6xs"], &[("wait-h6xs", 90)])),
        10.0,
    );
    assert!(panel.is_lit(SCARE, "do-k3f9") && panel.is_lit(SCARE, "wait-h6xs"));
    assert!(!panel.is_lit(SCARE, "do-m2pq") && !panel.is_lit("other", "do-k3f9"));
    assert_eq!(panel.ticks_left(SCARE, "wait-h6xs"), Some(90));
    panel.take_run(Some(run(&[], &[("wait-h6xs", 66)])), 10.4);
    assert!(panel.is_lit(SCARE, "do-k3f9"));
    assert_eq!(panel.ticks_left(SCARE, "wait-h6xs"), Some(66));
    panel.take_run(Some(run(&["do-m2pq"], &[])), LIT_FOR + 10.1);
    assert!(!panel.is_lit(SCARE, "do-k3f9") && panel.is_lit(SCARE, "do-m2pq"));
    assert_eq!(panel.ticks_left(SCARE, "wait-h6xs"), None);
    panel.take_run(None, 11.0);
    assert!(panel.is_lit(SCARE, "do-m2pq"));
    panel.take_run(None, 12.0);
    assert!(!panel.is_lit(SCARE, "do-m2pq"));
}

fn is_below_the_view(area: &Area) -> bool {
    let holds = |area: &Area, panel: Panel| match area {
        Area::Tabs { panels, .. } => panels.contains(&panel),
        Area::Split { .. } => false,
    };
    match area {
        Area::Tabs { .. } => false,
        Area::Split {
            split,
            first,
            second,
            ..
        } => {
            let here = *split == Split::Stacked
                && holds(first, Panel::Viewport)
                && holds(second, Panel::Graph);
            here || is_below_the_view(first) || is_below_the_view(second)
        }
    }
}

#[test]
fn an_older_layout_gets_the_graph_below_the_view_and_keeps_it_there() {
    let older = Layout::read(&Layout::default().write()).unwrap();
    assert!(!older.write().contains("graph"));
    let with = older.with(Panel::Graph);
    assert!(is_below_the_view(with.docked.as_ref().unwrap()));
    let again = Layout::read(&with.write()).unwrap();
    assert_eq!(again, with);
    let mut desk = Desk::new("layout", Some(SAMPLE));
    assert!(!desk.window.state().is_open(Panel::Graph));
    desk.window.state_mut().open(Panel::Graph);
    desk.window.run_steps(4);
    let kept = desk.window.state().layout();
    assert!(is_below_the_view(kept.docked.as_ref().unwrap()));
    assert!(desk.folder.path().exists());
}

fn median(editor: &mut Screenless) -> f64 {
    for _ in 0..20 {
        editor.frame(Vec::new());
    }
    let mut times: Vec<f64> = (0..200)
        .map(|_| {
            let began = Instant::now();
            editor.frame(Vec::new());
            began.elapsed().as_secs_f64() * 1_000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

fn screenless(folder: &Folder, graphics: &GraphicsDevice, function: &str) -> Screenless {
    let project = OpenProject::open(folder.path()).unwrap();
    let mut editor =
        Screenless::new(graphics, LayoutFile::none(), Some(project), (1600, 900)).unwrap();
    editor.do_not_wait_for_small_pictures();
    editor.app_mut().close(Panel::Terminal);
    editor.app_mut().close(Panel::ContentBrowser);
    editor.app_mut().open(Panel::Graph);
    editor.app_mut().graph_mut().show_function(None, function);
    for _ in 0..6 {
        editor.frame(Vec::new());
    }
    editor
}

#[test]
fn three_hundred_boxes_cost_no_more_than_twenty_eight_empty_frames_and_pictures_are_kept() {
    let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
    let scare = folder("picture", Some(SAMPLE));
    let mut editor = screenless(&scare, &graphics, SCARE);
    let project = editor.app_mut().project_mut().unwrap();
    let commands = vec![Command::new(&path(LEVEL), Edit::Delete(id(DOOR)))];
    project.run(Author::Person, "Delete", commands).unwrap();
    for _ in 0..4 {
        editor.frame(Vec::new());
    }
    let picture = editor.picture().unwrap().to_png().unwrap();
    std::fs::write(kept().join("graph-panel-door-scare.png"), picture).unwrap();
    let values = folder("picture-of-values", Some(WITH_VALUES));
    let editor = screenless(&values, &graphics, SCARE);
    let picture = editor.picture().unwrap().to_png().unwrap();
    std::fs::write(kept().join("graph-panel-values.png"), picture).unwrap();
    let large = folder("many", Some(&many(300)));
    let mut empty = screenless(&large, &graphics, "none");
    let without = median(&mut empty);
    let mut editor = screenless(&large, &graphics, "many");
    let fitted_zoom = editor.app().graph().zoom();
    let fitted = median(&mut editor);
    let picture = editor.picture().unwrap().to_png().unwrap();
    std::fs::write(kept().join("graph-panel-300-boxes.png"), picture).unwrap();
    editor.app_mut().graph_mut().set_zoom(1.0);
    let near = median(&mut editor);
    let picture = editor.picture().unwrap().to_png().unwrap();
    std::fs::write(kept().join("graph-panel-300-boxes-near.png"), picture).unwrap();
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let told = format!(
        "{build} on {}: a frame of the editor without boxes {without:.3} ms, with 300 boxes fitted to the panel at zoom {fitted_zoom:.2} {fitted:.3} ms, at zoom 1.00 {near:.3} ms; the 300 boxes cost {:.3} ms and {:.3} ms (median of 200 frames, layout and shapes, without the graphics card)\n",
        std::env::consts::OS,
        fitted - without,
        near - without,
    );
    let name = format!("frame-times-{build}-{}.txt", std::env::consts::OS);
    std::fs::write(kept().join(name), &told).unwrap();
    std::io::stderr().write_all(told.as_bytes()).unwrap();
    if !cfg!(debug_assertions) {
        let most = without * EMPTY_FRAMES_FOR_300_BOXES;
        assert!(fitted - without < most && near - without < most, "{told}");
    }
}
