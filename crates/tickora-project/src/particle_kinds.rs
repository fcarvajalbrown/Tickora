use crate::engine_kinds::{amount, between, box_of, box_size, percent, word};
use crate::kind::{Answers, Kind, Type, Unit, Value};
use crate::number::Hundredths;

pub const PARTICLES: &str = "particles";
pub const PARTICLE_PRESETS: [&str; 6] = ["dust", "smoke", "steam", "sparks", "drips", "embers"];
pub const PARTICLE_LOOKS: [&str; 2] = ["speck", "puff"];
const MOST_OF_ONE_EMITTER: i64 = 512;

fn count() -> Type {
    Type::Whole {
        min: 0,
        max: MOST_OF_ONE_EMITTER,
    }
}

fn anywhere() -> Type {
    Type::Vector {
        min: Hundredths::MIN,
        max: Hundredths::MAX,
    }
}

fn brightness() -> Type {
    Type::Real {
        min: 0.0,
        max: 1_000.0,
    }
}

pub(crate) fn particles() -> Result<Kind, String> {
    let kind = Kind::new(
        PARTICLES,
        "Gives off small things that drift, rise or fall in the air; only seen, never felt by the player or a creature",
    )
    .has(
        "enabled",
        Type::Flag,
        Unit::None,
        Value::Flag(true),
        "Whether it gives them off at the start; when it is switched off, those in the air live on to their end",
    )?
    .has(
        "size",
        box_size(),
        Unit::Centimetres,
        box_of(100, 100, 100),
        "Full size of the box they are born in, around its place",
    )?
    .has(
        "amount",
        count(),
        Unit::None,
        Value::Whole(50),
        "How many are in the air at once; 0 leaves only the bursts",
    )?
    .has(
        "burst",
        count(),
        Unit::None,
        Value::Whole(20),
        "How many come at once when a function tells it to burst",
    )?;
    with_a_look(with_a_way(with_a_life(kind)?)?)?
        .action(
            "switch_on",
            "Starts to give them off; the air fills within one life",
        )?
        .action(
            "switch_off",
            "Gives off no more; those in the air live on to their end",
        )?
        .action("burst", "Throws one burst, also while it is switched off")?
        .reading("is_on", Answers::YesOrNo, "Whether it gives them off")
}

fn with_a_life(kind: Kind) -> Result<Kind, String> {
    kind.has(
        "life",
        between(0.1, 60.0),
        Unit::Seconds,
        amount(4.0),
        "How long one is in the air",
    )?
    .has(
        "pause",
        between(0.0, 600.0),
        Unit::Seconds,
        amount(0.0),
        "How long until another one takes the place of one that is gone",
    )?
    .has(
        "uneven",
        percent(100.0),
        Unit::Percent,
        amount(30.0),
        "How much they differ from each other in life, speed and width",
    )?
    .has(
        "seed",
        Type::Whole {
            min: 0,
            max: 1_000_000,
        },
        Unit::None,
        Value::Whole(0),
        "Another number gives another cloud with the same settings",
    )
}

fn with_a_way(kind: Kind) -> Result<Kind, String> {
    kind.has(
        "direction",
        anywhere(),
        Unit::None,
        box_of(0, 0, 1),
        "Where they fly: along the arrow of the object, to its right, up; it turns with the object",
    )?
    .has(
        "speed",
        between(0.0, 5_000.0),
        Unit::CentimetresASecond,
        amount(10.0),
        "How fast they start",
    )?
    .has(
        "spread",
        between(0.0, 180.0),
        Unit::Degrees,
        amount(20.0),
        "How far they may start away from the direction; 180 is every way",
    )?
    .has(
        "gravity",
        between(-200.0, 200.0),
        Unit::Percent,
        amount(0.0),
        "100 falls as a stone does, 0 floats, below 0 rises",
    )?
    .has(
        "drag",
        between(0.0, 50.0),
        Unit::None,
        amount(0.0),
        "How much the air slows them; 1 takes about two thirds of the speed away in a second",
    )?
    .has(
        "wind",
        anywhere(),
        Unit::CentimetresASecond,
        box_of(0, 0, 0),
        "What carries all of them: along the x, y and z of the level",
    )?
    .has(
        "sway",
        between(0.0, 1_000.0),
        Unit::Centimetres,
        amount(0.0),
        "How far they wander to and fro on their way",
    )?
    .has(
        "spin",
        between(0.0, 3_600.0),
        Unit::Degrees,
        amount(0.0),
        "How far they turn in a second, one way or the other",
    )
}

