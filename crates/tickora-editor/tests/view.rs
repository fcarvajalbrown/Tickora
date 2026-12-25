#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "shared/roomy.rs"]
mod roomy;

use std::sync::LazyLock;
use std::time::Duration;

use common::Folder;
use egui::viewport::CursorGrab;
use egui::{
    Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, TouchPhase, Vec2, ViewportCommand,
    ViewportOutput, vec2,
};
use tickora_core::path::AssetPath;
use tickora_editor::layout::{Layout, LayoutFile};
use tickora_editor::look::Look;
use tickora_editor::open::OpenProject;
use tickora_editor::panel::Panel;
use tickora_editor::picture::Screenless;
use tickora_level::{Lens, LevelView, start_camera};
use tickora_project::{Author, Command, Edit, ObjectId};
use tickora_render::{AdapterChoice, Display, GraphicsDevice, Image, Renderer, ViewMode};

const SIZE: (u32, u32) = (1280, 720);
const A_LONG_TIME: Duration = Duration::from_secs(60);

static GRAPHICS: LazyLock<GraphicsDevice> =
    LazyLock::new(|| GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap());
static CELLAR: LazyLock<Folder> = LazyLock::new(|| {
    let folder = Folder::new("view-cellar");
    cellar::write(folder.path()).unwrap();
    folder
});

struct Desk {
    editor: Screenless,
    last: ViewportOutput,
}

impl Desk {
    fn sized(size: (u32, u32)) -> Desk {
        Desk::laid_out(roomy::layout(), size)
    }

    fn laid_out(layout: LayoutFile, size: (u32, u32)) -> Desk {
        let project = OpenProject::open(CELLAR.path()).unwrap();
        let mut editor = Screenless::new(&GRAPHICS, layout, Some(project), size).unwrap();
        editor.app_mut().tools_mut().icons = false;
        editor.app_mut().tools_mut().grid = false;
        let last = editor.frame(Vec::new());
        let mut desk = Desk { editor, last };
        desk.idle(4);
        desk
    }

    fn new() -> Desk {
        Desk::sized(SIZE)
    }

    fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.last = self.editor.frame(Vec::new());
        }
    }

    fn does(&mut self, event: Event) -> Vec<ViewportCommand> {
        self.last = self.editor.frame(vec![event]);
        self.last.commands.clone()
    }

    fn pictures(&self) -> u64 {
        self.editor.app().view().pictures()
    }

    fn eye(&self) -> [f64; 3] {
        self.editor.app().view().camera().unwrap().location
    }

    fn middle(&self) -> Pos2 {
        self.editor.app().view().place().unwrap().center()
    }

    fn button(&mut self, at: Pos2, pressed: bool) -> Vec<ViewportCommand> {
        self.does(Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        })
    }

    fn press(&mut self, at: Pos2) -> Vec<ViewportCommand> {
        self.does(Event::PointerMoved(at));
        self.button(at, true)
    }

    fn key(&mut self, key: Key, pressed: bool) {
        self.does(Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
    }

    fn wheel(&mut self, notches: f32) {
        self.does(Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0.0, notches),
            phase: TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        self.idle(20);
    }

    fn project(&mut self) -> &mut OpenProject {
        self.editor.app_mut().project_mut().unwrap()
    }

    fn delete(&mut self, id: &str) {
        let file = AssetPath::new(cellar::LEVEL).unwrap();
        let edit = Edit::Delete(ObjectId::new(id).unwrap());
        self.project()
            .run(Author::Person, "Delete", vec![Command::new(&file, edit)])
            .unwrap();
    }

    fn seen(&self, scale: f32) -> Image {
        let whole = self.editor.picture().unwrap();
        let place = self.editor.app().view().place().unwrap() * scale;
        let [left, top, right, bottom] = [place.left(), place.top(), place.right(), place.bottom()]
            .map(|side| {
                assert!((side - side.round()).abs() < 1e-2, "{place:?}");
                side.round() as u32
            });
        let pixels = (top..bottom)
            .flat_map(|y| (left..right).map(move |x| (x, y)))
            .flat_map(|(x, y)| whole.pixel(x, y))
            .collect();
        Image::new(right - left, bottom - top, pixels).unwrap()
    }

    fn expected(&self, (width, height): (u32, u32)) -> Image {
        let app = self.editor.app();
        let camera = app.view().camera().unwrap();
        let source = app.project().unwrap().source().unwrap();
        let level = LevelView::new(source, Lens::new(camera, width, height));
        Renderer::on_device(&GRAPHICS)
            .render3(
                level.scene(),
                &camera,
                ViewMode::Lit,
                &Display::default(),
                width,
                height,
            )
            .unwrap()
            .0
    }

    fn check_pixels(&self, scale: f32) {
        let seen = self.seen(scale);
        let expected = self.expected((seen.width, seen.height));
        let last = seen.width - 1;
        let gap = Look::default().colors.gap.to_array();
        let seam = scale.fract() > 0.0 && (0..seen.height).all(|y| seen.pixel(last, y) == gap);
        let differ = (0..seen.height)
            .flat_map(|y| (0..seen.width - u32::from(seam)).map(move |x| (x, y)))
            .filter(|(x, y)| seen.pixel(*x, *y) != expected.pixel(*x, *y))
            .count();
        assert_eq!(
            differ, 0,
            "of {}x{} pixels at {scale}",
            seen.width, seen.height
        );
        let colors: std::collections::BTreeSet<&[u8]> = seen.pixels.chunks(4).collect();
        assert!(colors.len() > 40, "only {} colours", colors.len());
    }
}

