use crate::engine_kinds::{
    amount, between, box_of, held, in_hundredths, loudness, model_or_none, nothing, percent,
    solid_size, sound_or_none, word, working,
};
use crate::kind::{Answers, Kind, PHYSICAL_MATERIALS, Type, Unit, Value};
use crate::number::Hundredths;
use crate::text_file::MATERIAL_ENDING;
use tickora_core::limits::LONGEST_MOVING_SIDE_CM;

pub const ROPE: &str = "rope";
pub const RAIL: &str = "rail";
pub const CART: &str = "cart";
pub const TROLLEY: &str = "trolley";
const SHORTEST_CART_SIDE_CM: i32 = 20;

fn sounds(kind: Kind, sounds: &[(&str, &str)]) -> Result<Kind, String> {
    sounds.iter().try_fold(kind, |kind, (name, help)| {
        kind.has(name, sound_or_none(), Unit::None, nothing(), help)
    })
}

fn flag(kind: Kind, name: &str, value: bool, help: &str) -> Result<Kind, String> {
    kind.has(name, Type::Flag, Unit::None, Value::Flag(value), help)
}

fn worn(kind: Kind, name: &str, help: &str) -> Result<Kind, String> {
    let material = Type::asset_or_none(&[MATERIAL_ENDING]);
    kind.has(name, material, Unit::None, nothing(), help)
}

fn box_on_wheels() -> Type {
    solid_size(in_hundredths(SHORTEST_CART_SIDE_CM), LONGEST_MOVING_SIDE_CM)
}

pub(crate) fn rope() -> Result<Kind, String> {
    let anywhere = Type::Vector {
        min: Hundredths::MIN,
        max: Hundredths::MAX,
    };
    let kind = working(
        ROPE,
        "A rope or a chain that hangs from its place, swings, carries a thing and can be pulled",
    )?
    .has(
        "look",
        Type::choice(&["rope", "chain"]),
        Unit::None,
        word("rope"),
        "A round rope, or links of iron",
    )?
    .has(
        "length",
        between(20.0, 3_000.0),
        Unit::Centimetres,
        amount(200.0),
        "How long it is; longer than the way between its ends, it sags",
    )?
    .has(
        "thickness",
        between(0.5, 20.0),
        Unit::Centimetres,
        amount(3.0),
        "How thick the rope is, or how wide a link",
    )?
    .has(
        "ends_at",
        anywhere,
        Unit::Centimetres,
        box_of(0, 0, -200),
        "Where its far end is at the start, from its place: along its arrow, to the right, up. A thing it holds comes before it",
    )?
    .has(
        "far_end",
        Type::choice(&["hangs", "fixed"]),
        Unit::None,
        word("hangs"),
        "hangs: the far end is free. fixed: it is fastened where it is",
    )?
    .has(
        "holds",
        Type::object_or_none(&["loose_thing", TROLLEY]),
        Unit::None,
        nothing(),
        "A thing that hangs on its far end, by the middle of its top",
    )?;
    let kind = flag(
        kind,
        "by_hand",
        true,
        "Whether the player can take hold of it",
    )?
    .has(
        "gives",
        percent(100.0),
        Unit::Centimetres,
        amount(20.0),
        "How far it comes down at its place when it is pulled, as a bell rope does",
    )?
    .has(
        "winds_to",
        between(0.0, 3_000.0),
        Unit::Centimetres,
        amount(0.0),
        "How short a winch winds it, by a wheel that drives it or by wind_up; 0: it cannot be wound",
    )?
    .has(
        "winds_at",
        between(1.0, 300.0),
        Unit::CentimetresASecond,
        amount(40.0),
        "How fast it is wound and let out",
    )?
    .has(
        "runs_back",
        between(0.0, 1_000.0),
        Unit::CentimetresASecond,
        amount(0.0),
        "How fast its load pulls it out again when the wheel is let go or after stop; 0: it holds",
    )?
    .has(
        "slows",
        between(0.1, 20.0),
        Unit::Percent,
        amount(1.0),
        "How much of its speed it loses in a sixtieth of a second; more brings it to rest sooner",
    )?
    .has(
        "cuts_at",
        percent(100.0),
        Unit::Percent,
        amount(30.0),
        "Where a cut goes through it, from its place to its far end",
    )?
    .has(
        "color",
        Type::Color,
        Unit::None,
        Value::Color([0.3, 0.22, 0.13]),
        "Its colour where it has no material",
    )?;
    let kind = worn(kind, "material", "What it is made of, in place of a colour")?;
    let kind = sounds(
        kind,
        &[
            ("pull_sound", "Played when it is pulled down"),
            ("cut_sound", "Played when it is cut or lets go"),
            (
                "wind_sound",
                "Played every 25 cm as it is wound or runs out",
            ),
        ],
    )?
    .event("grabbed", "The player took hold of it")?
    .event(
        "let_go",
        "The player let go of it, or it slipped out of his hand",
    )?
    .event("pulled", "The player pulled it down as far as it gives")?
    .event("fully_wound", "It was wound as short as it goes")?
    .event("fully_out", "It ran out to its whole length")?
    .event("cut", "It was cut")?
    .event("dropped", "It let go of what was at its far end")?
    .action("cut", "Cuts it through")?
    .action(
        "drop",
        "Lets go of what it holds, or of the place its far end is fastened to",
    )?
    .action("wind_up", "Winds it up to winds_to and holds it there")?
    .action(
        "let_out",
        "Lets it out to its whole length at the same speed",
    )?
    .action(
        "stop",
        "Stops the winch; with runs_back its load pulls it out",
    )?
    .reading(
        "percent_wound",
        Answers::Number,
        "How far it is wound, in percent",
    )?
    .reading(
        "is_fully_wound",
        Answers::YesOrNo,
        "Whether it is as short as it goes",
    )?
    .reading("is_held", Answers::YesOrNo, "Whether the player holds it")?
    .reading(
        "is_pulled",
        Answers::YesOrNo,
        "Whether it is pulled down now",
    )?
    .reading("is_cut", Answers::YesOrNo, "Whether it was cut")?
    .reading("is_loaded", Answers::YesOrNo, "Whether a thing hangs on it")?;
    loudness(kind, 20.0, "How loud a pull or a cut is to the creature").map(Kind::upright)
}

