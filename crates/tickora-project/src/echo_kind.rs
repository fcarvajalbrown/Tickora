use crate::engine_kinds::{amount, between, box_of, box_size, percent, working};
use crate::kind::{Kind, Type, Unit, Value};

pub const ECHO_ZONE: &str = "echo_zone";
pub const MUSIC_FILES: [&str; 1] = [".music.json"];

pub(crate) fn echo_zone() -> Result<Kind, String> {
    working(
        ECHO_ZONE,
        "A box in which every sound with a place echoes while the player is in it",
    )?
    .has(
        "size",
        box_size(),
        Unit::Centimetres,
        box_of(600, 600, 300),
        "Full size of the box, around its place",
    )?
    .has(
        "ring",
        between(0.1, 20.0),
        Unit::Seconds,
        amount(1.5),
        "How long a clap takes to fade away: 0.4 for a small room, 1.5 for a hall, 4 for a cave",
    )?
    .has(
        "dullness",
        percent(100.0),
        Unit::Percent,
        amount(30.0),
        "How much faster the high tones fade: low for bare stone, high for cloth, wood and earth",
    )?
    .has(
        "amount",
        percent(400.0),
        Unit::Percent,
        amount(35.0),
        "How loud the echo is beside the sound itself; 0 is a room without one",
    )?
    .has(
        "delay",
        between(0.0, 0.1),
        Unit::Seconds,
        amount(0.01),
        "Time until the echo begins; longer makes the walls seem farther away",
    )?
    .has(
        "fade",
        between(0.0, 60.0),
        Unit::Seconds,
        amount(1.0),
        "Time to change from the echo before to this one, and to none on the way out",
    )?
    .has(
        "priority",
        Type::Whole { min: 0, max: 100 },
        Unit::None,
        Value::Whole(0),
        "Where two zones overlap the higher one counts, and of two alike the smaller one",
    )
}
