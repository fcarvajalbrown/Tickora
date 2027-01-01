use std::rc::Rc;

use tickora_project::{ANIMATED_MESH, Kinds, Level, Object, ObjectId, PARTICLES, Value};

use crate::plan::Plan;
use crate::stages::{Objects, Setup};

const OF_EVERY_LIGHT: [&str; 10] = [
    "attenuation_radius",
    "by_hand",
    "color",
    "fade",
    "flicker",
    "fov",
    "goes_out_in_water",
    "hangs",
    "intensity",
    "wire_length",
];
const OF_EVERY_ANIMATED_MESH: [&str; 14] = [
    "animation",
    "animation_2",
    "animation_3",
    "fade",
    "loop",
    "loop_2",
    "loop_3",
    "mark",
    "mark_2",
    "mark_3",
    "scale",
    "speed",
    "speed_2",
    "speed_3",
];
const OF_EVERY_EMITTER: [&str; 30] = [
    "amount",
    "burst",
    "catches_light",
    "color",
    "color_at_end",
    "direction",
    "drag",
    "fades_in",
    "fades_out",
    "glow",
    "glow_at_end",
    "gravity",
    "hides",
    "life",
    "look",
    "opacity",
    "pause",
    "seed",
    "seen_to",
    "size",
    "soft",
    "speed",
    "spin",
    "spread",
    "stretch",
    "sway",
    "uneven",
    "width",
    "width_at_end",
    "wind",
];
const OF_EVERY_WATER: [&str; 14] = [
    "clear_to",
    "color",
    "creatures_wade_to",
    "follows",
    "level",
    "louder",
    "low_level",
    "moves_at",
    "reflects",
    "size",
    "slows",
    "splash_sound",
    "step_sound",
    "waves",
];
const OPENS_BY: &str = "opens_by";
const DRAG: &str = "drag";
const NAME: &str = "name";
const PLACE: &str = "place";
const TURN: &str = "turn";
pub const STEPS: &str = "steps";
pub const IS_NEW: &str = "is_new";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waits {
    pub object: Option<ObjectId>,
    pub what: Vec<String>,
}

pub(crate) fn acts_at_once(kind: &str, setting: &str) -> bool {
    let settings: &[&str] = match kind {
        "door" => &[
            "creature",
            "holds_for",
            "key",
            "locked_text",
            "loudness",
            "opens_by",
            "swing_time",
        ],
        "drawer" | "lid" => &["loudness"],
        "ladder" => &["height", "loudness", "width"],
        "ledge" => &["depth", "height", "loudness", "width"],
        "lever" => &["locked_text", "loudness", "springs_back", "sticks"],
        "lift" => &["called_by", "gain", "loudness", "speed"],
        "water" => &OF_EVERY_WATER,
        "stick_area" => &[
            "fits",
            "fits_named",
            "in_sound",
            "lets_out",
            "loudness",
            "out_sound",
            "size",
            "time",
            "turns",
        ],
        "zoom_area" => &[
            "distance",
            "item",
            "lasts",
            "look_distance",
            "look_time",
            "looks_around",
            "prompt",
            "size",
            "starts_by",
            "takes_it",
            "time",
            "uses_by",
            "view_width",
            "walking_leaves",
        ],
        "rope" => &[
            "by_hand",
            "color",
            "cuts_at",
            "gives",
            "look",
            "loudness",
            "material",
            "runs_back",
            "slows",
            "thickness",
            "wind_sound",
            "winds_at",
        ],
        "rail" => &[
            "drawn",
            "gauge",
            "loudness",
            "rail_material",
            "sleeper_material",
        ],
        "cart" => &[
            "brakes", "by_hand", "fastest", "loudness", "material", "shove", "slows", "weight",
        ],
        "trolley" => &["can_be_held", "grips", "loudness", "material", "rolls"],
        "wheel" => &["locked_text", "loudness"],
        "echo_zone" => &[
            "amount", "delay", "dullness", "fade", "priority", "ring", "size",
        ],
        "exit" => &["ending", "leave_by", "locked_text", "prompt", "size"],
        "hiding_spot" => &[
            "breath",
            "eyes",
            "lets_out",
            "looked_into",
            "looked_into_within",
            "looks_around",
            "looks_up",
            "loudness",
            "prompt",
            "seen_within",
            "size",
        ],
        "path_node" => &["next", "waits"],
        "key" => &["label", "loudness", "used_up"],
        "loose_thing" => &[
            "break_loudness",
            "break_sound",
            "breaks",
            "breaks_at",
            "can_be_held",
            "contains",
            "creature_breaks",
            "holds_for",
            "leaves",
            "loudness",
            "moves_for",
            "piece_size",
            "pieces",
            "pieces_fly",
        ],
        "note" => &["stays", "text", "title"],
        ANIMATED_MESH => &OF_EVERY_ANIMATED_MESH,
        PARTICLES => &OF_EVERY_EMITTER,
        "sound" => &["loop", "loudness", "reach", "speech", "subtitle", "volume"],
        "trigger" => &[
            "look_distance",
            "look_time",
            "message",
            "prompt",
            "size",
            "who",
        ],
        "point_light" | "spot_light" => &OF_EVERY_LIGHT,
        "creature" => &[
            "catch_ends",
            "catches_at",
            "ending",
            "gives_up_after",
            "hears_to",
            "hunt_speed",
            "keeps_to_path",
            "path",
            "prowl_speed",
            "search_speed",
            "sees_dark_to",
            "sees_lit_to",
            "sees_wide",
        ],
        "lamp_oil" => &["loudness", "seconds"],
        "save_place" => &["times"],
        "checkpoint" => &["once", "size"],
        _ => &[],
    };
    settings.contains(&setting)
}

