use crate::engine_kinds::{MODELS, amount, between, working};
use crate::kind::{Answers, Kind, Type, Unit, Value};
use crate::number::Hundredths;

pub const ANIMATED_MESH: &str = "animated_mesh";
pub const STATE_MACHINE: &str = "state_machine";

pub struct AnimationWords {
    pub animation: &'static str,
    pub is_loop: &'static str,
    pub speed: &'static str,
    pub mark: &'static str,
    pub play: &'static str,
    pub finished: &'static str,
    pub marked: &'static str,
    pub is_playing: &'static str,
    which: &'static str,
}

pub const ANIMATIONS: [AnimationWords; 3] = [
    AnimationWords {
        animation: "animation",
        is_loop: "loop",
        speed: "speed",
        mark: "mark",
        play: "play",
        finished: "finished",
        marked: "marked",
        is_playing: "is_playing",
        which: "first",
    },
    AnimationWords {
        animation: "animation_2",
        is_loop: "loop_2",
        speed: "speed_2",
        mark: "mark_2",
        play: "play_2",
        finished: "finished_2",
        marked: "marked_2",
        is_playing: "is_playing_2",
        which: "second",
    },
    AnimationWords {
        animation: "animation_3",
        is_loop: "loop_3",
        speed: "speed_3",
        mark: "mark_3",
        play: "play_3",
        finished: "finished_3",
        marked: "marked_3",
        is_playing: "is_playing_3",
        which: "third",
    },
];

fn with_its_own_settings(
    kind: Kind,
    words: &AnimationWords,
    is_first: bool,
) -> Result<Kind, String> {
    let which = words.which;
    let name = if is_first {
        "Name of the first animation in the model; empty is the one that comes first there"
            .to_string()
    } else {
        format!("Name of the {which} animation in the model; empty is none")
    };
    kind.has(
        words.animation,
        Type::Text,
        Unit::None,
        Value::Text(String::new()),
        &name,
    )?
    .has(
        words.is_loop,
        Type::Flag,
        Unit::None,
        Value::Flag(is_first),
        &format!("Whether the {which} animation starts again when it ends"),
    )?
    .has(
        words.speed,
        between(1.0, 1_000.0),
        Unit::Percent,
        amount(100.0),
        &format!("How fast the {which} animation plays"),
    )?
    .has(
        words.mark,
        between(0.0, 3_600.0),
        Unit::Seconds,
        amount(0.0),
        &format!(
            "A moment of the {which} animation that is told, counted from its start; 0 is none"
        ),
    )
}

pub(crate) fn animated_mesh() -> Result<Kind, String> {
    let scale = Type::Fixed {
        min: Hundredths::SMALLEST,
        max: Hundredths::whole(1_000),
    };
    let mut kind = working(
        ANIMATED_MESH,
        "A 3D model that moves with the animations in its file",
    )?
    .needs(
        "mesh",
        Type::asset(&MODELS),
        Unit::None,
        "The model with its animations, as a path inside the assets folder",
    )?
    .has(
        "scale",
        scale,
        Unit::None,
        amount(1.0),
        "Size compared with the model as it was made",
    )?
    .has(
        "starts_playing",
        Type::Flag,
        Unit::None,
        Value::Flag(true),
        "Whether the first animation plays from the start; if not, its first moment is shown",
    )?
    .has(
        "starts_at",
        between(0.0, 3_600.0),
        Unit::Seconds,
        amount(0.0),
        "How far into the first animation it begins",
    )?
    .has(
        "starts_anywhere",
        Type::Flag,
        Unit::None,
        Value::Flag(true),
        "Whether a loop begins at a moment of its own, so that two of the same do not move in step",
    )?
    .has(
        "fade",
        between(0.0, 10.0),
        Unit::Seconds,
        amount(0.3),
        "Time in which one animation goes over into the next",
    )?
    .has(
        STATE_MACHINE,
        Type::Text,
        Unit::None,
        Value::Text(String::new()),
        "Name of a state machine drawn in the Graph panel, which chooses what is seen; the three animations below go on for events and scripts, and the machine can ask for them; empty is none",
    )?;
    for (place, words) in ANIMATIONS.iter().enumerate() {
        kind = with_its_own_settings(kind, words, place == 0)?;
    }
    for words in &ANIMATIONS {
        let help = format!(
            "The {} animation played to its end; never for a loop",
            words.which
        );
        kind = kind.event(words.finished, &help)?;
    }
    for words in &ANIMATIONS {
        let help = format!("The {} animation reached its marked moment", words.which);
        kind = kind.event(words.marked, &help)?;
    }
    for words in &ANIMATIONS {
        let help = format!("Plays the {} animation from its start", words.which);
        kind = kind.action(words.play, &help)?;
    }
    kind = kind.action("stop", "Stops it where it is")?;
    for words in &ANIMATIONS {
        let help = format!("Whether the {} animation is playing", words.which);
        kind = kind.reading(words.is_playing, Answers::YesOrNo, &help)?;
    }
    Ok(kind)
}