fn away(from: [f64; 3], to: [f64; 3]) -> f64 {
    (0..3)
        .map(|i| (from[i] - to[i]).powi(2))
        .sum::<f64>()
        .sqrt()
}

#[test]
fn the_pixels_in_the_panel_are_the_renderers_own() {
    let mut desk = Desk::new();
    desk.check_pixels(1.0);
    let start = {
        let source = desk.editor.app().project().unwrap().source().unwrap();
        start_camera(source.level, source.kinds)
    };
    assert_eq!(desk.editor.app().view().camera(), start);
    for scale in [1.25, 1.5, 1.75, 2.0] {
        desk.editor.set_scale(scale);
        desk.idle(4);
        desk.check_pixels(scale);
    }
}

#[test]
fn a_hundred_idle_frames_draw_the_level_once() {
    let mut desk = Desk::new();
    desk.idle(100);
    assert_eq!(desk.pictures(), 1);
    assert!(desk.last.repaint_delay > A_LONG_TIME);
    let elsewhere = desk.middle() + vec2(30.0, 20.0);
    desk.does(Event::PointerMoved(elsewhere));
    desk.idle(10);
    assert_eq!(desk.pictures(), 1);
}

#[test]
fn a_change_of_the_level_is_drawn_once_and_undo_brings_the_picture_back() {
    let mut desk = Desk::new();
    let before = desk.seen(1.0);
    desk.delete("spot_light-blb3");
    desk.idle(10);
    assert_eq!(desk.pictures(), 2);
    assert_ne!(desk.seen(1.0), before);
    desk.check_pixels(1.0);
    desk.project().undo().unwrap();
    desk.idle(10);
    assert_eq!(desk.pictures(), 3);
    assert_eq!(desk.seen(1.0), before);
    desk.project().redo().unwrap();
    desk.idle(10);
    assert_eq!(desk.pictures(), 4);
    assert!(desk.project().redo().is_none());
    desk.idle(10);
    assert_eq!(desk.pictures(), 4);
}

