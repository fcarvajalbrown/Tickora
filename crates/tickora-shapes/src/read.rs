use std::sync::Arc;

use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_physics::Axes;
use tickora_project::{Hundredths, Kinds, Level, Object, Value};

use crate::cut::{Solid, solid};
use crate::form::Form;

const ENDING: &str = "_shape";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    pub form: Form,
    pub size: [Hundredths; 3],
    pub at: [Hundredths; 3],
    pub axes: Axes,
    pub hole: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Shapes {
    holes: Vec<Hole>,
}

#[derive(Clone, Debug)]
pub(crate) struct Hole {
    pub id: String,
    pub shape: Shape,
}

pub fn is_shape(base: &str) -> bool {
    base.ends_with(ENDING)
}

fn count(object: &Object, kinds: &Kinds, name: &str) -> Option<u32> {
    match object.get(kinds, name)? {
        Value::Whole(count) => u32::try_from(*count).ok(),
        _ => None,
    }
}

impl Shape {
    pub fn of(object: &Object, kinds: &Kinds) -> Option<Shape> {
        let form = match object.base_kind(kinds) {
            "box_shape" => Form::Box,
            "wedge_shape" => Form::Wedge,
            "stair_shape" => Form::Stairs {
                steps: count(object, kinds, "steps")?,
            },
            "cylinder_shape" => Form::Cylinder {
                sides: count(object, kinds, "sides")?,
            },
            _ => return None,
        };
        let Value::Vector(size) = object.get(kinds, "size")? else {
            return None;
        };
        let [pitch, yaw, roll] = object.turn.map(Hundredths::to_fx);
        Some(Shape {
            form,
            size: *size,
            at: object.at,
            axes: Axes::from_degrees(pitch, yaw, roll),
            hole: object.get(kinds, "hole") == Some(&Value::Flag(true)),
        })
    }

    pub fn placed(&self, point: Location) -> Location {
        let turned = self.axes.turn(point);
        let [x, y, z] = self.at.map(Hundredths::to_fx);
        Location::new(turned.x + x, turned.y + y, turned.z + z)
    }

    fn middle(&self) -> Location {
        let half = Fx::from_ratio(self.size[2].count(), 200);
        self.placed(Location::new(Fx::ZERO, Fx::ZERO, half))
    }
}

pub fn place_of_its_middle(object: &Object, kinds: &Kinds) -> Option<[f64; 3]> {
    let middle = Shape::of(object, kinds)?.middle();
    Some([middle.x, middle.y, middle.z].map(Fx::to_f64))
}

pub fn holes_of<'a>(
    level: &'a Level,
    kinds: &'a Kinds,
) -> impl Iterator<Item = (&'a Object, Shape)> {
    let shapes = level
        .objects()
        .filter(|object| is_shape(object.base_kind(kinds)));
    shapes
        .filter_map(|object| Some((object, Shape::of(object, kinds)?)))
        .filter(|(_, shape)| shape.hole)
}

impl Shapes {
    pub fn read(level: &Level, kinds: &Kinds) -> Shapes {
        let holes = holes_of(level, kinds).map(|(object, shape)| Hole {
            id: object.id().to_string(),
            shape,
        });
        Shapes {
            holes: holes.collect(),
        }
    }

    pub fn solid(&self, object: &Object, kinds: &Kinds) -> Option<Arc<Solid>> {
        let shape = Shape::of(object, kinds).filter(|shape| !shape.hole)?;
        Some(solid(&shape, &self.holes))
    }
}
