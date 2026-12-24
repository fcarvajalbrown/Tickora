#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;

use std::sync::LazyLock;

use common::Folder;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use tickora_editor::fields::Target;
use tickora_editor::handles::{Grip, Handle};
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::panel::Panel;
use tickora_editor::picture::Screenless;
use tickora_editor::sight::Sight;
use tickora_editor::tools::{Axes, Tool};
use tickora_project::{Author, Command, Edit, Field, Hundredths, Object, ObjectId, Value};
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::{AdapterChoice, GraphicsDevice, PerspectiveCamera, Rotator};

const FLASK: &str = "mesh-flsk";
const HEAD: &str = "mesh-head";
const AREA: &str = "area-ara5";
const LIGHT: &str = "point_light-cld4";

static GRAPHICS: LazyLock<GraphicsDevice> =
    LazyLock::new(|| GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap());
static CELLAR: LazyLock<Folder> = LazyLock::new(|| {
    let folder = Folder::new("select-cellar");
    cellar::write(folder.path()).unwrap();
    assert!(folder.file(cellar::LEVEL).exists());
    folder
});

struct Desk {
    editor: Screenless,
    held: Modifiers,
}

fn target(id: &str) -> Target {
    Target::Object(ObjectId::new(id).unwrap())
}

fn hundredths(numbers: [f64; 3]) -> [Hundredths; 3] {
    numbers.map(|number| Hundredths::nearest(number).unwrap())
}

impl Desk {
    fn new() -> Desk {
        Desk::sized((1280, 720))
    }

    fn sized(size: (u32, u32)) -> Desk {
        let project = OpenProject::open(CELLAR.path()).unwrap();
        let layout = LayoutFile::none();
        let mut editor = Screenless::new(&GRAPHICS, layout, Some(project), size).unwrap();
        let turn = Rotator::new(-16.0, -39.0, 0.0);
        let camera = PerspectiveCamera::new([-420.0, 330.0, 230.0], turn, DEFAULT_FOV).unwrap();
        editor.app_mut().view_mut().stand_at(camera);
        let mut desk = Desk {
            editor,
            held: Modifiers::NONE,
        };
        desk.idle(4);
        desk
    }

    fn with(id: &str, tool: Tool) -> Desk {
        let mut desk = Desk::new();
        desk.editor.app_mut().select(Some(target(id)));
        let tools = desk.editor.app_mut().tools_mut();
        tools.tool = tool;
        for snap in [&mut tools.place, &mut tools.angle, &mut tools.scale] {
            snap.on = false;
        }
        desk.idle(2);
        desk
    }

    fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.does(Vec::new());
        }
    }

    fn does(&mut self, mut events: Vec<Event>) {
        events.insert(0, Event::ModifiersChanged(self.held));
        self.editor.frame(events);
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.does(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: self.held,
        }]);
    }

    fn click(&mut self, at: Pos2) {
        self.does(vec![Event::PointerMoved(at)]);
        self.button(at, true);
        self.button(at, false);
        self.idle(2);
    }

    fn pull(&mut self, from: Pos2, to: Pos2) {
        self.does(vec![Event::PointerMoved(from)]);
        self.button(from, true);
        self.does(vec![Event::PointerMoved(from + (to - from) * 0.4)]);
        self.does(vec![Event::PointerMoved(to)]);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.pull(from, to);
        self.button(to, false);
        self.idle(3);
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
        self.idle(2);
    }

    fn put(&mut self, id: &str, at: [f64; 3]) {
        let project = self.editor.app_mut().project_mut().unwrap();
        let change = Edit::Change(ObjectId::new(id).unwrap(), Field::At(hundredths(at)));
        let command = Command::new(&project.file().clone(), change);
        project.run(Author::Agent, "Put", vec![command]).unwrap();
    }

    fn sight(&self) -> Sight {
        self.editor.app().view().sight().unwrap()
    }

    fn selected(&self) -> Option<Target> {
        self.editor.app().selected().cloned()
    }

    fn project(&self) -> &OpenProject {
        self.editor.app().project().unwrap()
    }

    fn text(&self) -> String {
        self.project().level().unwrap().write()
    }

    fn object(&self, id: &str) -> Object {
        let level = self.project().level().unwrap();
        level.object(&ObjectId::new(id).unwrap()).unwrap().clone()
    }

    fn shown(&self, id: &str) -> Object {
        let level = self.project().source().unwrap().level;
        level.object(&ObjectId::new(id).unwrap()).unwrap().clone()
    }

    fn steps(&self) -> Vec<String> {
        let done = self.project().project().done();
        done.map(|step| step.name().to_string()).collect()
    }

    fn handle(&self, id: &str) -> Handle {
        let object = self.object(id);
        let app = self.editor.app();
        let kinds = self.project().project().kinds();
        Handle::of(&[&object], app.tools(), kinds).unwrap()
    }

    fn along(&self, id: &str, axis: usize, distance: f64) -> Pos2 {
        let handle = self.handle(id);
        let at = [0, 1, 2].map(|part| handle.origin[part] + handle.axes[axis][part] * distance);
        self.sight().point(at).unwrap()
    }

    fn grab(&self, id: &str, axis: usize) -> (Pos2, f64) {
        let origin = self.handle(id).origin;
        let out = self.sight().centimetres(origin, 65.0).unwrap();
        let at = self.along(id, axis, out);
        let grip = self.handle(id).grip_at(&self.sight(), at);
        assert_eq!(grip, Some(Grip::Axis(axis)));
        (at, out)
    }

    fn on_flask(&self) -> Pos2 {
        self.sight().point([-60.0, 60.0, 12.0]).unwrap()
    }
}

#[test]
fn a_click_selects_what_is_drawn_there_and_a_click_on_nothing_clears_it() {
    let mut desk = Desk::new();
    let nothing = desk.sight().place.left_top() + vec2(20.0, 20.0);
    desk.click(desk.on_flask());
    assert_eq!(desk.selected(), Some(target(FLASK)));
    desk.click(nothing);
    assert_eq!(desk.selected(), None);
    let light = desk.sight().point([-150.0, 150.0, 60.0]).unwrap();
    desk.click(light);
    assert_eq!(desk.selected(), Some(target(LIGHT)));
    desk.held = Modifiers::COMMAND;
    desk.click(nothing);
    let crates = desk.sight().point([100.0, -100.0, 60.0]).unwrap();
    desk.click(crates);
    assert_eq!(desk.selected(), Some(target("mesh-crts")));
    assert!(desk.editor.app().selection().contains(&target(LIGHT)));
    desk.click(light);
    assert!(!desk.editor.app().selection().contains(&target(LIGHT)));
    assert!(desk.steps().is_empty());
}

#[test]
fn a_click_finds_the_object_in_a_stretched_picture() {
    let mut desk = Desk::sized((3840, 2160));
    assert!(desk.sight().place.width() > desk.sight().lens.width as f32);
    desk.click(desk.on_flask());
    assert_eq!(desk.selected(), Some(target(FLASK)));
}

#[test]
fn a_dragged_arrow_moves_the_object_by_that_much_in_one_step() {
    for (axis, by) in [(0, 45.0), (1, -30.0), (2, 62.5)] {
        let mut desk = Desk::with(HEAD, Tool::Move);
        let before = desk.text();
        let (from, out) = desk.grab(HEAD, axis);
        let to = desk.along(HEAD, axis, out + by);
        let mut wanted = [-60.0, -20.0, 125.0];
        wanted[axis] += by;
        desk.pull(from, to);
        desk.idle(2);
        let near = |object: Object| {
            for (found, wanted) in object.at.iter().zip(wanted) {
                let off = found.to_f64() - wanted;
                assert!(off.abs() < 0.05, "axis {axis}: {:?}", object.at);
            }
        };
        near(desk.shown(HEAD));
        assert!(desk.editor.app().view().is_dragging());
        assert_eq!(desk.text(), before, "it changed before the button was up");
        desk.button(to, false);
        desk.idle(3);
        near(desk.object(HEAD));
        assert_eq!(desk.steps(), ["Move Head"]);
        assert_eq!(desk.selected(), Some(target(HEAD)));
        desk.press(Modifiers::COMMAND, Key::Z);
        assert_eq!(desk.text(), before);
    }
}