pub(crate) fn came_later(kind: &str, setting: &str) -> bool {
    kind == "loose_thing"
        && [
            "broken_model",
            "fixed",
            "piece_model",
            "piece_model_2",
            "piece_model_3",
        ]
        .contains(&setting)
}

fn needs_another_body(setting: &str, now: Option<&Value>, wanted: &Value) -> bool {
    let is_dragged = |value: &Value| matches!(value, Value::Text(text) if text == DRAG);
    setting == OPENS_BY && now.is_some_and(is_dragged) != is_dragged(wanted)
}

pub(crate) fn moves_at_once(kind: &str) -> bool {
    matches!(
        kind,
        ANIMATED_MESH
            | "checkpoint"
            | "echo_zone"
            | "exit"
            | "hiding_spot"
            | "ladder"
            | "ledge"
            | PARTICLES
            | "path_node"
            | "sound"
            | "stick_area"
            | "trigger"
            | "water"
            | "zoom_area"
    )
}

fn take(now: &mut Object, wanted: &Object, kinds: &Kinds, is_live: bool) -> Vec<String> {
    let mut waits = Vec::new();
    let base = wanted.base_kind(kinds).to_string();
    if is_live {
        now.name.clone_from(&wanted.name);
        let _ = now.set_on(wanted.on().to_vec());
    }
    if is_live && moves_at_once(&base) {
        (now.at, now.turn) = (wanted.at, wanted.turn);
    }
    if now.name != wanted.name {
        waits.push(NAME.to_string());
    }
    if now.on() != wanted.on() {
        waits.push(STEPS.to_string());
    }
    if now.at != wanted.at {
        waits.push(PLACE.to_string());
    }
    if now.turn != wanted.turn {
        waits.push(TURN.to_string());
    }
    let settings = kinds.get(wanted.kind()).into_iter();
    for setting in settings.flat_map(|kind| kind.settings()) {
        let name = setting.name.as_str();
        let value: Option<Value> = wanted.get(kinds, name).cloned();
        if now.get(kinds, name) == value.as_ref() {
            continue;
        }
        let is_another = value
            .as_ref()
            .is_some_and(|it| needs_another_body(name, now.get(kinds, name), it));
        let is_taken = match value {
            Some(value) if is_live && !is_another && acts_at_once(&base, name) => {
                now.set(kinds, name, value).is_ok()
            }
            _ => false,
        };
        if !is_taken {
            waits.push(name.to_string());
        }
    }
    waits
}

pub fn taken_while_playing(now: &Level, wanted: &Level, kinds: &Kinds) -> (Level, Vec<Waits>) {
    compared(now, wanted, kinds, true)
}

pub fn waiting(now: &Level, wanted: &Level, kinds: &Kinds) -> Vec<Waits> {
    compared(now, wanted, kinds, false).1
}

fn compared(now: &Level, wanted: &Level, kinds: &Kinds, is_live: bool) -> (Level, Vec<Waits>) {
    let mut taken = now.clone();
    let mut waits = Vec::new();
    for object in wanted.objects() {
        let same = taken.object_mut(object.id());
        let what = match same.filter(|it| it.kind() == object.kind()) {
            Some(now) => take(now, object, kinds, is_live),
            None => vec![IS_NEW.to_string()],
        };
        if !what.is_empty() {
            let object = Some(object.id().clone());
            waits.push(Waits { object, what });
        }
    }
    let kind = kinds.world();
    let is_changed = |name: &&str| now.world().get(kind, name) != wanted.world().get(kind, name);
    let names = kind.settings().map(|it| it.name.as_str());
    let mut what: Vec<String> = names.filter(is_changed).map(str::to_string).collect();
    if is_live {
        let _ = taken.set_on(wanted.on().to_vec());
    }
    if taken.on() != wanted.on() {
        what.push(STEPS.to_string());
    }
    if !what.is_empty() {
        waits.push(Waits { object: None, what });
    }
    (taken, waits)
}

impl Objects {
    pub fn change(&mut self, setup: &Setup) {
        let plan = Plan::changed(&self.plan(), setup);
        self.take_plan(Rc::new(plan));
    }
}
