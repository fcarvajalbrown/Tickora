#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "shared/hands.rs"]
#[allow(dead_code)]
mod hands;

use std::sync::LazyLock;

use common::Folder;
use egui::viewport::CursorGrab;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, ViewportCommand, vec2};
use hands::{Hands, target};
use tickora_editor::moves::MouseStyle;
use tickora_editor::settings::SettingsFile;

const LEFT: PointerButton = PointerButton::Primary;
const MIDDLE: PointerButton = PointerButton::Middle;
const RIGHT: PointerButton = PointerButton::Secondary;
const HEAD: &str = "mesh-head";

static CELLAR: LazyLock<Folder> = LazyLock::new(|| {
    let folder = Folder::new("steering-cellar");
    cellar::write(folder.path()).unwrap();
    assert!(folder.file(cellar::LEVEL).exists());
    folder
});

fn hands() -> Hands {
    Hands::with(Some(CELLAR.path()), SettingsFile::default(), (1280, 720))
}

fn blender() -> Hands {
    let mut settings = SettingsFile::default();
    settings.change(|settings| settings.mouse = MouseStyle::Blender);
    Hands::with(Some(CELLAR.path()), settings, (1280, 720))
}

fn empty_corner(hands: &Hands) -> Pos2 {
    hands.sight().place.left_top() + vec2(60.0, 60.0)
}

fn moved(from: [f64; 3], to: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|axis| to[axis] - from[axis])
}

fn dot(one: [f64; 3], other: [f64; 3]) -> f64 {
    (0..3).map(|axis| one[axis] * other[axis]).sum()
}

fn away(from: [f64; 3], to: [f64; 3]) -> f64 {
    let way = moved(from, to);
    dot(way, way).sqrt()
}

fn head_place(hands: &Hands) -> [f64; 3] {
    let id = hands.object(HEAD).id().clone();
    let source = hands.app().project().unwrap().source().unwrap();
    let (low, high) = source.extent(&id).unwrap();
    [0, 1, 2].map(|axis| f64::midpoint(low[axis], high[axis]))
}

#[test]
fn the_middle_button_pans_with_the_mouse_and_does_not_turn() {
    let mut hands = hands();
    let before = hands.camera();
    let from = hands.sight().place.center();
    hands.drag(&[MIDDLE], from, vec2(80.0, -40.0));
    let after = hands.camera();
    assert_eq!(after.rotation, before.rotation);
    let [forward, right, up] = before.rotation.axes();
    let way = moved(before.location, after.location);
    assert!(dot(way, right) > 10.0 && dot(way, up) > 5.0, "{way:?}");
    assert!(dot(way, forward).abs() < 1e-6);
    let both = hands.camera().location;
    hands.drag(&[LEFT, RIGHT], from, vec2(80.0, 0.0));
    let way = moved(both, hands.camera().location);
    assert!(dot(way, right) > 10.0, "both buttons pan too: {way:?}");
}

#[test]
fn panning_keeps_pace_with_what_is_under_the_mouse() {
    let mut hands = blender();
    let place = head_place(&hands);
    let from = hands.at(place);
    hands.held = Modifiers::SHIFT;
    hands.drag(&[MIDDLE], from, vec2(100.0, 30.0));
    let shift = hands.at(place) - from;
    let off = (shift - vec2(100.0, 30.0)).length();
    assert!(off < 25.0, "the head went by {shift:?}");
}

#[test]
fn alt_and_the_left_button_orbit_round_the_selection() {
    let mut hands = hands();
    let place = head_place(&hands);
    hands.editor.app_mut().select(Some(target(HEAD)));
    hands.idle(2);
    let (before, seen) = (hands.camera(), hands.at(place));
    hands.held = Modifiers::ALT;
    let corner = empty_corner(&hands);
    hands.drag(&[LEFT], corner, vec2(150.0, 20.0));
    let after = hands.camera();
    let turned = (after.rotation.yaw - before.rotation.yaw).rem_euclid(360.0);
    assert!((turned - 30.0).abs() < 0.1, "{turned}");
    let distance = away(before.location, place);
    assert!((away(after.location, place) - distance).abs() < 0.1);
    assert!((hands.at(place) - seen).length() < 1.0);
    assert_eq!(hands.selected(), Some(target(HEAD)));
    assert!(hands.steps().is_empty(), "nothing was copied");
}

#[test]
fn alt_with_the_right_button_nears_and_with_the_middle_one_slides() {
    let mut hands = hands();
    let place = head_place(&hands);
    hands.editor.app_mut().select(Some(target(HEAD)));
    hands.idle(2);
    let corner = empty_corner(&hands);
    let far = away(hands.camera().location, place);
    hands.held = Modifiers::ALT;
    hands.drag(&[RIGHT], corner, vec2(100.0, 0.0));
    let near = away(hands.camera().location, place);
    assert!(near < far * 0.7 && near > far * 0.5, "{far} to {near}");
    assert!(!hands.shows("Go To"), "a drag opened the menu");
    let before = hands.camera();
    hands.drag(&[MIDDLE], corner, vec2(100.0, 0.0));
    assert_eq!(hands.camera().rotation, before.rotation);
    assert!(away(before.location, hands.camera().location) > 10.0);
}

