use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_play::Prompt;
use tickora_project::Object;
use tickora_script::Thing;

use crate::crossing::Crossing;
use crate::hand::Offer;
use crate::plan::Row;
use crate::progress::{ObjectProgress, changed};
use crate::stages::{Objects, Seen};
use crate::volume::Volume;

const ARRIVED_INSIDE: &str = "arrived_inside";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExitState {
    pub locked: bool,
    pub player_inside: bool,
    #[serde(default)]
    pub arrived_inside: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct ExitPlan {
    volume: Volume,
    by_walking_in: bool,
    prompt: String,
    locked_text: String,
    ending: String,
    sound: String,
    leads_to: Option<Goal>,
    is_followed: bool,
    is_nowhere: bool,
}

#[derive(Clone, Debug)]
struct Goal {
    level: String,
    arrival: String,
}

impl Component for ExitState {
    const NAME: &'static str = "exit";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.locked);
        hasher.write_bool(self.player_inside);
        if self.arrived_inside {
            hasher.write_len_prefixed(ARRIVED_INSIDE.as_bytes());
        }
    }

    fn fields(&self) -> Fields {
        vec![
            ("locked", FieldValue::Bool(self.locked)),
            ("player_inside", FieldValue::Bool(self.player_inside)),
            ("arrived_inside", FieldValue::Bool(self.arrived_inside)),
        ]
    }
}

impl ExitState {
    pub(crate) fn new(locked: bool) -> ExitState {
        ExitState {
            locked,
            player_inside: false,
            arrived_inside: false,
        }
    }
}

impl ExitPlan {
    pub fn new(object: &Object, row: &Row, is_nowhere: bool) -> ExitPlan {
        let level = row.text("leads_to");
        ExitPlan {
            volume: Volume::new(object, row.size()),
            by_walking_in: row.text("leave_by") == "walking_in",
            prompt: row.text("prompt"),
            locked_text: row.text("locked_text"),
            ending: row.text("ending"),
            sound: row.text("sound"),
            leads_to: (!level.is_empty()).then(|| Goal {
                level,
                arrival: row.text("arrives_at"),
            }),
            is_followed: row.flag("followed"),
            is_nowhere,
        }
    }
}

fn state<'a>(world: &'a mut World, row: &Row) -> Option<&'a mut ExitState> {
    world.get_mut(row.entity?)
}

fn try_it(objects: &mut Objects, row: &Row, plan: &ExitPlan, locked: bool) {
    if locked || plan.is_nowhere {
        objects.raise(row, "tried_locked", Some(Thing::Player));
        objects.say(&plan.locked_text);
        if plan.is_nowhere {
            objects.mistake(row, "leads nowhere: the warnings of this level say why");
        }
        return;
    }
    if plan.leads_to.is_some() && objects.crossing().is_some() {
        objects.note(row, None, "is not used: the player is leaving already");
        return;
    }
    objects.raise(row, "used", Some(Thing::Player));
    objects.sound(&plan.sound, plan.volume.middle());
    match &plan.leads_to {
        None => objects.end(true, &plan.ending),
        Some(goal) => objects.leave(Crossing {
            exit: row.id.clone(),
            into: goal.level.clone(),
            arrives_at: goal.arrival.clone(),
            sound: plan.sound.clone(),
            is_followed: plan.is_followed,
        }),
    }
}

pub(crate) fn leave(
    objects: &mut Objects,
    world: &World,
    row: &Row,
    plan: &ExitPlan,
) -> Result<(), &'static str> {
    let state = row.entity.and_then(|it| world.get::<ExitState>(it));
    if objects.has_ended() {
        Err("the game has ended")
    } else if state.is_none_or(|state| state.locked) {
        Err("it is locked")
    } else {
        try_it(objects, row, plan, false);
        Ok(())
    }
}

pub(crate) fn arrive(world: &mut World, row: &Row, plan: &ExitPlan, feet: Location) {
    if let Some(state) = state(world, row).filter(|_| plan.by_walking_in) {
        state.player_inside = plan.volume.contains(feet);
        state.arrived_inside = state.player_inside;
    }
}

pub(crate) fn step_out(world: &mut World, row: &Row, plan: &ExitPlan, feet: Location) {
    if let Some(state) = state(world, row).filter(|state| state.arrived_inside) {
        state.arrived_inside = plan.volume.contains(feet);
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
    state.arrived_inside &= state.player_inside;
    let wants_out = state.player_inside && !state.arrived_inside && !(state.locked && was_inside);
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

pub(crate) fn keep(world: &World, row: &Row, done: &mut ObjectProgress) {
    let state = row.entity.and_then(|it| world.get::<ExitState>(it));
    done.locked = state.and_then(|state| changed(state.locked, &row.flag("locked")));
}

pub(crate) fn lay(world: &mut World, row: &Row, done: &ObjectProgress) {
    if let (Some(state), Some(locked)) = (state(world, row), done.locked) {
        state.locked = locked;
    }
}