pub(crate) fn rail() -> Result<Kind, String> {
    let next = || Type::object_or_none(&[RAIL]);
    let kind = working(
        RAIL,
        "A point of a track on the floor, from which the rails go to the next point; carts roll on it",
    )?
    .has(
        "next",
        next(),
        Unit::None,
        nothing(),
        "The next point; none ends the track",
    )?
    .has(
        "other_way",
        next(),
        Unit::None,
        nothing(),
        "Makes this point a switch: where the track goes when it is set aside",
    )?;
    let kind = flag(
        kind,
        "starts_aside",
        false,
        "Whether the switch is set to its other way at the start",
    )?
    .has(
        "gauge",
        between(20.0, 300.0),
        Unit::Centimetres,
        amount(60.0),
        "How far apart its two rails are",
    )?;
    let kind = flag(
        kind,
        "drawn",
        true,
        "Whether rails and sleepers are drawn from here to the next point",
    )?;
    let kind = worn(kind, "rail_material", "What the rails are made of")?;
    let kind = worn(kind, "sleeper_material", "What the sleepers are made of")?;
    let kind = sounds(kind, &[("switch_sound", "Played when the switch moves")])?
        .event("passed", "A cart rolled over it")?
        .event("switched", "The switch moved")?
        .action("switch_over", "Sets the switch to its other side")?
        .action("set_straight", "Sets the switch to the next point")?
        .action("set_aside", "Sets the switch to the other way")?
        .reading(
            "is_aside",
            Answers::YesOrNo,
            "Whether the switch is set to the other way",
        )?;
    loudness(
        kind,
        30.0,
        "How loud the switch is to the creature when it moves",
    )
    .map(Kind::upright)
}

