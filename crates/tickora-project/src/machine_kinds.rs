use crate::engine_kinds::{
    MODELS, amount, between, box_of, box_size, loudness, model_or_none, nothing, percent,
    solid_size, sound_or_none, word, working,
};
use crate::kind::{Answers, Kind, Type, Unit, Value};
use crate::number::Hundredths;
use tickora_core::limits::{LONGEST_MOVING_SIDE_CM, SMALLEST_SOLID_SIDE_HUNDREDTHS_OF_CM};

const WILL_NOT_MOVE: &str = "It will not move.";

fn sounds(kind: Kind, sounds: &[(&str, &str)]) -> Result<Kind, String> {
    sounds.iter().try_fold(kind, |kind, (name, help)| {
        kind.has(name, sound_or_none(), Unit::None, nothing(), help)
    })
}

fn flags(kind: Kind, flags: &[(&str, &str)]) -> Result<Kind, String> {
    flags.iter().try_fold(kind, |kind, (name, help)| {
        kind.has(name, Type::Flag, Unit::None, Value::Flag(false), help)
    })
}

fn climbed(kind: Kind, width: f64, height: f64) -> Result<Kind, String> {
    let kind = kind
        .has(
            "model",
            model_or_none(),
            Unit::None,
            nothing(),
            "How it looks, its origin at the foot of the wall, its front along the arrow",
        )?
        .has(
            "width",
            between(20.0, 1_000.0),
            Unit::Centimetres,
            amount(width),
            "How wide the place is where he can take hold",
        )?
        .has(
            "height",
            between(40.0, 5_000.0),
            Unit::Centimetres,
            amount(height),
            "From the foot to the floor above",
        )?;
    let kind = sounds(kind, &[("sound", "Played when he takes hold")])?
        .event("taken", "The player took hold of it")?
        .event("let_go", "The player let go before he was up")?
        .event("reached_top", "The player came up over the edge")?
        .reading(
            "is_climbed",
            Answers::YesOrNo,
            "Whether the player is on it",
        )?;
    loudness(
        kind,
        10.0,
        "How loud taking hold is to the creature, and each rung of a ladder",
    )
    .map(Kind::upright)
}

pub(crate) fn ladder() -> Result<Kind, String> {
    let ladder = working(
        "ladder",
        "A ladder the player climbs; it stands at the foot of a wall, its arrow towards the wall",
    )?;
    let ladder = climbed(ladder, 60.0, 250.0)?;
    sounds(ladder, &[("rung_sound", "Played at every rung")])
}

pub(crate) fn ledge() -> Result<Kind, String> {
    let ledge = working(
        "ledge",
        "A high edge the player pulls himself up to; it stands at the foot of the wall, its arrow towards the wall",
    )?;
    climbed(ledge, 80.0, 150.0)?.has(
        "depth",
        between(30.0, 300.0),
        Unit::Centimetres,
        amount(45.0),
        "How far behind the edge he comes to stand",
    )
}

pub(crate) fn lift() -> Result<Kind, String> {
    let anywhere = Type::Vector {
        min: Hundredths::MIN,
        max: Hundredths::MAX,
    };
    let lift = working(
        "lift",
        "A platform that carries the player and loose things between two places",
    )?
    .needs(
        "model",
        Type::asset(&MODELS),
        Unit::None,
        "The platform, its origin in the middle of its underside",
    )?
    .has(
        "size",
        solid_size(SMALLEST_SOLID_SIDE_HUNDREDTHS_OF_CM, LONGEST_MOVING_SIDE_CM),
        Unit::Centimetres,
        box_of(160, 160, 10),
        "Full size of the platform: depth, width, thickness",
    )?
    .has(
        "moves",
        anywhere,
        Unit::Centimetres,
        box_of(0, 0, 250),
        "How far it goes from its place: along its arrow, to the right, up",
    )?
    .has(
        "called_by",
        Type::choice(&["hand", "events"]),
        Unit::None,
        word("hand"),
        "hand: the player starts it with a press. events: only a function moves it. A wheel that drives it comes before both",
    )?
    .has(
        "speed",
        between(5.0, 1_000.0),
        Unit::CentimetresASecond,
        amount(80.0),
        "Its full speed; the player walks at 240",
    )?
    .has(
        "gain",
        between(5.0, 10_000.0),
        Unit::None,
        amount(100.0),
        "How much faster it gets in a second, in cm a second",
    )?;
    let lift = flags(
        lift,
        &[("starts_up", "Whether it waits at its far end at the start")],
    )?;
    let lift = sounds(
        lift,
        &[
            ("start_sound", "Played when it sets off"),
            ("moving_sound", "Goes on while it moves"),
            ("stop_sound", "Played when it arrives"),
        ],
    )?
    .event("sent", "It set off")?
    .event("arrived", "It came to rest where it was going")?
    .event("blocked", "It stopped because the player is in its way")?
    .action("go_up", "Sends it to its far end")?
    .action("go_down", "Sends it back to its place")?
    .action("toggle", "Sends it to its other end")?
    .reading(
        "is_up",
        Answers::YesOrNo,
        "Whether it stands at its far end",
    )?
    .reading("is_moving", Answers::YesOrNo, "Whether it moves")?
    .reading(
        "is_blocked",
        Answers::YesOrNo,
        "Whether the player is in its way",
    )?;
    loudness(
        lift,
        40.0,
        "How loud it is to the creature when it sets off and arrives",
    )
}