#[test]
fn a_new_size_is_drawn_once_and_a_huge_panel_is_stretched() {
    let mut desk = Desk::new();
    desk.editor.resize((900, 500));
    desk.idle(10);
    let few = desk.pictures();
    assert!(few <= 3, "{few} pictures for one new size");
    desk.check_pixels(1.0);
    desk.editor.resize((3840, 2160));
    desk.idle(10);
    let place = desk.editor.app().view().place().unwrap();
    assert!(place.width() > 2048.0);
    let seen = desk.seen(1.0);
    let height = u64::from(seen.height) * 2048 / u64::from(seen.width);
    let small = desk.expected((2048, height as u32));
    for (x, y) in [(500, 300), (1024, 600), (1700, 200)] {
        let at =
            |side: u32, of: u32, to: u32| (f64::from(side) / f64::from(of) * f64::from(to)) as u32;
        let big = seen.pixel(
            at(x, small.width, seen.width),
            at(y, small.height, seen.height),
        );
        let near = (0..3).all(|part| big[part].abs_diff(small.pixel(x, y)[part]) < 24);
        assert!(near, "{big:?} at {x},{y} is not {:?}", small.pixel(x, y));
    }
}

#[test]
fn the_right_button_and_a_key_fly_and_letting_go_stops() {
    let mut desk = Desk::new();
    let (start, middle) = (desk.eye(), desk.middle());
    desk.key(Key::W, true);
    desk.idle(5);
    assert_eq!(desk.eye(), start, "it flew without the right button");
    desk.key(Key::W, false);

    assert!(
        desk.press(middle).is_empty(),
        "a press alone took the pointer"
    );
    desk.idle(5);
    assert_eq!((desk.eye(), desk.pictures()), (start, 1));
    desk.key(Key::W, true);
    let grabbed = ViewportCommand::CursorGrab(CursorGrab::Locked);
    assert!(desk.last.commands.contains(&grabbed));
    let first = desk.eye();
    let pictures = desk.pictures();
    desk.idle(10);
    assert!(desk.last.repaint_delay.is_zero());
    let flown = away(first, desk.eye());
    assert!((flown - 300.0).abs() < 1.0, "{flown} cm in one second");
    assert_eq!(desk.pictures(), pictures + 10);
    desk.check_pixels(1.0);

    let commands = desk.button(middle, false);
    assert!(commands.contains(&ViewportCommand::CursorGrab(CursorGrab::None)));
    assert!(commands.contains(&ViewportCommand::CursorPosition(middle)));
    let (landed, pictures) = (desk.eye(), desk.pictures());
    desk.idle(10);
    assert_eq!((desk.eye(), desk.pictures()), (landed, pictures));
    assert!(desk.last.repaint_delay > A_LONG_TIME);
}

#[test]
fn the_mouse_turns_the_camera_only_while_flying() {
    let mut desk = Desk::new();
    let middle = desk.middle();
    let turn = |desk: &Desk| desk.editor.app().view().camera().unwrap().rotation;
    let before = turn(&desk);
    let move_by = Event::MouseMoved(vec2(50.0, 25.0));
    desk.does(move_by.clone());
    assert_eq!(turn(&desk), before);
    desk.press(middle);
    desk.does(move_by);
    let after = turn(&desk);
    let turned = (after.yaw - before.yaw).rem_euclid(360.0);
    assert!((turned - 10.0).abs() < 1e-3, "{turned}");
    assert!((after.pitch - before.pitch + 5.0).abs() < 1e-3);
    desk.check_pixels(1.0);
}

#[test]
fn a_press_outside_the_view_does_not_fly() {
    let mut desk = Desk::new();
    let right = desk.editor.app().view().place().unwrap().right();
    let start = desk.eye();
    assert!(desk.press(Pos2::new(right + 60.0, 300.0)).is_empty());
    let middle = desk.middle();
    desk.does(Event::PointerMoved(middle));
    desk.key(Key::W, true);
    desk.idle(5);
    assert_eq!(desk.eye(), start);
}

