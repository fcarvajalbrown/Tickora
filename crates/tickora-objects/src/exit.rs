use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::hash::StateHasher;
use tickora_play::Prompt;
use tickora_project::Object;
use tickora_script::Thing;

use crate::hand::Offer;
use crate::plan::Row;
use crate::stages::{Objects, Seen};
use crate::volume::Volume;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExitState {
    pub locked: bool,
    pub player_inside: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct ExitPlan {
    volume: Volume,
    by_walking_in: bool,
    prompt: String,
    locked_text: String,
    ending: String,
    sound: String,
}

impl Component for ExitState {
    const NAME: &'static str = "exit";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.locked);
        hasher.write_bool(self.player_inside);
    }

    fn fields(&self) -> Fields {
        vec![
            ("locked", FieldValue::Bool(self.locked)),
            ("player_inside", FieldValue::Bool(self.player_inside)),
        ]
    }
}

impl ExitState {
    pub(crate) fn new(locked: bool) -> ExitState {
        ExitState {
            locked,
            player_inside: false,
        }
    }
}

impl ExitPlan {
    pub fn new(object: &Object, row: &Row) -> ExitPlan {
        ExitPlan {
            volume: Volume::new(object, row.size()),
            by_walking_in: row.text("leave_by") == "walking_in",
            prompt: row.text("prompt"),
            locked_text: row.text("locked_text"),
            ending: row.text("ending"),
            sound: row.text("sound"),
        }
    }
}

fn state<'a>(world: &'a mut World, row: &Row) -> Option<&'a mut ExitState> {
    world.get_mut(row.entity?)
}

fn try_it(objects: &mut Objects, row: &Row, plan: &ExitPlan, locked: bool) {
    if locked {
        objects.raise(row, "tried_locked", Some(Thing::Player));
        objects.say(&plan.locked_text);
    } else {
        objects.raise(row, "used", Some(Thing::Player));
        objects.sound(&plan.sound, plan.volume.middle());
        objects.end(true, &plan.ending);
    }
}

pub(crate) fn offer(plan: &ExitPlan) -> Option<Offer> {
    (!plan.by_walking_in).then(|| Offer {
        prompt: Prompt::offer(plan.prompt.clone()),
        volumes: vec![plan.volume.clone()],
    })
}

pub(crate) fn act_used(objects: &mut Objects, world: &mut World, row: &Row, plan: &ExitPlan) {
    if plan.by_walking_in {
        objects.note(row, None, "cannot be used: one leaves by walking in");
    } else if let Some(state) = state(world, row) {
        try_it(objects, row, plan, state.locked);
    }
}

pub(crate) fn look(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    plan: &ExitPlan,
    seen: &Seen,
) {
    let Some(state) = state(world, row).filter(|_| plan.by_walking_in) else {
        return;
    };
    let was_inside = state.player_inside;
    state.player_inside = plan.volume.contains(seen.feet);
    let wants_out = state.player_inside && !(state.locked && was_inside);
    let locked = state.locked;
    if wants_out && !objects.has_ended() {
        try_it(objects, row, plan, locked);
    }
}

pub(crate) fn act(world: &mut World, row: &Row, action: &str) -> bool {
    let locked = action == "lock";
    let state = state(world, row).filter(|state| state.locked != locked);
    state.map(|state| state.locked = locked).is_some()
}
