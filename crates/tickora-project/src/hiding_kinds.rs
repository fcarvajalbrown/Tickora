use crate::engine_kinds::{
    amount, between, box_of, box_size, loudness, nothing, percent, sound_or_none, word, working,
};
use crate::kind::{Answers, Kind, Type, Unit, Value};
use crate::number::Hundredths;

pub const HIDING_SPOT: &str = "hiding_spot";
pub const NO_GO_AREA: &str = "no_go_area";
pub const PATH_NODE: &str = "path_node";

pub(crate) fn no_go_area() -> Result<Kind, String> {
    working(
        NO_GO_AREA,
        "A box that no creature walks into, not even while it hunts",
    )?
    .has(
        "size",
        box_size(),
        Unit::Centimetres,
        box_of(200, 200, 200),
        "Full size of the box, around its place; creatures keep 40 cm away from it",
    )?
    .has(
        "lets_in",
        Type::object_or_none(&["creature"]),
        Unit::None,
        nothing(),
        "The one creature that may walk in; empty is none",
    )
    .map(Kind::upright)
}

pub(crate) fn path_node() -> Result<Kind, String> {
    working(
        PATH_NODE,
        "A point that a creature walks to on its round; its setting \"path\" names the first one",
    )?
    .has(
        "next",
        Type::object_or_none(&[PATH_NODE]),
        Unit::None,
        nothing(),
        "The path node after this one; empty goes back to the first",
    )?
    .has(
        "waits",
        between(0.0, 600.0),
        Unit::Seconds,
        amount(1.5),
        "How long the creature stands here and looks around",
    )
}

pub(crate) fn with_a_path(creature: Kind) -> Result<Kind, String> {
    creature
        .has(
            "path",
            Type::object_or_none(&[PATH_NODE]),
            Unit::None,
            nothing(),
            "The first path node of its round; empty lets it walk around where it likes",
        )?
        .has(
            "keeps_to_path",
            percent(100.0),
            Unit::Percent,
            amount(100.0),
            "How often its next walk is to the path and not to a place of its own choice",
        )
}

pub(crate) fn hiding_spot() -> Result<Kind, String> {
    let anywhere = Type::Vector {
        min: Hundredths::MIN,
        max: Hundredths::MAX,
    };
    let spot = working(
        HIDING_SPOT,
        "A place to hide in: a creature that did not see the player go in does not know he is there",
    )?
    .has(
        "size",
        box_size(),
        Unit::Centimetres,
        box_of(80, 80, 200),
        "Full size of the box, around its place; its arrow points to where he looks out",
    )?
    .has(
        "eyes",
        anywhere,
        Unit::Centimetres,
        box_of(0, 0, 60),
        "Where the camera is, from the middle of the box: along its arrow, to the right, up",
    )?
    .has(
        "looks_around",
        between(0.0, 180.0),
        Unit::Degrees,
        amount(60.0),
        "How far he may turn to each side of the arrow",
    )?
    .has(
        "looks_up",
        between(0.0, 90.0),
        Unit::Degrees,
        amount(30.0),
        "How far he may look up and down",
    )?
    .has(
        "lets_out",
        percent(100.0),
        Unit::Percent,
        amount(30.0),
        "How much of the noise he makes inside is heard outside",
    )?
    .has(
        "breath",
        percent(100.0),
        Unit::Percent,
        amount(4.0),
        "How loud his breath is outside, every 3 seconds; 0 is not heard",
    )?
    .has(
        "looked_into",
        percent(100.0),
        Unit::Percent,
        amount(25.0),
        "The chance that a creature which lost him looks in here; 0 is never",
    )?
    .has(
        "looked_into_within",
        between(0.0, 100_000.0),
        Unit::Centimetres,
        amount(800.0),
        "Only a creature that lost him this near to the spot may look in",
    )?
    .has(
        "seen_within",
        between(0.0, 60.0),
        Unit::Seconds,
        amount(3.0),
        "A creature that hunts and saw him this short a time before he was hidden knows he is here",
    )?
    .has(
        "prompt",
        Type::Text,
        Unit::None,
        word("hide"),
        "What the player reads before he goes in",
    )?
    .has(
        "enter_sound",
        sound_or_none(),
        Unit::None,
        nothing(),
        "Played when he goes in",
    )?
    .has(
        "leave_sound",
        sound_or_none(),
        Unit::None,
        nothing(),
        "Played when he comes out or is pulled out",
    )?;
    loudness(
        spot,
        0.0,
        "How loud going in and out is to the creature; 0 is not heard",
    )?
    .event("entered", "The player hid here")?
    .event("left", "The player came out by himself")?
    .event("looked_into", "A creature looked in here")?
    .event("pulled_out", "A creature found the player here and has him")?
    .action("let_out", "Makes the player come out")?
    .reading(
        "is_occupied",
        Answers::YesOrNo,
        "Whether the player hides here",
    )
    .map(Kind::upright)
}