#[test]
fn steps_end_on_the_grid_of_the_world() {
    let mut desk = Desk::with(HEAD, Tool::Move);
    desk.editor.app_mut().tools_mut().place.on = true;
    desk.idle(1);
    let (from, out) = desk.grab(HEAD, 2);
    desk.drag(from, desk.along(HEAD, 2, out + 33.0));
    assert_eq!(desk.object(HEAD).at, hundredths([-60.0, -20.0, 160.0]));
}

#[test]
fn the_axes_of_the_object_lead_when_they_are_chosen() {
    let mut desk = Desk::with(FLASK, Tool::Move);
    desk.editor.app_mut().tools_mut().axes = Axes::Object;
    desk.editor.app_mut().tools_mut().place.on = true;
    desk.idle(1);
    let (from, out) = desk.grab(FLASK, 0);
    desk.drag(from, desk.along(FLASK, 0, out + 41.0));
    let (sin, cos) = 35.5f64.to_radians().sin_cos();
    let wanted = hundredths([-60.0 + 40.0 * cos, 60.0 + 40.0 * sin, 0.0]);
    assert_eq!(desk.object(FLASK).at, wanted);
}

#[test]
fn a_flat_square_moves_along_two_axes() {
    let mut desk = Desk::with(HEAD, Tool::Move);
    let origin = desk.handle(HEAD).origin;
    let out = desk.sight().centimetres(origin, 29.0).unwrap();
    let at = |x: f64, y: f64| {
        let place = [origin[0] + out + x, origin[1] + out + y, origin[2]];
        desk.sight().point(place).unwrap()
    };
    let (from, to) = (at(0.0, 0.0), at(40.0, -25.0));
    let grip = desk.handle(HEAD).grip_at(&desk.sight(), from);
    assert_eq!(grip, Some(Grip::Plane(2)));
    desk.drag(from, to);
    let at = desk.object(HEAD).at.map(Hundredths::to_f64);
    assert!((at[0] + 20.0).abs() < 0.05 && (at[1] + 45.0).abs() < 0.05);
    assert_eq!(at[2], 125.0);
}

#[test]
fn a_ring_turns_the_object_the_way_it_is_pulled() {
    let mut desk = Desk::with(FLASK, Tool::Turn);
    desk.editor.app_mut().tools_mut().angle.on = true;
    desk.idle(1);
    let handle = desk.handle(FLASK);
    let radius = desk.sight().centimetres(handle.origin, 90.0).unwrap();
    let on_ring = |degrees: f64| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let [x, y, z] = handle.origin;
        let at = [x + radius * cos, y + radius * sin, z];
        desk.sight().point(at).unwrap()
    };
    let from = on_ring(143.0);
    assert_eq!(handle.grip_at(&desk.sight(), from), Some(Grip::Ring(2)));
    let way = (on_ring(144.0) - on_ring(142.0)).normalized();
    let points = 90.0 * 28.0f32.to_radians();
    desk.drag(from, from + way * points);
    let flask = desk.object(FLASK);
    assert_eq!(flask.turn, hundredths([0.0, 65.5, 0.0]));
    assert_eq!(flask.at, hundredths([-60.0, 60.0, 0.0]));
    assert_eq!(desk.steps(), ["Turn Flask"]);
}