#[test]
fn a_left_drag_on_nothing_walks_on_the_level_and_turns_and_selects_nothing() {
    let mut hands = hands();
    hands.editor.app_mut().select(Some(target(HEAD)));
    hands.idle(2);
    let before = hands.camera();
    let corner = empty_corner(&hands);
    hands.drag(&[LEFT], corner, vec2(50.0, -100.0));
    let after = hands.camera();
    assert_eq!(after.location[2], before.location[2]);
    assert_eq!(after.rotation.pitch, before.rotation.pitch);
    let turned = (after.rotation.yaw - before.rotation.yaw).rem_euclid(360.0);
    assert!((turned - 10.0).abs() < 0.1);
    let [forward, _, _] = before.rotation.axes();
    let way = moved(before.location, after.location);
    assert!(dot(way, forward) > 50.0, "{way:?}");
    assert_eq!(hands.selected(), Some(target(HEAD)));
    hands.editor.app_mut().view_mut().stand_at(before);
    hands.idle(2);
    hands.click(corner);
    assert_eq!(hands.selected(), None, "a click still lets go");
}

#[test]
fn a_drag_goes_on_past_the_edge_of_the_screen_and_puts_the_pointer_back() {
    let mut hands = hands();
    let from = hands.sight().place.center();
    for button in [MIDDLE, RIGHT] {
        hands.moves(from);
        hands.button(from, button, true);
        let started = hands.does(vec![Event::MouseMoved(vec2(30.0, 0.0))]);
        assert!(started.contains(&ViewportCommand::CursorGrab(CursorGrab::Locked)));
        let before = hands.camera();
        for _ in 0..20 {
            hands.does(vec![Event::MouseMoved(vec2(200.0, 0.0))]);
        }
        assert_ne!(hands.camera(), before);
        let mut ended = Vec::new();
        for _ in 0..1 {
            ended = hands.does(vec![Event::PointerButton {
                pos: from,
                button,
                pressed: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        assert!(ended.contains(&ViewportCommand::CursorGrab(CursorGrab::None)));
        assert!(ended.contains(&ViewportCommand::CursorPosition(from)));
    }
}

#[test]
fn f_brings_the_selection_into_view_and_the_whole_level_without_one() {
    let mut hands = hands();
    let place = head_place(&hands);
    let turn = hands.camera().rotation;
    hands.editor.app_mut().select(Some(target(HEAD)));
    hands.idle(2);
    hands.key(Modifiers::NONE, Key::F);
    let near = away(hands.camera().location, place);
    assert!(near < 200.0, "{near}");
    let aside = hands.at(place) - hands.sight().place.center();
    assert!(aside.length() < 40.0, "{aside:?}");
    hands.keep_picture("framed-object");
    assert_eq!(hands.camera().rotation, turn);
    hands.editor.app_mut().select(None);
    hands.idle(2);
    hands.key(Modifiers::NONE, Key::F);
    hands.keep_picture("framed-level");
    let room = hands.sight().place;
    for object in hands.objects() {
        let at = hands.at(object.at.map(|part| part.to_f64()));
        assert!(room.contains(at), "{} at {at:?}", object.id());
    }
}

#[test]
fn the_wheel_goes_faster_when_everything_is_far() {
    let mut hands = hands();
    let middle = hands.sight().place.center();
    hands.moves(middle);
    let start = hands.camera().location;
    hands.wheel(1.0);
    let near = away(start, hands.camera().location);
    let mut camera = hands.camera();
    let [forward, _, _] = camera.rotation.axes();
    camera.location = [0, 1, 2].map(|axis| start[axis] - forward[axis] * 4000.0);
    hands.editor.app_mut().view_mut().stand_at(camera);
    hands.idle(2);
    hands.wheel(1.0);
    let far = away(camera.location, hands.camera().location);
    assert!(far > near * 4.0, "{near} and {far}");
}

#[test]
fn with_blender_the_middle_button_orbits_pans_and_zooms() {
    let mut hands = blender();
    let from = empty_corner(&hands);
    let before = hands.camera();
    hands.drag(&[MIDDLE], from, vec2(100.0, 0.0));
    let turned = hands.camera();
    assert_ne!(turned.rotation, before.rotation);
    assert_ne!(turned.location, before.location);
    hands.held = Modifiers::CTRL;
    hands.drag(&[MIDDLE], from, vec2(0.0, -80.0));
    let zoomed = hands.camera();
    assert_eq!(zoomed.rotation, turned.rotation);
    let [forward, _, _] = turned.rotation.axes();
    assert!(dot(moved(turned.location, zoomed.location), forward) > 10.0);
}

#[test]
fn the_choice_of_the_mouse_is_kept_between_two_openings() {
    let folder = Folder::new("steering-settings");
    let file = folder.file("deep/editor-settings.json");
    let open = || {
        let settings = SettingsFile::open(&file);
        Hands::with(Some(CELLAR.path()), settings, (1280, 720))
    };
    let mut first = open();
    assert_eq!(first.app().tools().mouse, MouseStyle::Unreal);
    first.choose(&["Edit", "Mouse", "Blender"]);
    assert_eq!(first.app().tools().mouse, MouseStyle::Blender);
    let mut second = open();
    assert_eq!(second.app().tools().mouse, MouseStyle::Blender);
    let recent = second.app().settings().recent().to_vec();
    assert_eq!(recent, [CELLAR.path()]);
    second.choose(&["Edit", "Mouse", "Unreal"]);
    assert_eq!(open().app().tools().mouse, MouseStyle::Unreal);
    std::fs::write(&file, "{").unwrap();
    let broken = open();
    let texts = broken.all_texts();
    assert!(texts.iter().any(|text| text.contains("was not used")));
}