fn with_a_look(kind: Kind) -> Result<Kind, String> {
    let white = || Value::Color([1.0; 3]);
    kind.has(
        "look",
        Type::choice(&PARTICLE_LOOKS),
        Unit::None,
        word(PARTICLE_LOOKS[0]),
        "A round speck, or a puff with holes as smoke has",
    )?
    .has(
        "width",
        between(0.01, 1_000.0),
        Unit::Centimetres,
        amount(1.0),
        "How wide one is when it is born",
    )?
    .has(
        "width_at_end",
        between(0.01, 1_000.0),
        Unit::Centimetres,
        amount(1.0),
        "How wide one is at the end of its life",
    )?
    .has(
        "stretch",
        between(0.0, 1.0),
        Unit::Seconds,
        amount(0.0),
        "Draws one as a streak as long as its way in this time; 0 is round",
    )?
    .has(
        "color",
        Type::Color,
        Unit::None,
        white(),
        "Colour when it is born",
    )?
    .has(
        "color_at_end",
        Type::Color,
        Unit::None,
        white(),
        "Colour at the end of its life",
    )?
    .has(
        "catches_light",
        Type::Flag,
        Unit::None,
        Value::Flag(true),
        "Whether lamps light it, with their shadows; without light it is not seen, or black where it hides",
    )?
    .has(
        "glow",
        brightness(),
        Unit::None,
        Value::Real(0.0),
        "Light of its own when it is born, seen in the dark; it lights nothing around it",
    )?
    .has(
        "glow_at_end",
        brightness(),
        Unit::None,
        Value::Real(0.0),
        "Light of its own at the end of its life",
    )?
    .has(
        "opacity",
        percent(100.0),
        Unit::Percent,
        amount(100.0),
        "How much of it is seen in the middle of its life",
    )?
    .has(
        "hides",
        percent(100.0),
        Unit::Percent,
        amount(0.0),
        "How much it hides what is behind it: 100 for smoke, 0 for dust and sparks, which only add light",
    )?
    .has(
        "fades_in",
        percent(100.0),
        Unit::Percent,
        amount(10.0),
        "Share of its life in which it comes into sight",
    )?
    .has(
        "fades_out",
        percent(100.0),
        Unit::Percent,
        amount(30.0),
        "Share of its life in which it goes out of sight",
    )?
    .has(
        "soft",
        between(0.0, 500.0),
        Unit::Centimetres,
        amount(5.0),
        "How near to a wall or a floor it fades, so that no hard line is seen",
    )?
    .has(
        "seen_to",
        between(50.0, 20_000.0),
        Unit::Centimetres,
        amount(3_000.0),
        "Beyond this distance none is drawn; nearer is faster",
    )
}

fn color(red: f64, green: f64, blue: f64) -> Value {
    Value::Color([red, green, blue])
}

fn preset(from: &Kind, name: &str, help: &str, own: &[(&str, Value)]) -> Result<Kind, String> {
    let mut kind = from.built_on(name, help);
    for (setting, value) in own {
        kind.set_default(setting, &value.to_json())?;
    }
    Ok(kind)
}