#[test]
fn a_mesh_grows_evenly_and_an_area_on_the_side_that_is_pulled() {
    let mut desk = Desk::with(HEAD, Tool::Size);
    desk.editor.app_mut().tools_mut().scale.on = true;
    desk.idle(1);
    let from = desk.sight().point(desk.handle(HEAD).origin).unwrap();
    let further = vec2(1.0, -1.0).normalized() * 90.0;
    desk.drag(from, from + further);
    let kinds = desk.project().project().kinds();
    let head = desk.object(HEAD);
    let double = Value::Fixed(Hundredths::nearest(2.5).unwrap());
    assert_eq!(head.get(kinds, "scale"), Some(&double));
    assert_eq!(desk.steps(), ["Size Head"]);

    let mut desk = Desk::with(AREA, Tool::Size);
    desk.editor.app_mut().tools_mut().place.on = true;
    desk.idle(1);
    let (from, out) = desk.grab(AREA, 2);
    desk.drag(from, desk.along(AREA, 2, out + 21.0));
    let kinds = desk.project().project().kinds();
    let size = Value::Vector(hundredths([200.0, 100.0, 140.0]));
    assert_eq!(desk.object(AREA).get(kinds, "size"), Some(&size));
}

#[test]
fn escape_and_a_closed_view_drop_the_drag() {
    let mut desk = Desk::with(HEAD, Tool::Move);
    let before = desk.text();
    let (from, out) = desk.grab(HEAD, 2);
    let to = desk.along(HEAD, 2, out + 50.0);
    desk.pull(from, to);
    desk.press(Modifiers::NONE, Key::Escape);
    assert!(!desk.editor.app().view().is_dragging());
    assert_eq!(desk.shown(HEAD), desk.object(HEAD));
    desk.button(to, false);
    desk.pull(from, to);
    desk.editor.app_mut().close(Panel::Viewport);
    desk.idle(2);
    assert!(!desk.editor.app().view().is_dragging());
    desk.button(to, false);
    assert_eq!(desk.text(), before);
    assert!(desk.steps().is_empty());
}

#[test]
fn dragging_with_alt_leaves_the_object_and_moves_a_copy() {
    let mut desk = Desk::with(HEAD, Tool::Move);
    let first = desk.object(HEAD);
    let (from, out) = desk.grab(HEAD, 0);
    let to = desk.along(HEAD, 0, out + 40.0);
    desk.held = Modifiers::ALT;
    desk.drag(from, to);
    assert_eq!(desk.object(HEAD), first);
    let Some(Target::Object(id)) = desk.selected() else {
        panic!("nothing is selected");
    };
    assert_ne!(id.as_str(), HEAD);
    let copy = desk.object(id.as_str());
    assert!((copy.at[0].to_f64() + 20.0).abs() < 0.05);
    assert_eq!((copy.turn, copy.settings()), (first.turn, first.settings()));
    assert_eq!(desk.steps(), ["Copy Head"]);
}

#[test]
fn several_objects_move_copy_and_go_together_in_one_step_each() {
    let mut desk = Desk::with(LIGHT, Tool::Move);
    let first = desk.text();
    desk.held = Modifiers::COMMAND;
    desk.click(desk.on_flask());
    desk.held = Modifiers::NONE;
    let (from, out) = desk.grab(FLASK, 2);
    desk.drag(from, desk.along(FLASK, 2, out + 30.0));
    let rose = |id: &str| desk.object(id).at[2].to_f64();
    assert!((rose(FLASK) - 30.0).abs() < 0.05 && (rose(LIGHT) - 90.0).abs() < 0.05);
    let count = |desk: &Desk| desk.project().level().unwrap().objects().len();
    let all = count(&desk);
    desk.press(Modifiers::COMMAND, Key::D);
    assert_eq!(count(&desk), all + 2);
    desk.press(Modifiers::NONE, Key::Delete);
    assert_eq!(count(&desk), all);
    let names = ["Move 2 objects", "Copy 2 objects", "Delete 2 objects"];
    assert_eq!(desk.steps(), names);
    for _ in names {
        desk.press(Modifiers::COMMAND, Key::Z);
    }
    assert_eq!(desk.text(), first);
}