pub(crate) fn cart() -> Result<Kind, String> {
    let kind = working(
        CART,
        "A cart on rails that the player pushes, pulls and rides; it rolls down slopes and carries things",
    )?
    .has(
        "model",
        model_or_none(),
        Unit::None,
        nothing(),
        "How it looks, its origin on the rails below its middle; none draws a plain one",
    )?
    .has(
        "shape",
        Type::choice(&["tub", "flat"]),
        Unit::None,
        word("tub"),
        "tub: an open box. flat: a deck to stand on",
    )?
    .has(
        "size",
        box_on_wheels(),
        Unit::Centimetres,
        box_of(130, 80, 90),
        "Full size with its wheels: length, width, height above the rails",
    )?
    .has(
        "weight",
        between(20.0, 5_000.0),
        Unit::None,
        amount(200.0),
        "In kilograms; a heavy one is slow to start and hard to stop",
    )?;
    let kind = worn(kind, "material", "What a plain one is made of")?;
    let kind = flag(
        kind,
        "by_hand",
        true,
        "Whether the player can take hold of it, push and pull it",
    )?;
    let kind = flag(
        kind,
        "starts_braked",
        false,
        "Whether its brake is on at the start",
    )?
    .has(
        "slows",
        between(1.0, 500.0),
        Unit::None,
        amount(15.0),
        "How much speed it loses in a second as it rolls, in cm a second. It also holds it on a slope of one degree for each 17",
    )?
    .has(
        "brakes",
        between(10.0, 3_000.0),
        Unit::None,
        amount(500.0),
        "How much more it loses with the brake on, in cm a second. 500 holds it on 30 degrees",
    )?
    .has(
        "fastest",
        between(20.0, 1_500.0),
        Unit::CentimetresASecond,
        amount(500.0),
        "It never rolls faster",
    )?
    .has(
        "shove",
        between(5.0, 1_000.0),
        Unit::CentimetresASecond,
        amount(150.0),
        "The speed a function gives it when it shoves it",
    )?;
    let kind = sounds(
        kind,
        &[
            ("start_sound", "Played when it begins to roll"),
            ("moving_sound", "Goes on while it rolls"),
            ("stop_sound", "Played when it comes to rest"),
            ("bump_sound", "Played when it runs into something"),
        ],
    )?
    .event("grabbed", "The player took hold of it")?
    .event(
        "let_go",
        "The player let go of it, or it was pulled out of his hand",
    )?
    .event("started", "It began to roll")?
    .event("stopped", "It came to rest")?
    .event("bumped", "It ran into something that stands in its way")?
    .event("reached_end", "It came to an end of the track")?
    .action("brake", "Puts its brake on")?
    .action("release", "Takes its brake off")?
    .action("shove_ahead", "Gives it a shove along its arrow")?
    .action("shove_back", "Gives it a shove against its arrow")?
    .reading("is_held", Answers::YesOrNo, "Whether the player holds it")?
    .reading("is_moving", Answers::YesOrNo, "Whether it rolls")?
    .reading("is_braked", Answers::YesOrNo, "Whether its brake is on")?
    .reading(
        "is_ridden",
        Answers::YesOrNo,
        "Whether the player stands on it",
    )?
    .reading(
        "speed",
        Answers::Number,
        "How fast it rolls, in cm a second; below zero against its arrow",
    )?;
    loudness(
        kind,
        60.0,
        "How loud it is to the creature as it rolls at its fastest, and when it bumps",
    )
    .map(Kind::upright)
}

pub(crate) fn trolley() -> Result<Kind, String> {
    let kind = working(
        TROLLEY,
        "A trolley on four wheels without rails; it rolls ahead easily, hardly sideways, and carries things",
    )?
    .has(
        "model",
        model_or_none(),
        Unit::None,
        nothing(),
        "How it looks, its origin on the floor below its middle; none draws a plain one",
    )?
    .has(
        "size",
        box_on_wheels(),
        Unit::Centimetres,
        box_of(90, 55, 90),
        "Full size: length, width, height of the handle at its back",
    )?
    .has(
        "deck_height",
        between(12.0, 200.0),
        Unit::Centimetres,
        amount(24.0),
        "How high above the floor things lie on it",
    )?
    .has(
        "wheel_size",
        between(6.0, 80.0),
        Unit::Centimetres,
        amount(14.0),
        "How high its wheels are",
    )?
    .has(
        "weight",
        between(5.0, 1_000.0),
        Unit::None,
        amount(40.0),
        "In kilograms, without what lies on it",
    )?
    .has(
        "rolls",
        between(0.1, 100.0),
        Unit::Percent,
        amount(2.0),
        "How much of its weight holds it back as it rolls ahead",
    )?
    .has(
        "grips",
        percent(200.0),
        Unit::Percent,
        amount(70.0),
        "How much of its weight its back wheels hold against a push from the side",
    )?
    .has(
        "physical_material",
        Type::choice(&PHYSICAL_MATERIALS),
        Unit::None,
        word("metal"),
        "What its deck is made of, for grip, bounce and how loud it strikes",
    )?;
    let kind = worn(kind, "material", "What a plain one is made of")?;
    let kind = flag(
        kind,
        "can_be_held",
        true,
        "Whether the player can take hold of it",
    )?;
    let kind = sounds(
        kind,
        &[
            (
                "hit_sound",
                "Played when it strikes something, louder the harder it does",
            ),
            (
                "hard_hit_sound",
                "Played in its place for a hard blow; none uses the same",
            ),
        ],
    )?;
    let kind = held(kind)?.event("hit_hard", "It struck something hard")?;
    loudness(
        kind,
        100.0,
        "How loud its blows are to the creature, beside what weight, speed and material give",
    )
}
