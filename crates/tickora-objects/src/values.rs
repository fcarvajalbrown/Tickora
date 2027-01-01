use tickora_core::debugging::{Named, Values};
use tickora_core::ecs::World;
use tickora_project::Meters;
use tickora_script::Thing;

use crate::meter::MeterStates;
use crate::pack::Pack;
use crate::stages::Objects;

impl Objects {
    pub fn values(&self, world: &World, meters: &Meters, object: Option<&str>) -> Values {
        let kept = self.table().iter();
        Values {
            kept: kept
                .map(|(name, value)| (name.clone(), value.shown()))
                .collect(),
            readings: object.map_or_else(Vec::new, |id| self.all_readings(world, id)),
            items: self.all_items(world),
            meters: all_meters(world, meters),
        }
    }

    fn all_readings(&self, world: &World, id: &str) -> Vec<Named> {
        let plan = self.plan();
        let Some(row) = plan.row(id) else {
            return Vec::new();
        };
        let thing = Thing::Object(row.id.clone());
        let readings = row.kind.readings().iter().map(|reading| {
            let answer = self.read(world, &thing, &reading.name);
            let answer = answer.map_or_else(|why| why, |answer| answer.shown());
            (reading.name.clone(), answer)
        });
        readings.collect()
    }

    fn all_items(&self, world: &World) -> Vec<Named> {
        let items = self.items();
        let packs = world.query::<Pack>().into_iter();
        let pack = packs.map(|(_, pack)| pack).next();
        let count = |name: &str| pack.map_or(0, |pack| pack.count_of(name));
        let items = items.iter();
        items
            .map(|(name, _)| (name.to_string(), count(name).to_string()))
            .collect()
    }
}

fn all_meters(world: &World, meters: &Meters) -> Vec<Named> {
    let mut states = world.query::<MeterStates>().into_iter();
    let Some((_, states)) = states.next() else {
        return Vec::new();
    };
    let values = meters.iter().filter_map(|(name, _)| {
        let value = states.get(name)?.value().to_string();
        Some((name.to_string(), value))
    });
    values.collect()
}
