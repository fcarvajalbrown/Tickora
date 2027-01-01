use egui::{
    Align2, Button, Color32, FontFamily, FontId, Painter, Pos2, Rect, Response, RichText, Ui,
};
use egui_phosphor::regular as sign;

use crate::content::Sort;
use crate::look;

pub const FONT: &str = "Phosphor";
pub const SAVE: &str = sign::FLOPPY_DISK;
pub const UNDO: &str = sign::ARROW_U_UP_LEFT;
pub const REDO: &str = sign::ARROW_U_UP_RIGHT;
pub const MOVE: &str = sign::ARROWS_OUT_CARDINAL;
pub const TURN: &str = sign::ARROWS_CLOCKWISE;
pub const SIZE: &str = sign::RESIZE;
pub const WORLD: &str = sign::GLOBE_SIMPLE;
pub const OBJECT: &str = sign::CUBE;
pub const PLACE_STEPS: &str = sign::MAGNET;
pub const ANGLE_STEPS: &str = sign::ANGLE;
pub const SCALE_STEPS: &str = sign::ARROWS_OUT_SIMPLE;
pub const LIT: &str = sign::SUN;
pub const UNLIT: &str = sign::SUN_DIM;
pub const GRID: &str = sign::GRID_FOUR;
pub const MARKS: &str = sign::MAP_PIN;
pub const REMOVE: &str = sign::X;
pub const SEEN: &str = sign::EYE;
pub const HIDDEN: &str = sign::EYE_CLOSED;
pub const PLAY: &str = sign::PLAY;
pub const PLAY_APART: &str = sign::APP_WINDOW;
pub const STOP: &str = sign::STOP;
pub const OPEN: &str = sign::CARET_DOWN;
pub const CLOSED: &str = sign::CARET_RIGHT;
pub const RESET: &str = sign::ARROW_COUNTER_CLOCKWISE;
pub const SEARCH: &str = sign::MAGNIFYING_GLASS;
pub const WARNING: &str = sign::WARNING;
pub const FOLDER: &str = sign::FOLDER;
pub const OPEN_FOLDER: &str = sign::FOLDER_OPEN;
pub const TERMINAL: &str = sign::TERMINAL;
pub const ADD: &str = sign::PLUS;
pub const HEAR: &str = sign::SPEAKER_HIGH;
pub const POINT_AT: &str = sign::CROSSHAIR_SIMPLE;
pub const EARLIER: &str = sign::CARET_UP;
pub const CLOSE: &str = sign::X;

pub fn of_kind(kind: &str) -> &'static str {
    match kind {
        "mesh" => sign::CUBE,
        "animated_mesh" => sign::PERSON_SIMPLE_WALK,
        "point_light" => sign::LIGHTBULB,
        "spot_light" => sign::LAMP_PENDANT,
        "decal" => sign::DROP,
        "area" => sign::BOUNDING_BOX,
        "start" => sign::FLAG,
        "exit" => sign::SIGN_OUT,
        "arrival" => sign::SIGN_IN,
        "save_place" => sign::FLOPPY_DISK,
        "checkpoint" => sign::FLAG_CHECKERED,
        "prefab" => sign::PACKAGE,
        "item" => sign::BACKPACK,
        "door" => sign::DOOR,
        "key" => sign::KEY,
        "note" => sign::NOTE,
        "sound" => sign::SPEAKER_HIGH,
        "trigger" => sign::TARGET,
        "echo_zone" => sign::BROADCAST,
        "water" => sign::WAVES,
        "stick_area" => sign::MAGNET,
        "zoom_area" => sign::MAGNIFYING_GLASS_PLUS,
        "rope" => sign::LINK,
        "rail" => sign::PATH,
        "cart" => sign::TRAIN_SIMPLE,
        "trolley" => sign::SHOPPING_CART_SIMPLE,
        "creature" => sign::GHOST,
        "particles" => sign::SPARKLE,
        "hiding_spot" => sign::EYE_SLASH,
        "no_go_area" => sign::PROHIBIT,
        "path_node" => sign::FOOTPRINTS,
        "lamp_oil" => sign::DROP,
        "light_box" => sign::BOUNDING_BOX,
        "loose_thing" => sign::HAND_GRABBING,
        "drawer" => sign::TRAY,
        "lid" => sign::TREASURE_CHEST,
        "ladder" => sign::LADDER,
        "ledge" => sign::STEPS,
        "lift" => sign::ELEVATOR,
        "lever" => sign::JOYSTICK,
        "wheel" => sign::STEERING_WHEEL,
        "box_shape" => sign::CUBE,
        "wedge_shape" => sign::TRIANGLE,
        "stair_shape" => sign::STAIRS,
        "cylinder_shape" => sign::CYLINDER,
        _ => sign::QUESTION,
    }
}

pub fn of_file(sort: Sort) -> &'static str {
    match sort {
        Sort::Level => sign::MAP_TRIFOLD,
        Sort::Mesh => sign::CUBE,
        Sort::Texture => sign::IMAGE,
        Sort::Material => sign::PAINT_BRUSH,
        Sort::Sound => sign::SPEAKER_HIGH,
        Sort::Item => sign::BACKPACK,
        Sort::Meter => sign::GAUGE,
    }
}

pub fn family() -> FontFamily {
    FontFamily::Name(FONT.into())
}

pub fn text(icon: &str, size: f32) -> RichText {
    RichText::new(icon).family(family()).size(size)
}

pub fn draw(painter: &Painter, centre: Pos2, size: f32, icon: &str, color: Color32) -> Rect {
    let font = FontId::new(size.max(1.0), family());
    painter.text(centre, Align2::CENTER_CENTER, icon, font, color)
}

pub fn name(ui: &Ui, response: &Response, name: &str) {
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(name));
}

pub fn button(ui: &Ui, icon: &str) -> Button<'static> {
    Button::new(text(icon, look::of(ui.ctx()).sizes.icon))
}
