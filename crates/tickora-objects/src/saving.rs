use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::hash::StateHasher;
use tickora_play::Prompt;
use tickora_project::{Hundredths, Object, Saving};
use tickora_script::Thing;

use crate::hand::Offer;
use crate::plan::Row;
use crate::progress::ObjectProgress;
use crate::stages::{Objects, Seen};
use crate::volume::Volume;

const SIDE_CM: i16 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    ByHand,
    Checkpoint,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavePlaceState {
    pub times_used: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckpointState {
    pub reached: bool,
    pub player_inside: bool,
    pub waits: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct SavePlacePlan {
    volume: Volume,
    most: Option<u32>,
    sound: String,
    saving: Saving,
}

#[derive(Clone, Debug)]
pub(crate) struct CheckpointPlan {
    volume: Volume,
    once: bool,
}

impl Component for SavePlaceState {
    const NAME: &'static str = "save_place";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.times_used);
    }

    fn fields(&self) -> Fields {
        vec![("times_used", FieldValue::Int(self.times_used.into()))]
    }
}

impl Component for CheckpointState {
    const NAME: &'static str = "checkpoint";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.reached);
        hasher.write_bool(self.player_inside);
        hasher.write_bool(self.waits);
    }

    fn fields(&self) -> Fields {
        vec![
            ("reached", FieldValue::Bool(self.reached)),
            ("player_inside", FieldValue::Bool(self.player_inside)),
            ("waits", FieldValue::Bool(self.waits)),
        ]
    }
}

impl SavePlacePlan {
    pub fn new(object: &Object, row: &Row, saving: Saving) -> SavePlacePlan {
        SavePlacePlan {
            volume: Volume::new(object, [Hundredths::whole(SIDE_CM); 3]),
            most: Some(row.count("times")).filter(|times| *times > 0),
            sound: row.text("sound"),
            saving,
        }
    }

    fn has_burned_out(&self, state: &SavePlaceState) -> bool {
        self.most.is_some_and(|most| state.times_used >= most)
    }
}

impl CheckpointPlan {
    pub fn new(object: &Object, row: &Row) -> CheckpointPlan {
        CheckpointPlan {
            volume: Volume::new(object, row.size()),
            once: row.flag("once"),
        }
    }
}

pub(crate) fn offer(world: &World, row: &Row, plan: &SavePlacePlan) -> Option<Offer> {
    let state = world.get::<SavePlaceState>(row.entity?)?;
    (plan.saving == Saving::Places).then(|| Offer {
        prompt: if plan.has_burned_out(state) {
            Prompt::notice("it has burned out")
        } else {
            Prompt::offer("save the game")
        },
        volumes: vec![plan.volume.clone()],
    })
}

pub(crate) fn act_used(objects: &mut Objects, world: &mut World, row: &Row, plan: &SavePlacePlan) {
    if plan.saving != Saving::Places {
        let way = plan.saving.name();
        let what = format!("cannot be used: \"saving\" of this project is {way:?}");
        objects.note(row, None, &what);
        return;
    }
    let state = row
        .entity
        .and_then(|it| world.get_mut::<SavePlaceState>(it));
    let Some(state) = state.filter(|state| !plan.has_burned_out(state)) else {
        objects.note(row, None, "cannot be used: it has burned out");
        return;
    };
    state.times_used = state.times_used.saturating_add(1);
    objects.raise(row, "saved", Some(Thing::Player));
    objects.sound(&plan.sound, plan.volume.middle());
    objects.want(Wanted::ByHand);
    objects.place_was_used(row);
}

pub(crate) fn give_back_a_use(objects: &mut Objects, world: &mut World, place: u16) {
    let plan = objects.plan();
    let Some(row) = plan.rows.get(usize::from(place)) else {
        return;
    };
    let state = row
        .entity
        .and_then(|it| world.get_mut::<SavePlaceState>(it));
    if let Some(state) = state.filter(|state| state.times_used > 0) {
        state.times_used -= 1;
        objects.note(row, None, "has a use given back: the game was not saved");
    }
}

impl Objects {
    pub(crate) fn is_hunted(&self, world: &World) -> bool {
        self.is_followed || self.creatures(world).any(|it| it.is_hunting)
    }
}

pub(crate) fn save_now(objects: &mut Objects, world: &mut World, row: &Row) -> bool {
    let state = row
        .entity
        .and_then(|it| world.get_mut::<CheckpointState>(it));
    let Some(state) = state.filter(|state| !state.waits) else {
        return false;
    };
    state.waits = true;
    if objects.is_hunted(world) {
        objects.note(row, None, "saves once no creature hunts");
    }
    true
}

pub(crate) fn look(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    plan: &CheckpointPlan,
    seen: &Seen,
) {
    let state = row
        .entity
        .and_then(|it| world.get_mut::<CheckpointState>(it));
    let Some(state) = state.filter(|_| !objects.has_ended()) else {
        return;
    };
    let was_inside = std::mem::replace(&mut state.player_inside, plan.volume.contains(seen.feet));
    if !state.player_inside || was_inside || (plan.once && state.reached) {
        return;
    }
    state.reached = true;
    objects.raise(row, "reached", Some(Thing::Player));
    save_now(objects, world, row);
}

pub(crate) fn save_what_waits(objects: &mut Objects, world: &mut World) {
    if objects.has_ended() || objects.is_hunted(world) {
        return;
    }
    let mut is_wanted = objects.save_on_arrival();
    for (_, state) in world.query_mut::<CheckpointState>() {
        is_wanted |= std::mem::take(&mut state.waits);
    }
    if is_wanted {
        objects.want(Wanted::Checkpoint);
    }
}

pub(crate) fn keep_a_place(world: &World, row: &Row, done: &mut ObjectProgress) {
    let state = row.entity.and_then(|it| world.get::<SavePlaceState>(it));
    done.used = state.map_or(0, |state| state.times_used);
}

pub(crate) fn lay_a_place(world: &mut World, row: &Row, done: &ObjectProgress) {
    let state = row
        .entity
        .and_then(|it| world.get_mut::<SavePlaceState>(it));
    if let Some(state) = state {
        state.times_used = done.used;
    }
}

pub(crate) fn keep_a_checkpoint(world: &World, row: &Row, done: &mut ObjectProgress) {
    let state = row.entity.and_then(|it| world.get::<CheckpointState>(it));
    let state = state.copied().unwrap_or_default();
    done.reached = state.reached;
    done.inside = state.player_inside;
    done.waits = state.waits;
}

pub(crate) fn lay_a_checkpoint(world: &mut World, row: &Row, done: &ObjectProgress) {
    let state = row
        .entity
        .and_then(|it| world.get_mut::<CheckpointState>(it));
    if let Some(state) = state {
        *state = CheckpointState {
            reached: done.reached,
            player_inside: done.inside,
            waits: done.waits,
        };
    }
}

pub(crate) fn was_reached(world: &World, row: &Row) -> bool {
    let Some(entity) = row.entity else {
        return false;
    };
    let place = world.get::<SavePlaceState>(entity);
    let checkpoint = world.get::<CheckpointState>(entity);
    place.is_some_and(|place| place.times_used > 0) || checkpoint.is_some_and(|it| it.reached)
}