fn turned_by_hand(kind: Kind, size: Value, about: &str) -> Result<Kind, String> {
    let kind = kind
        .has(
            "frame",
            model_or_none(),
            Unit::None,
            nothing(),
            "The part that does not move, at the same place",
        )?
        .has("size", box_size(), Unit::Centimetres, size, about)?;
    let kind = flags(
        kind,
        &[("locked", "A locked one does not move until it is unlocked")],
    )?
    .has(
        "locked_text",
        Type::Text,
        Unit::None,
        word(WILL_NOT_MOVE),
        "What the player reads when he tries it while it is locked",
    )?;
    sounds(
        kind,
        &[("locked_sound", "Played when it is tried while locked")],
    )?
    .event("grabbed", "The player took hold of it")?
    .event(
        "let_go",
        "The player let go of it, or it was pulled out of his hand",
    )?
    .event("tried_locked", "The player tried it while it was locked")?
    .action("lock", "Locks it where it is")?
    .action("unlock", "Unlocks it")?
    .reading("is_held", Answers::YesOrNo, "Whether the player holds it")?
    .reading("is_locked", Answers::YesOrNo, "Whether it is locked")
}

pub(crate) fn lever() -> Result<Kind, String> {
    let lever = working("lever", "A lever the player pulls by hand")?.needs(
        "model",
        Type::asset(&MODELS),
        Unit::None,
        "The handle standing up, its origin where it turns, its front along the arrow",
    )?;
    let lever = turned_by_hand(
        lever,
        box_of(8, 12, 40),
        "Where the hand takes hold: depth, width, length from where it turns",
    )?
    .has(
        "turns_by",
        between(5.0, 170.0),
        Unit::Degrees,
        amount(80.0),
        "How far it goes down towards its front",
    )?;
    let lever = flags(
        lever,
        &[
            ("starts_pulled", "Whether it is pulled at the start"),
            (
                "springs_back",
                "Whether it goes back when it is let go; if not, it goes to the nearer end",
            ),
            (
                "sticks",
                "Whether it locks itself once it was pulled to its end",
            ),
        ],
    )?;
    let lever = sounds(
        lever,
        &[
            ("pull_sound", "Played when it is pulled to its end"),
            ("back_sound", "Played when it is back"),
        ],
    )?
    .event("pulled", "It was pulled to its end")?
    .event("pushed_back", "It is back where it was")?
    .action("pull", "Pulls it")?
    .action("push_back", "Pushes it back")?
    .reading(
        "is_pulled",
        Answers::YesOrNo,
        "Whether the end it was at last is the pulled one",
    )?;
    loudness(
        lever,
        30.0,
        "How loud it is to the creature when it reaches an end",
    )
}

pub(crate) fn wheel() -> Result<Kind, String> {
    let wheel = working(
        "wheel",
        "A wheel or valve of several turns; the player turns it by moving the mouse in circles",
    )?
    .needs(
        "model",
        Type::asset(&MODELS),
        Unit::None,
        "The wheel, its origin in its middle, its front along the arrow",
    )?;
    let wheel = turned_by_hand(
        wheel,
        box_of(10, 40, 40),
        "Where the hand takes hold: depth, width, height, around its middle",
    )?
    .has(
        "turns",
        between(0.25, 50.0),
        Unit::None,
        amount(3.0),
        "Whole turns from fully shut to fully open, against the clock",
    )?
    .has(
        "starts_at",
        percent(100.0),
        Unit::Percent,
        amount(0.0),
        "How far open it is at the start",
    )?
    .has(
        "drives",
        Type::object_or_none(&["door", "lift", "water", "rope"]),
        Unit::None,
        nothing(),
        "A door, a lift, water or a rope that stands open, up, full or wound as far as this wheel is turned",
    )?;
    let wheel = sounds(
        wheel,
        &[
            ("turn_sound", "Played at every quarter turn"),
            ("end_sound", "Played when it is fully open or fully shut"),
        ],
    )?
    .event("turned", "It went another quarter turn")?
    .event("fully_open", "It was turned open to the end")?
    .event("fully_shut", "It was turned shut to the end")?
    .action("open", "Turns it open to the end")?
    .action("shut", "Turns it shut to the end")?
    .reading("is_open", Answers::YesOrNo, "Whether it is fully open")?
    .reading("is_shut", Answers::YesOrNo, "Whether it is fully shut")?
    .reading(
        "percent_open",
        Answers::Number,
        "How far open it is, from 0 to 100",
    )?;
    loudness(
        wheel,
        15.0,
        "How loud every quarter turn is to the creature",
    )
}
