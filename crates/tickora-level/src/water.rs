use tickora_core::ecs::World;
use tickora_objects::Objects;
use tickora_project::{Hundredths, Object, ObjectId, Value};
use tickora_render::Water;

use crate::objects::{Table, place, turn};
use crate::parts::Parts;
use crate::view::Source;

const SHALLOWEST_CM: f64 = 3.0;

pub(crate) fn water(object: &Object, table: Table) -> Option<Water> {
    let Value::Vector(size) = table.value("size")? else {
        return None;
    };
    let [ahead, aside, high] = size.map(Hundredths::to_f64);
    let [x, y, z] = place(object);
    Some(Water {
        middle: [x, y, z + high / 2.0],
        yaw: turn(object).yaw,
        half: [ahead / 2.0, aside / 2.0],
        deep: high,
        color: table.color("color")?,
        clear_to: table.fixed("clear_to")?,
        waves: table.fixed("waves")? / 100.0,
        reflects: table.flag("reflects")?,
    })
}

pub(crate) fn share_at_the_start(source: Source, id: &ObjectId) -> Option<f64> {
    match source.level.object(id)?.get(source.kinds, "level")? {
        Value::Fixed(level) => Some(level.to_f64() / 100.0),
        _ => None,
    }
}

pub(crate) fn filled(water: &Water, share: f64) -> Option<Water> {
    let [x, y, top] = water.middle;
    let deep = water.deep * share;
    (deep > SHALLOWEST_CM).then_some(Water {
        middle: [x, y, top - water.deep + deep],
        deep,
        ..*water
    })
}

impl Parts {
    pub fn filled(&self, objects: &Objects, world: &World) -> Vec<Water> {
        let now = objects.filled(world).into_iter();
        let shown = now.filter_map(|it| {
            let mut placed = self.waters.iter();
            let (_, water) = placed.find(|(placed, _)| placed.as_str() == it.id)?;
            filled(water, it.share.to_f64())
        });
        shown.collect()
    }
}