#[test]
fn losing_the_window_or_the_panel_gives_the_mouse_back() {
    let free = ViewportCommand::CursorGrab(CursorGrab::None);
    let mut desk = Desk::new();
    let middle = desk.middle();
    desk.press(middle);
    desk.does(Event::MouseMoved(vec2(20.0, 0.0)));
    assert!(desk.does(Event::WindowFocused(false)).contains(&free));
    let start = desk.eye();
    desk.key(Key::W, true);
    desk.idle(5);
    assert_eq!(desk.eye(), start, "it flew on without a new press");
    desk.key(Key::W, false);
    desk.button(middle, false);

    desk.press(middle);
    desk.does(Event::MouseMoved(vec2(20.0, 0.0)));
    assert!(desk.editor.app().view().flying_speed().is_some());
    desk.editor.app_mut().close(Panel::Viewport);
    desk.last = desk.editor.frame(Vec::new());
    assert!(desk.last.commands.contains(&free));
    assert!(desk.editor.app().view().flying_speed().is_none());
}

#[test]
fn the_wheel_moves_forward_and_changes_the_speed_while_flying() {
    let mut desk = Desk::new();
    let (start, middle) = (desk.eye(), desk.middle());
    desk.does(Event::PointerMoved(middle));
    desk.wheel(1.0);
    let forward = away(start, desk.eye());
    assert!(forward > 20.0 && forward < 200.0, "{forward}");
    let here = desk.eye();
    desk.button(middle, true);
    desk.wheel(3.0);
    assert_eq!(desk.eye(), here);
    assert!(desk.editor.app().view().flying_speed().unwrap() > 350.0);
    desk.button(middle, false);
    let outside = Pos2::new(middle.x, 5.0);
    desk.does(Event::PointerMoved(outside));
    desk.wheel(1.0);
    assert_eq!(
        desk.eye(),
        here,
        "the wheel over the menus moved the camera"
    );
}

#[test]
fn a_hidden_view_draws_nothing_and_comes_back_as_it_was() {
    let mut desk = Desk::laid_out(LayoutFile::none(), (1920, 1080));
    let before = desk.seen(1.0);
    desk.editor.app_mut().close(Panel::Viewport);
    desk.delete("spot_light-blb3");
    desk.project().undo();
    desk.idle(5);
    assert_eq!(desk.pictures(), 1);
    desk.editor.app_mut().reset_layout();
    desk.idle(5);
    assert_eq!(desk.editor.app().layout(), Layout::default());
    assert_eq!(desk.seen(1.0), before);
}

#[test]
fn what_is_not_drawn_is_a_warning_and_a_level_without_a_start_is_seen_whole() {
    let folder = Folder::new("no-start");
    cellar::write(folder.path()).unwrap();
    let file = folder.file(cellar::LEVEL);
    let text = std::fs::read_to_string(&file).unwrap();
    let text = text.replace("\"kind\": \"start\"", "\"kind\": \"beacon\"");
    std::fs::write(
        &file,
        text.replace("meshes/creature_head.glb", "meshes/gone.glb"),
    )
    .unwrap();
    let project = OpenProject::open(folder.path()).unwrap();
    let layout = roomy::layout();
    let mut editor = Screenless::new(&GRAPHICS, layout, Some(project), SIZE).unwrap();
    editor.app_mut().tools_mut().icons = false;
    editor.app_mut().tools_mut().grid = false;
    let last = editor.frame(Vec::new());
    let mut desk = Desk { editor, last };
    desk.idle(4);
    let view = desk.editor.app().view();
    let warnings: Vec<String> = view.warnings().iter().map(ToString::to_string).collect();
    assert_eq!(warnings.len(), 4, "{warnings:?}");
    let size = view.place().unwrap().size();
    let lens = Lens::new(view.camera().unwrap(), size.x as u32, size.y as u32);
    let level = desk.editor.app().project().unwrap().level().unwrap();
    for object in level.objects() {
        let seen = lens.see(object.at.map(|part| part.to_f64())).unwrap();
        let inside = Pos2::new(seen.at[0] as f32, seen.at[1] as f32);
        let room = egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(size.x, size.y));
        assert!(room.contains(inside), "{} at {inside}", object.id());
    }
    desk.check_pixels(1.0);
}
