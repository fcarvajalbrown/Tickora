use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_play::Prompt;
use tickora_project::{Hundredths, Object};
use tickora_script::Thing;

use crate::hand::Offer;
use crate::plan::Row;
use crate::progress::ObjectProgress;
use crate::stages::Objects;
use crate::volume::Volume;
use crate::waiting::ticks;

const SIDE_CM: i16 = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OilState {
    pub taken: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct OilPlan {
    volume: Volume,
    at: Location,
    ticks: u32,
    loudness: Fx,
    sound: String,
}

impl Component for OilState {
    const NAME: &'static str = "lamp_oil";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.taken);
    }

    fn fields(&self) -> Fields {
        vec![("taken", FieldValue::Bool(self.taken))]
    }
}

impl OilPlan {
    pub fn new(object: &Object, row: &Row) -> OilPlan {
        OilPlan {
            volume: Volume::new(object, [Hundredths::whole(SIDE_CM); 3]),
            at: Volume::place_of(object),
            ticks: ticks(row.number("seconds")),
            loudness: row.share("loudness"),
            sound: row.text("sound"),
        }
    }
}

pub(crate) fn offer(world: &World, row: &Row, plan: &OilPlan) -> Option<Offer> {
    let state = world.get::<OilState>(row.entity?)?;
    (!state.taken).then(|| Offer {
        prompt: Prompt::offer("fill the lamp"),
        volumes: vec![plan.volume.clone()],
    })
}

pub(crate) fn act_used(objects: &mut Objects, world: &mut World, row: &Row, plan: &OilPlan) {
    let state = row.entity.and_then(|it| world.get_mut::<OilState>(it));
    let was_taken = state.is_none_or(|state| std::mem::replace(&mut state.taken, true));
    if was_taken {
        objects.note(row, None, "cannot be used: it was taken already");
        return;
    }
    objects.raise(row, "taken", Some(Thing::Player));
    objects.sound(&plan.sound, plan.at);
    objects.noise(plan.at, plan.loudness);
    objects.pour(plan.ticks);
}

pub(crate) fn keep(world: &World, row: &Row, done: &mut ObjectProgress) {
    let state = row.entity.and_then(|it| world.get::<OilState>(it));
    done.taken = u32::from(state.is_some_and(|state| state.taken));
}

pub(crate) fn lay(world: &mut World, row: &Row, done: &ObjectProgress) {
    let state = row.entity.and_then(|it| world.get_mut::<OilState>(it));
    if let Some(state) = state {
        state.taken = done.taken > 0;
    }
}