#[test]
fn end_drops_an_object_to_the_floor_in_one_step() {
    let mut desk = Desk::with(FLASK, Tool::Move);
    desk.press(Modifiers::NONE, Key::End);
    let rest = desk.object(FLASK).at;
    let (from, out) = desk.grab(FLASK, 2);
    desk.drag(from, desk.along(FLASK, 2, out + 80.0));
    assert_ne!(desk.object(FLASK).at, rest);
    let steps = desk.steps().len();
    desk.press(Modifiers::NONE, Key::End);
    assert_eq!(desk.object(FLASK).at, rest);
    assert_eq!(desk.steps().len(), steps + 1);
    assert_eq!(desk.steps().last().unwrap(), "Drop Flask to the floor");
}

#[test]
fn the_keys_choose_the_handles_and_a_selection_costs_no_picture() {
    let mut desk = Desk::with(HEAD, Tool::Move);
    let pictures = desk.editor.app().view().pictures();
    for (key, tool) in [
        (Key::E, Tool::Turn),
        (Key::R, Tool::Size),
        (Key::W, Tool::Move),
    ] {
        desk.press(Modifiers::NONE, key);
        assert_eq!(desk.editor.app().tools().tool, tool);
    }
    let with = desk.editor.picture().unwrap();
    desk.press(Modifiers::NONE, Key::G);
    assert_ne!(desk.editor.picture().unwrap(), with, "the icons stayed");
    desk.idle(20);
    assert_eq!(desk.editor.app().view().pictures(), pictures);
}

#[test]
fn an_icon_behind_a_wall_is_not_drawn() {
    let mut desk = Desk::new();
    let light = ObjectId::new(LIGHT).unwrap();
    let seen = |desk: &Desk| desk.editor.app().view().icons().any(|id| *id == light);
    assert!(seen(&desk));
    let turn = Rotator::new(0.0, 160.0, 0.0);
    let behind = PerspectiveCamera::new([600.0, -123.0, 60.0], turn, DEFAULT_FOV).unwrap();
    desk.editor.app_mut().view_mut().stand_at(behind);
    desk.idle(2);
    assert!(desk.sight().point([-150.0, 150.0, 60.0]).is_some());
    assert!(!seen(&desk));
}

#[test]
fn a_stack_that_is_dropped_stays_a_stack() {
    let mut desk = Desk::with("mesh-crts", Tool::Move);
    desk.put("mesh-crts", [100.0, -100.0, 90.0]);
    desk.put(FLASK, [100.0, -100.0, 400.0]);
    desk.press(Modifiers::NONE, Key::End);
    desk.editor.app_mut().select(Some(target(FLASK)));
    desk.press(Modifiers::NONE, Key::End);
    let one_by_one = [desk.object("mesh-crts").at, desk.object(FLASK).at];
    assert!(one_by_one[1][2].to_f64() > 50.0, "{one_by_one:?}");
    desk.put("mesh-crts", [100.0, -100.0, 90.0]);
    desk.put(FLASK, [100.0, -100.0, 400.0]);
    desk.held = Modifiers::COMMAND;
    let crates = desk.sight().point([100.0, -100.0, 140.0]).unwrap();
    desk.click(crates);
    assert_eq!(desk.selected(), Some(target("mesh-crts")));
    desk.press(Modifiers::NONE, Key::End);
    assert_eq!(desk.steps().last().unwrap(), "Drop 2 objects to the floor");
    let together = [desk.object("mesh-crts").at, desk.object(FLASK).at];
    assert_eq!(together, one_by_one);
}

#[test]
fn a_change_by_someone_else_ends_the_drag() {
    let mut desk = Desk::with(HEAD, Tool::Move);
    let (from, out) = desk.grab(HEAD, 2);
    let to = desk.along(HEAD, 2, out + 50.0);
    desk.pull(from, to);
    desk.put(HEAD, [0.0, 0.0, 50.0]);
    desk.idle(1);
    desk.button(to, false);
    desk.idle(2);
    assert_eq!(desk.object(HEAD).at, hundredths([0.0, 0.0, 50.0]));
    assert_eq!(desk.steps(), ["Put"]);
}