pub(crate) fn presets() -> Result<[Kind; 6], String> {
    let from = &particles()?;
    let puff = || word(PARTICLE_LOOKS[1]);
    Ok([
        preset(
            from,
            "dust",
            "Dust in the air, seen where a lamp shines through it; lay its box around the beam",
            &[
                ("size", box_of(300, 300, 250)),
                ("amount", Value::Whole(160)),
                ("life", amount(12.0)),
                ("speed", amount(3.0)),
                ("spread", amount(180.0)),
                ("sway", amount(8.0)),
                ("width", amount(0.4)),
                ("width_at_end", amount(0.4)),
                ("color", color(0.9, 0.85, 0.75)),
                ("color_at_end", color(0.9, 0.85, 0.75)),
                ("fades_in", amount(20.0)),
                ("uneven", amount(60.0)),
                ("seen_to", amount(1_500.0)),
            ],
        )?,
        preset(
            from,
            "smoke",
            "Smoke that rises, widens and thins out",
            &[
                ("size", box_of(40, 40, 10)),
                ("amount", Value::Whole(40)),
                ("life", amount(6.0)),
                ("speed", amount(45.0)),
                ("spread", amount(15.0)),
                ("gravity", amount(-2.0)),
                ("drag", amount(0.6)),
                ("sway", amount(10.0)),
                ("spin", amount(20.0)),
                ("look", puff()),
                ("width", amount(30.0)),
                ("width_at_end", amount(140.0)),
                ("color", color(0.35, 0.34, 0.33)),
                ("color_at_end", color(0.25, 0.25, 0.25)),
                ("opacity", amount(35.0)),
                ("hides", amount(100.0)),
                ("fades_in", amount(15.0)),
                ("fades_out", amount(60.0)),
                ("soft", amount(40.0)),
            ],
        )?,
        preset(
            from,
            "steam",
            "A jet of steam, as from a leaking pipe; turn its direction to where the pipe leaks",
            &[
                ("size", box_of(8, 8, 8)),
                ("amount", Value::Whole(40)),
                ("life", amount(1.6)),
                ("speed", amount(160.0)),
                ("spread", amount(12.0)),
                ("gravity", amount(-5.0)),
                ("drag", amount(1.5)),
                ("spin", amount(40.0)),
                ("look", puff()),
                ("width", amount(8.0)),
                ("width_at_end", amount(70.0)),
                ("color", color(0.8, 0.8, 0.8)),
                ("color_at_end", color(0.8, 0.8, 0.8)),
                ("opacity", amount(25.0)),
                ("hides", amount(60.0)),
                ("fades_in", amount(5.0)),
                ("fades_out", amount(70.0)),
                ("soft", amount(20.0)),
            ],
        )?,
        preset(
            from,
            "sparks",
            "Sparks that fly and fall, as from a torn cable; set amount to 0 for bursts only",
            &[
                ("size", box_of(4, 4, 4)),
                ("amount", Value::Whole(12)),
                ("burst", Value::Whole(40)),
                ("life", amount(0.9)),
                ("speed", amount(320.0)),
                ("spread", amount(70.0)),
                ("gravity", amount(100.0)),
                ("drag", amount(0.8)),
                ("width", amount(0.5)),
                ("width_at_end", amount(0.2)),
                ("stretch", amount(0.03)),
                ("color", color(1.0, 0.6, 0.25)),
                ("color_at_end", color(1.0, 0.25, 0.05)),
                ("catches_light", Value::Flag(false)),
                ("glow", Value::Real(12.0)),
                ("glow_at_end", Value::Real(2.0)),
                ("fades_in", amount(0.0)),
                ("uneven", amount(60.0)),
                ("soft", amount(0.0)),
            ],
        )?,
        preset(
            from,
            "drips",
            "Drops that fall from a roof; life is how long one falls, and 0.8 seconds are three metres",
            &[
                ("size", box_of(60, 60, 2)),
                ("amount", Value::Whole(3)),
                ("burst", Value::Whole(3)),
                ("life", amount(0.8)),
                ("pause", amount(4.0)),
                ("speed", amount(0.0)),
                ("gravity", amount(100.0)),
                ("width", amount(0.5)),
                ("width_at_end", amount(0.5)),
                ("stretch", amount(0.02)),
                ("color", color(0.7, 0.75, 0.8)),
                ("color_at_end", color(0.7, 0.75, 0.8)),
                ("fades_in", amount(0.0)),
                ("fades_out", amount(0.0)),
                ("soft", amount(0.0)),
                ("uneven", amount(0.0)),
                ("seen_to", amount(1_500.0)),
            ],
        )?,
        preset(
            from,
            "embers",
            "Glowing bits that rise from a fire",
            &[
                ("size", box_of(60, 60, 10)),
                ("amount", Value::Whole(25)),
                ("speed", amount(40.0)),
                ("spread", amount(35.0)),
                ("gravity", amount(-3.0)),
                ("drag", amount(0.4)),
                ("sway", amount(15.0)),
                ("width", amount(0.8)),
                ("width_at_end", amount(0.4)),
                ("color", color(1.0, 0.45, 0.12)),
                ("color_at_end", color(0.8, 0.12, 0.03)),
                ("catches_light", Value::Flag(false)),
                ("glow", Value::Real(8.0)),
                ("glow_at_end", Value::Real(0.5)),
                ("uneven", amount(50.0)),
                ("soft", amount(0.0)),
            ],
        )?,
    ])
}
