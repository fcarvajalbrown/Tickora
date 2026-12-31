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

const SIDE_CM: i16 = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeyState {
    #[default]
    Lying,
    Carried,
    Gone,
}

#[derive(Clone, Debug)]
pub(crate) struct KeyPlan {
    volume: Volume,
    at: Location,
    label: String,
    is_used_up: bool,
    loudness: Fx,
    sound: String,
}

impl Component for KeyState {
    const NAME: &'static str = "key";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u8(match self {
            KeyState::Lying => 0,
            KeyState::Carried => 1,
            KeyState::Gone => 2,
        });
    }

    fn fields(&self) -> Fields {
        let state = match self {
            KeyState::Lying => "lying",
            KeyState::Carried => "carried",
            KeyState::Gone => "gone",
        };
        vec![("state", FieldValue::Text(state.to_string()))]
    }
}

impl KeyState {
    pub(crate) fn answer(self, reading: &str) -> bool {
        match reading {
            "is_carried" => self == KeyState::Carried,
            _ => self != KeyState::Lying,
        }
    }
}

impl KeyPlan {
    pub fn new(object: &Object, row: &Row) -> KeyPlan {
        let names = [row.text("label"), row.name.clone(), "key".to_string()];
        let label = names.into_iter().find(|name| !name.is_empty());
        KeyPlan {
            volume: Volume::new(object, [Hundredths::whole(SIDE_CM); 3]),
            at: Volume::place_of(object),
            label: label.unwrap_or_default(),
            is_used_up: row.flag("used_up"),
            loudness: row.share("loudness"),
            sound: row.text("sound"),
        }
    }
}

fn state<'a>(world: &'a mut World, row: &Row) -> Option<&'a mut KeyState> {
    world.get_mut(row.entity?)
}

pub(crate) fn is_carried(world: &World, row: &Row) -> bool {
    let state = row.entity.and_then(|it| world.get::<KeyState>(it));
    row.is_on(world) && state == Some(&KeyState::Carried)
}

pub(crate) fn offer(world: &World, row: &Row, plan: &KeyPlan) -> Option<Offer> {
    let state = world.get::<KeyState>(row.entity?)?;
    (*state == KeyState::Lying).then(|| Offer {
        prompt: Prompt::offer(format!("take the {}", plan.label)),
        volumes: vec![plan.volume.clone()],
    })
}

pub(crate) fn take(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    plan: &KeyPlan,
    who: Option<Thing>,
) -> bool {
    let lying = state(world, row).filter(|state| **state == KeyState::Lying);
    let Some(state) = lying else {
        return false;
    };
    *state = KeyState::Carried;
    objects.raise(row, "taken", who);
    objects.sound(&plan.sound, plan.at);
    objects.noise(plan.at, plan.loudness);
    objects.say(&format!("You have the {}", plan.label));
    true
}

pub(crate) fn act_used(objects: &mut Objects, world: &mut World, row: &Row, plan: &KeyPlan) {
    if !take(objects, world, row, plan, Some(Thing::Player)) {
        objects.note(row, None, "cannot be used: it was taken already");
    }
}

pub(crate) fn unlocked_a_door(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    plan: &KeyPlan,
    who: Option<Thing>,
) {
    if let Some(state) = state(world, row).filter(|_| plan.is_used_up) {
        *state = KeyState::Gone;
    }
    objects.raise(row, "used", who);
}

pub(crate) fn keep(world: &World, row: &Row, done: &mut ObjectProgress) {
    let state = row.entity.and_then(|it| world.get::<KeyState>(it));
    let state = state.copied().unwrap_or_default();
    done.taken = u32::from(state != KeyState::Lying);
    done.used_up = state == KeyState::Gone;
}

pub(crate) fn lay(world: &mut World, row: &Row, done: &ObjectProgress) {
    if let Some(state) = state(world, row).filter(|_| done.taken > 0) {
        *state = if done.used_up {
            KeyState::Gone
        } else {
            KeyState::Carried
        };
    }
}
