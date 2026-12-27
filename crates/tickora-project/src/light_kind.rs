use crate::engine_kinds::{amount, between, box_of, box_size};
use crate::kind::{Kind, Type, Unit};
use crate::number::Hundredths;

pub const LIGHT_BOX: &str = "light_box";

pub(crate) fn light_box() -> Result<Kind, String> {
    let anywhere = Type::Vector {
        min: Hundredths::MIN,
        max: Hundredths::MAX,
    };
    Kind::new(
        LIGHT_BOX,
        "A box that holds the light which floor and walls throw back; lay it around a room, then choose Bake Light",
    )
    .has(
        "size",
        box_size(),
        Unit::Centimetres,
        box_of(400, 400, 300),
        "Full size of the box, around its place: as large as the room, from wall to wall and from floor to ceiling",
    )?
    .has(
        "bevel",
        between(1.0, 1_000.0),
        Unit::Centimetres,
        amount(30.0),
        "Width over which its light passes into that of the next box; two thirds of it lie outside the box",
    )?
    .has(
        "offset",
        anywhere,
        Unit::Centimetres,
        box_of(0, 0, 0),
        "Where the light is caught, counted from the middle of the box; move it when something stands there",
    )
}
