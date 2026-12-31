use tickora_core::limits::THINNEST_LOOSE_PART_CM;

use crate::engine_kinds::{
    amount, between, box_of, in_hundredths, model_or_none, nothing, percent, solid_size,
    sound_or_none, word,
};
use crate::kind::{Answers, Kind, Type, Unit, Value};

pub(crate) const MOST_PIECES_OF_A_THING: i64 = 12;
const LONGEST_PIECE_CM: i32 = 200;

pub(crate) fn breakable(thing: Kind) -> Result<Kind, String> {
    thing
        .has(
            "fixed",
            Type::Flag,
            Unit::None,
            Value::Flag(false),
            "Whether it stays where it is until it breaks, like a board nailed across a doorway",
        )?
        .has(
            "breaks",
            Type::Flag,
            Unit::None,
            Value::Flag(false),
            "Whether it can break; without this nothing below counts",
        )?
        .has(
            "breaks_at",
            between(0.0, 10_000.0),
            Unit::None,
            amount(10.0),
            "A harder blow breaks it: kilograms times metres a second. 1 is an ink pot, 10 a full bottle, 35 a wooden box; 0 is never by a blow",
        )?
        .has(
            "break_sound",
            sound_or_none(),
            Unit::None,
            nothing(),
            "Played when it breaks",
        )?
        .has(
            "break_loudness",
            percent(100.0),
            Unit::Percent,
            amount(100.0),
            "How far off the breaking is heard, as a share of how far a creature hears; 0 is not heard",
        )?
        .has(
            "creature_breaks",
            Type::Flag,
            Unit::None,
            Value::Flag(false),
            "Whether a creature breaks it when it stands in its way",
        )?
        .has(
            "holds_for",
            between(0.5, 600.0),
            Unit::Seconds,
            amount(8.0),
            "How long it stands against a creature that breaks it",
        )?
        .has(
            "leaves",
            Type::choice(&["nothing", "broken", "pieces"]),
            Unit::None,
            word("nothing"),
            "What is left of it: nothing, its broken model, or loose pieces. The player and creatures walk through what is left",
        )?
        .has(
            "broken_model",
            model_or_none(),
            Unit::None,
            nothing(),
            "How it looks broken, its origin as in the whole model",
        )?
        .has(
            "piece_model",
            model_or_none(),
            Unit::None,
            nothing(),
            "How a piece looks, its origin in the middle of its underside",
        )?
        .has(
            "piece_model_2",
            model_or_none(),
            Unit::None,
            nothing(),
            "A second look of a piece",
        )?
        .has(
            "piece_model_3",
            model_or_none(),
            Unit::None,
            nothing(),
            "A third look of a piece",
        )?
        .has(
            "pieces",
            Type::Whole {
                min: 1,
                max: MOST_PIECES_OF_A_THING,
            },
            Unit::None,
            Value::Whole(6),
            "How many pieces it leaves. A level keeps 64, and the oldest go first",
        )?
        .has(
            "piece_size",
            solid_size(in_hundredths(THINNEST_LOOSE_PART_CM), LONGEST_PIECE_CM),
            Unit::Centimetres,
            box_of(8, 8, 3),
            "Full size of the outline of a piece: depth, width, height",
        )?
        .has(
            "pieces_fly",
            between(0.0, 2_000.0),
            Unit::CentimetresASecond,
            amount(300.0),
            "How fast the pieces fly apart",
        )?
        .has(
            "moves_for",
            between(0.5, 60.0),
            Unit::Seconds,
            amount(6.0),
            "After this time what is left of it lies still for good",
        )?
        .has(
            "contains",
            Type::Text,
            Unit::None,
            nothing(),
            "The item that lies on the floor when it breaks, by the name of its file in items/",
        )?
        .event(
            "broken",
            "It broke: by a blow, by a creature or by the action",
        )?
        .action("smash", "Breaks it, if it can break")?
        .reading("is_broken", Answers::YesOrNo, "Whether it is broken")
}
