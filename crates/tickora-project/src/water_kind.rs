use crate::engine_kinds::{
    amount, between, box_of, box_size, nothing, percent, sound_or_none, working,
};

use crate::kind::{Answers, Kind, Type, Unit, Value};

pub const WATER: &str = "water";

pub(crate) fn water() -> Result<Kind, String> {
    let kind = working(
        WATER,
        "A body of water to wade, swim and dive in; it floats what is light and slows who walks in it",
    )?
    .has(
        "size",
        box_size(),
        Unit::Centimetres,
        box_of(400, 400, 200),
        "Full size of the box, around its place; full water stands at its top",
    )?
    .has(
        "level",
        percent(100.0),
        Unit::Percent,
        amount(100.0),
        "How full it is at the start: 100 stands at the top of the box, 0 is dry",
    )?
    .has(
        "low_level",
        percent(100.0),
        Unit::Percent,
        amount(0.0),
        "How full it still is after it has sunk",
    )?
    .has(
        "moves_at",
        between(0.5, 500.0),
        Unit::CentimetresASecond,
        amount(15.0),
        "How fast its surface rises and sinks",
    )?
    .has(
        "follows",
        Type::object_or_none(&["lift"]),
        Unit::None,
        nothing(),
        "A lift whose way it follows: low while the lift is at its place, full at its far end. A wheel that drives this water comes before it",
    )?
    .has(
        "slows",
        percent(90.0),
        Unit::Percent,
        amount(55.0),
        "How much slower who wades is where he can only just stand; less where it is shallow",
    )?
    .has(
        "louder",
        percent(400.0),
        Unit::Percent,
        amount(100.0),
        "How much louder a step in deep water is to a creature than one on dry ground; less where it is shallow",
    )?
    .has(
        "creatures_wade_to",
        between(0.0, 1_000.0),
        Unit::Centimetres,
        amount(120.0),
        "Creatures walk in no deeper than this",
    )?;
    let kind = [
        (
            "step_sound",
            "Played at every step and stroke in it, the player's and the creatures'; empty keeps their own steps",
        ),
        (
            "splash_sound",
            "Played when the player or a thing falls in",
        ),
    ]
    .iter()
    .try_fold(kind, |kind, (name, help)| {
        kind.has(name, sound_or_none(), Unit::None, nothing(), help)
    })?;
    kind.has(
        "color",
        Type::Color,
        Unit::None,
        Value::Color([0.05, 0.085, 0.075]),
        "Colour of the murk that hides what lies deep",
    )?
    .has(
        "clear_to",
        between(10.0, 5_000.0),
        Unit::Centimetres,
        amount(360.0),
        "How far one sees in it from under the surface",
    )?
    .has(
        "waves",
        percent(400.0),
        Unit::Percent,
        amount(100.0),
        "How much its surface moves; 0 is flat as glass",
    )?
    .has(
        "reflects",
        Type::Flag,
        Unit::None,
        Value::Flag(true),
        "Whether the room is mirrored in it. Of all mirrors and waters in view only the largest shows the room",
    )?
    .event("entered", "The player stepped or fell in")?
    .event("left", "The player came out")?
    .event("went_under", "The player's eyes went under")?
    .event("came_up", "The player's eyes came up")?
    .event("full", "It rose to the top of its box")?
    .event("low", "It sank to its low level")?
    .action("rise", "Lets it rise to the top of its box")?
    .action("sink", "Lets it sink to its low level")?
    .action("stop", "Holds it where it stands")?
    .reading("percent_full", Answers::Number, "How full it is, from 0 to 100")?
    .reading("is_rising", Answers::YesOrNo, "Whether it rises")?
    .reading("is_sinking", Answers::YesOrNo, "Whether it sinks")?
    .reading("is_occupied", Answers::YesOrNo, "Whether the player is in it")?
    .reading("is_under", Answers::YesOrNo, "Whether the player's eyes are under it")
    .map(Kind::upright)
}
