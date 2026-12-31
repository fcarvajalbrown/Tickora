use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_play::Prompt;
use tickora_project::{Hundredths, Object};
use tickora_script::Thing;

use crate::hand::Offer;
use crate::pack::{MOST_PLACES, Pack};
use crate::plan::Row;
use crate::progress::ObjectProgress;
use crate::stages::Objects;
use crate::volume::Volume;

pub(crate) const SIDE_CM: i16 = 15;
pub(crate) const NO_ROOM: &str = "You cannot carry more.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemState {
    pub left: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct ItemPlan {
    volume: Volume,
    at: Location,
    pub item: String,
}

impl Component for ItemState {
    const NAME: &'static str = "item";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.left);
    }

    fn fields(&self) -> Fields {
        vec![("left", FieldValue::Int(self.left.into()))]
    }
}

impl ItemPlan {
    pub fn new(object: &Object, row: &Row) -> ItemPlan {
        ItemPlan {
            volume: Volume::new(object, [Hundredths::whole(SIDE_CM); 3]),
            at: Volume::place_of(object),
            item: row.text("item"),
        }
    }

    pub fn at_start(&self, row: &Row) -> ItemState {
        ItemState {
            left: row.count("count"),
        }
    }
}

pub(crate) fn is_there(world: &World, row: &Row) -> bool {
    let state = row.entity.and_then(|it| world.get::<ItemState>(it));
    state.is_some_and(|state| state.left > 0)
}

pub(crate) fn offer(objects: &Objects, world: &World, row: &Row, plan: &ItemPlan) -> Option<Offer> {
    let items = objects.items();
    let label = &items.get(&plan.item)?.label;
    is_there(world, row).then(|| Offer {
        prompt: Prompt::offer(format!("take the {label}")),
        volumes: vec![plan.volume.clone()],
    })
}

pub(crate) fn pack(world: &mut World) -> Option<&mut Pack> {
    let packs = world.query_mut::<Pack>().into_iter();
    packs.map(|(_, pack)| pack).next()
}

pub(crate) fn take(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    plan: &ItemPlan,
    who: Option<Thing>,
) -> bool {
    let items = objects.items();
    let Some(item) = items.get(&plan.item) else {
        objects.mistake(row, "is no item of this project, so it cannot be taken");
        return false;
    };
    let left = row.entity.and_then(|it| world.get::<ItemState>(it));
    let left = left.map_or(0, |state| state.left);
    if left == 0 {
        return false;
    }
    let taken = pack(world).map_or(0, |pack| pack.take(&items, &plan.item, left, MOST_PLACES));
    if taken == 0 {
        objects.raise(row, "not_taken", who);
        objects.say(NO_ROOM);
        return false;
    }
    if let Some(state) = row.entity.and_then(|it| world.get_mut::<ItemState>(it)) {
        state.left = left - taken;
    }
    objects.raise(row, "taken", who);
    objects.sound(&item.sound, plan.at);
    objects.noise(plan.at, item.loudness.to_fx() / Fx::from_int(100));
    objects.say(&format!("You have the {}", item.label));
    true
}

pub(crate) fn act_used(objects: &mut Objects, world: &mut World, row: &Row, plan: &ItemPlan) {
    if is_there(world, row) {
        take(objects, world, row, plan, Some(Thing::Player));
    } else {
        objects.note(row, None, "cannot be used: it was taken already");
    }
}

pub(crate) fn keep(world: &World, row: &Row, plan: &ItemPlan, done: &mut ObjectProgress) {
    let state = row.entity.and_then(|it| world.get::<ItemState>(it));
    if let Some(state) = state {
        done.taken = plan.at_start(row).left.saturating_sub(state.left);
    }
}

pub(crate) fn lay(world: &mut World, row: &Row, done: &ObjectProgress) {
    let state = row.entity.and_then(|it| world.get_mut::<ItemState>(it));
    if let Some(state) = state {
        state.left = state.left.saturating_sub(done.taken);
    }
}
