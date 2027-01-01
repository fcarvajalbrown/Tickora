use crate::engine_kinds::{
    amount, between, box_of, box_size, loudness, nothing, sound_or_none, word, working,
};
use crate::kind::{Answers, Kind, Type, Unit, Value};

pub const STICK_AREA: &str = "stick_area";
pub const ZOOM_AREA: &str = "zoom_area";

pub(crate) fn stick_area() -> Result<Kind, String> {
    let area = working(
        STICK_AREA,
        "A box that a fitting loose thing snaps into and is held in",
    )?
    .has(
        "size",
        box_size(),
        Unit::Centimetres,
        box_of(40, 40, 40),
        "Full size of the box, around its place; a thing snaps in when its middle is inside",
    )?
    .has(
        "fits",
        Type::object_or_none(&["loose_thing"]),
        Unit::None,
        nothing(),
        "The one loose thing that fits; empty asks fits_named",
    )?
    .has(
        "fits_named",
        Type::Text,
        Unit::None,
        nothing(),
        "Without fits: things with these words in their name fit; empty lets every loose thing fit",
    )?
    .has(
        "turns",
        Type::Flag,
        Unit::None,
        Value::Flag(true),
        "Whether the thing is turned as the area is; else it keeps its own turn",
    )?
    .has(
        "time",
        between(0.0, 10.0),
        Unit::Seconds,
        amount(0.4),
        "How long the thing takes to its place in the middle of the box",
    )?
    .has(
        "lets_out",
        Type::Flag,
        Unit::None,
        Value::Flag(true),
        "Whether the player may take the thing out again",
    )?
    .has(
        "in_sound",
        sound_or_none(),
        Unit::None,
        nothing(),
        "Played when a thing snaps in",
    )?
    .has(
        "out_sound",
        sound_or_none(),
        Unit::None,
        nothing(),
        "Played when it comes out",
    )?;
    loudness(
        area,
        0.0,
        "How loud going in and out is to the creature; 0 is not heard",
    )?
    .event("went_in", "A thing snapped in; who is the thing")?
    .event("came_out", "The thing came out; who is the thing")?
    .action("let_out", "Lets go of the thing, which falls")?
    .reading("is_full", Answers::YesOrNo, "Whether a thing is held in it")
}

pub(crate) fn zoom_area() -> Result<Kind, String> {
    working(
        ZOOM_AREA,
        "A box the view comes near to while the player looks at it or after he used it",
    )?
    .has(
        "size",
        box_size(),
        Unit::Centimetres,
        box_of(40, 40, 40),
        "Full size of the box, around its place; its arrow points to where the view comes from",
    )?
    .has(
        "starts_by",
        Type::choice(&["use", "look", "action"]),
        Unit::None,
        word("use"),
        "use: he uses it; look: he looks at it for look_time; action: only a script or an event",
    )?
    .has(
        "prompt",
        Type::Text,
        Unit::None,
        word("look closer"),
        "With use: what the player reads before",
    )?
    .has(
        "look_time",
        between(0.0, 60.0),
        Unit::Seconds,
        amount(0.5),
        "With look: how long he looks at it before the view moves",
    )?
    .has(
        "look_distance",
        between(0.0, 1_000.0),
        Unit::Centimetres,
        amount(200.0),
        "With look: from how far it counts",
    )?
    .has(
        "distance",
        between(5.0, 500.0),
        Unit::Centimetres,
        amount(45.0),
        "How far in front of the middle of the box the view stands",
    )?
    .has(
        "view_width",
        between(10.0, 120.0),
        Unit::Degrees,
        amount(50.0),
        "How wide the view is there, from side to side; less is nearer",
    )?
    .has(
        "looks_around",
        between(0.0, 60.0),
        Unit::Degrees,
        amount(6.0),
        "How far he may look away from the middle while he is there",
    )?
    .has(
        "time",
        between(0.0, 10.0),
        Unit::Seconds,
        amount(0.6),
        "How long the view takes to come near, and to go back",
    )?
    .has(
        "walking_leaves",
        Type::Flag,
        Unit::None,
        Value::Flag(true),
        "Whether a walking key takes him back; Use always does",
    )?
    .has(
        "lasts",
        between(0.0, 600.0),
        Unit::Seconds,
        amount(0.0),
        "After how long the view goes back by itself; 0 is never",
    )?
    .has(
        "uses_by",
        Type::choice(&["crosshair", "pointer", "nothing"]),
        Unit::None,
        word("crosshair"),
        "How he uses what is in the box while he is there. crosshair: what the middle of the view is on. pointer: mouse or right stick move a pointer over a still view. nothing: he only looks",
    )?
    .has(
        "item",
        Type::Text,
        Unit::None,
        nothing(),
        "The item of his pack that he can use here, by the name of its file in items/",
    )?
    .has(
        "takes_it",
        Type::Flag,
        Unit::None,
        Value::Flag(false),
        "Whether that item is gone from the pack after it",
    )?
    .event("came_near", "The view has come near")?
    .event("item_used", "He used the item from his pack while he was there")?
    .event("went_back", "The view is back with the player")?
    .action(
        "zoom_in",
        "Brings the view near, from anywhere in the level",
    )?
    .action("zoom_out", "Takes the view back")?
    .reading(
        "is_near",
        Answers::YesOrNo,
        "Whether the view is near it or on its way",
    )
}
