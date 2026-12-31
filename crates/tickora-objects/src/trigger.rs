use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_play::Prompt;
use tickora_project::Object;
use tickora_script::Thing;

use crate::events::hash_thing;
use crate::hand::Offer;
use crate::plan::Row;
use crate::progress::ObjectProgress;
use crate::stages::{Objects, Seen};
use crate::volume::Volume;
use crate::waiting::ticks;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggerState {
    pub inside: Vec<Thing>,
    pub ticks_looked_at: u32,
    pub look_is_told: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct TriggerPlan {
    volume: Volume,
    counts_the_player: bool,
    counts_creatures: bool,
    look_distance: Fx,
    look_ticks: u32,
    prompt: String,
    message: String,
}

impl Component for TriggerState {
    const NAME: &'static str = "trigger";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u64(self.inside.len() as u64);
        for thing in &self.inside {
            hash_thing(hasher, Some(thing));
        }
        hasher.write_u32(self.ticks_looked_at);
        hasher.write_bool(self.look_is_told);
    }

    fn fields(&self) -> Fields {
        vec![
            ("inside", FieldValue::Int(self.inside.len() as i64)),
            (
                "ticks_looked_at",
                FieldValue::Int(self.ticks_looked_at.into()),
            ),
            ("look_is_told", FieldValue::Bool(self.look_is_told)),
        ]
    }
}

impl TriggerPlan {
    pub fn new(object: &Object, row: &Row) -> TriggerPlan {
        let who = row.text("who");
        TriggerPlan {
            volume: Volume::new(object, row.size()),
            counts_the_player: who != "creature",
            counts_creatures: who != "player",
            look_distance: row.number("look_distance").to_fx(),
            look_ticks: ticks(row.number("look_time")).max(1),
            prompt: row.text("prompt"),
            message: row.text("message"),
        }
    }

    fn who_is_inside(&self, seen: &Seen) -> Vec<Thing> {
        let player = self.counts_the_player && self.volume.contains(seen.feet);
        let creatures = seen.creatures.iter();
        let creatures = creatures
            .filter(|(_, at)| self.counts_creatures && self.volume.contains(*at))
            .map(|(id, _)| Thing::Object(id.clone()));
        let mut inside: Vec<Thing> = player.then_some(Thing::Player).into_iter().collect();
        inside.extend(creatures);
        inside.sort();
        inside
    }

    fn is_looked_at(&self, seen: &Seen) -> bool {
        self.look_distance > Fx::ZERO
            && self
                .volume
                .met_by(seen.eye, seen.gaze, self.look_distance)
                .is_some_and(|at| (seen.is_clear)(seen.eye, at))
    }
}

pub(crate) fn offer(plan: &TriggerPlan) -> Option<Offer> {
    (!plan.prompt.is_empty()).then(|| Offer {
        prompt: Prompt::offer(plan.prompt.clone()),
        volumes: vec![plan.volume.clone()],
    })
}

pub(crate) fn act_used(objects: &mut Objects, row: &Row, plan: &TriggerPlan) {
    if plan.prompt.is_empty() {
        objects.note(row, None, "cannot be used: it has no prompt");
        return;
    }
    objects.raise(row, "used", Some(Thing::Player));
    objects.say(&plan.message);
}

pub(crate) fn look(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    plan: &TriggerPlan,
    seen: &Seen,
) {
    let Some(state) = row
        .entity
        .and_then(|entity| world.get_mut::<TriggerState>(entity))
    else {
        return;
    };
    let inside = plan.who_is_inside(seen);
    let before = std::mem::replace(&mut state.inside, inside);
    let inside = state.inside.clone();
    let looked = plan.is_looked_at(seen);
    state.ticks_looked_at = if looked {
        (state.ticks_looked_at + 1).min(plan.look_ticks)
    } else {
        0
    };
    let told = state.look_is_told;
    state.look_is_told = looked && (told || state.ticks_looked_at == plan.look_ticks);
    let is_new_look = state.look_is_told && !told;
    if before.is_empty() && !inside.is_empty() {
        objects.raise(row, "entered", inside.first().cloned());
    }
    if inside.contains(&Thing::Player) && !before.contains(&Thing::Player) {
        objects.say(&plan.message);
    }
    if !before.is_empty() && inside.is_empty() {
        objects.raise(row, "left", before.last().cloned());
    }
    if is_new_look {
        objects.raise(row, "looked_at", Some(Thing::Player));
    }
}

impl TriggerState {
    pub fn is_occupied(&self) -> bool {
        !self.inside.is_empty()
    }
}

pub(crate) fn keep(world: &World, row: &Row, done: &mut ObjectProgress) {
    let state = row.entity.and_then(|it| world.get::<TriggerState>(it));
    let Some(state) = state else {
        return;
    };
    done.inside = state.inside.contains(&Thing::Player);
    done.looked_at = state.look_is_told;
}

pub(crate) fn lay(world: &mut World, row: &Row, plan: &TriggerPlan, done: &ObjectProgress) {
    let state = row.entity.and_then(|it| world.get_mut::<TriggerState>(it));
    let Some(state) = state else {
        return;
    };
    if done.inside {
        state.inside = vec![Thing::Player];
    }
    if done.looked_at {
        (state.look_is_told, state.ticks_looked_at) = (true, plan.look_ticks);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tickora_project::Hundredths;

    #[test]
    fn a_third_of_a_second_is_twenty_ticks() {
        assert_eq!(ticks(Hundredths::new(33).unwrap()), 20);
    }
}
