use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, Entity, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{Body as Pose, Mobility, PhysicsError, PhysicsWorld, Placement, Rotation};
use tickora_project::Object;
use tickora_script::Thing;

use crate::events::hash_text;
use crate::loose::LoosePlan;
use crate::plan::{Body, Plan, Row};
use crate::progress::ObjectProgress;
use crate::stages::Objects;
use crate::volume::Volume;
use crate::waiting::ticks;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StickState {
    pub holds: Option<String>,
    from: Placement,
    ticks: u32,
    lets_go: bool,
    came_out: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct StickPlan {
    volume: Volume,
    turn: Rotation,
    fits: String,
    fits_named: String,
    turns: bool,
    ticks: u32,
    pub lets_out: bool,
    in_sound: String,
    out_sound: String,
    loudness: Fx,
}

impl Component for StickState {
    const NAME: &'static str = "stick_area";

    fn hash_into(&self, hasher: &mut StateHasher) {
        for id in [&self.holds, &self.came_out] {
            hash_text(hasher, id.as_deref().unwrap_or_default());
        }
        let Placement { at, turn } = self.from;
        for part in [at.x, at.y, at.z, turn.x, turn.y, turn.z, turn.w] {
            part.hash_into(hasher);
        }
        hasher.write_u32(self.ticks);
        hasher.write_bool(self.lets_go);
    }

    fn fields(&self) -> Fields {
        let holds = self.holds.clone().unwrap_or_default();
        vec![
            ("holds", FieldValue::Text(holds)),
            ("ticks", FieldValue::Int(self.ticks.into())),
        ]
    }
}

impl StickPlan {
    pub fn new(object: &Object, row: &Row) -> StickPlan {
        let [pitch, yaw, roll] = row.turn;
        StickPlan {
            volume: Volume::new(object, row.size()),
            turn: Rotation::from_degrees(pitch, yaw, roll),
            fits: row.text("fits"),
            fits_named: row.text("fits_named").to_lowercase(),
            turns: row.flag("turns"),
            ticks: ticks(row.number("time")),
            lets_out: row.flag("lets_out"),
            in_sound: row.text("in_sound"),
            out_sound: row.text("out_sound"),
            loudness: row.share("loudness"),
        }
    }

    fn takes(&self, thing: &Row) -> bool {
        if self.fits.is_empty() {
            thing.name.to_lowercase().contains(&self.fits_named)
        } else {
            thing.id == self.fits
        }
    }

    fn place_of(&self, loose: &LoosePlan, state: &StickState) -> Placement {
        let turn = if self.turns {
            self.turn
        } else {
            state.from.turn
        };
        let goal = Placement {
            at: loose.stands_when_its_middle_is(self.volume.middle(), turn),
            turn,
        };
        if state.ticks >= self.ticks {
            return goal;
        }
        let share = Fx::from_ratio(state.ticks.into(), self.ticks.into());
        let between = |from: Fx, to: Fx| from + (to - from) * share;
        let from = state.from;
        Placement {
            at: Location::new(
                between(from.at.x, goal.at.x),
                between(from.at.y, goal.at.y),
                between(from.at.z, goal.at.z),
            ),
            turn: from.turn.towards(goal.turn, share),
        }
    }
}

fn state_of<'a>(world: &'a World, row: &Row) -> Option<&'a StickState> {
    world.get::<StickState>(row.entity?)
}

fn loose_of<'a>(plan: &'a Plan, id: &str) -> Option<(&'a Row, &'a LoosePlan, Entity)> {
    let row = plan.row(id)?;
    match &row.body {
        Body::Loose(loose) => Some((row, loose, row.entity?)),
        _ => None,
    }
}

fn areas(plan: &Plan) -> impl Iterator<Item = (&Row, &StickPlan)> {
    plan.rows.iter().filter_map(|row| match &row.body {
        Body::Stick(stick) => Some((row, stick.as_ref())),
        _ => None,
    })
}

pub(crate) fn act(world: &mut World, row: &Row) -> bool {
    let state = row.entity.and_then(|it| world.get_mut::<StickState>(it));
    let Some(state) = state.filter(|state| state.holds.is_some()) else {
        return false;
    };
    !std::mem::replace(&mut state.lets_go, true)
}

pub(crate) fn is_full(world: &World, row: &Row) -> Option<bool> {
    state_of(world, row).map(|state| state.holds.is_some())
}

pub(crate) fn keep(world: &World, row: &Row, done: &mut ObjectProgress) {
    done.holds = state_of(world, row).and_then(|state| state.holds.clone());
}

pub(crate) fn lay(world: &mut World, row: &Row, done: &ObjectProgress) {
    let state = row.entity.and_then(|it| world.get_mut::<StickState>(it));
    if let (Some(state), Some(id)) = (state, &done.holds) {
        *state = StickState {
            holds: Some(id.clone()),
            ticks: u32::MAX,
            ..StickState::default()
        };
    }
}

impl Objects {
    pub fn sticks_in<'a>(&self, world: &'a World, id: &str) -> Option<String> {
        let plan = self.plan();
        let mut areas = areas(&plan);
        let holds = |row: &Row| state_of(world, row)?.holds.clone();
        areas
            .find(|(row, _)| holds(row).as_deref() == Some(id))
            .map(|(row, _)| row.id.clone())
    }

    pub(crate) fn may_be_taken_out(&self, world: &World, id: &str) -> bool {
        let plan = self.plan();
        let area = self.sticks_in(world, id);
        let row = area.and_then(|area| plan.row(&area));
        row.is_none_or(|row| match (&row.body, state_of(world, row)) {
            (Body::Stick(stick), Some(state)) => stick.lets_out && state.ticks >= stick.ticks,
            _ => true,
        })
    }

    pub(crate) fn slides_into_its_place(&self, world: &World, id: &str) -> bool {
        let plan = self.plan();
        areas(&plan).any(|(row, stick)| {
            state_of(world, row).is_some_and(|state| {
                state.holds.as_deref() == Some(id) && state.ticks < stick.ticks
            })
        })
    }

    pub(crate) fn take_out(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        id: &str,
    ) -> Result<(), PhysicsError> {
        let plan = self.plan();
        let area = self.sticks_in(world, id);
        let Some(row) = area.and_then(|area| plan.row(&area)) else {
            return Ok(());
        };
        let (Body::Stick(stick), Some(entity)) = (&row.body, row.entity) else {
            return Ok(());
        };
        if let Some(state) = world.get_mut::<StickState>(entity) {
            *state = StickState {
                came_out: state.holds.take(),
                ..StickState::default()
            };
        }
        if let Some((_, loose, thing)) = loose_of(&plan, id) {
            let pose = world.get::<Pose>(thing).copied();
            let place = pose.map_or_else(|| loose.pose_at_start().place, |pose| pose.place);
            physics.remove_body(thing);
            loose.put_at(thing, physics, place)?;
        }
        self.raise(row, "came_out", Some(Thing::Object(id.to_string())));
        self.sound(&stick.out_sound, stick.volume.middle());
        self.noise(stick.volume.middle(), stick.loudness);
        Ok(())
    }

    pub(crate) fn hold_what_sticks(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
    ) -> Result<(), PhysicsError> {
        let plan = self.plan();
        for (row, stick) in areas(&plan) {
            let Some(state) = state_of(world, row).cloned() else {
                continue;
            };
            match &state.holds {
                Some(id) if state.lets_go => self.take_out(world, physics, id)?,
                Some(id) => self.hold_in_its_place(world, physics, (row, stick), id)?,
                None => self.snap_in(world, physics, (row, stick), &state)?,
            }
        }
        Ok(())
    }

    fn hold_in_its_place(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        (row, stick): (&Row, &StickPlan),
        id: &str,
    ) -> Result<(), PhysicsError> {
        let plan = self.plan();
        let Some(entity) = row.entity else {
            return Ok(());
        };
        let thing = loose_of(&plan, id).filter(|_| !self.is_gone_to_pieces(id));
        let Some((_, loose, thing)) = thing else {
            if let Some(state) = world.get_mut::<StickState>(entity) {
                *state = StickState::default();
            }
            self.raise(row, "came_out", Some(Thing::Object(id.to_string())));
            return Ok(());
        };
        let Some(state) = world.get_mut::<StickState>(entity) else {
            return Ok(());
        };
        state.ticks = state.ticks.saturating_add(1).min(stick.ticks);
        let is_there = state.ticks == stick.ticks;
        let place = stick.place_of(loose, state);
        let setup = physics.setup(thing).map(|setup| setup.mobility);
        if is_there && setup != Some(Mobility::Static) {
            physics.remove_body(thing);
            physics.spawn_body(thing, loose.setup_held_fast(), place)?;
        }
        if let Some(pose) = world.get_mut::<Pose>(thing) {
            *pose = Pose {
                place,
                velocity: Location::default(),
                spin: Location::default(),
                asleep: is_there,
            };
        }
        Ok(())
    }

    fn snap_in(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        (row, stick): (&Row, &StickPlan),
        state: &StickState,
    ) -> Result<(), PhysicsError> {
        let plan = self.plan();
        let is_inside = |world: &World, id: &str| {
            let pose = loose_of(&plan, id).and_then(|(_, loose, entity)| {
                let pose = world.get::<Pose>(entity)?;
                Some(loose.middle(pose))
            });
            pose.is_some_and(|middle| stick.volume.contains(middle))
        };
        let Some(entity) = row.entity else {
            return Ok(());
        };
        if let Some(out) = &state.came_out
            && !is_inside(world, out)
            && let Some(state) = world.get_mut::<StickState>(entity)
        {
            state.came_out = None;
        }
        if !row.is_on(world) || self.has_ended() {
            return Ok(());
        }
        let fitting = plan.rows.iter().find(|thing| {
            matches!(&thing.body, Body::Loose(loose) if !loose.is_fixed)
                && stick.takes(thing)
                && thing.is_on(world)
                && state.came_out.as_ref() != Some(&thing.id)
                && !self.is_gone_to_pieces(&thing.id)
                && is_inside(world, &thing.id)
                && self.sticks_in(world, &thing.id).is_none()
        });
        let Some(thing) = fitting else {
            return Ok(());
        };
        if self.in_his_hand() == Some(thing.id.as_str()) {
            self.let_go(world, physics);
        }
        let Some(pose) = thing.entity.and_then(|it| world.get::<Pose>(it).copied()) else {
            return Ok(());
        };
        if let Some(thing) = thing.entity {
            physics.remove_body(thing);
        }
        if let Some(state) = world.get_mut::<StickState>(entity) {
            *state = StickState {
                holds: Some(thing.id.clone()),
                from: pose.place,
                ..StickState::default()
            };
        }
        self.raise(row, "went_in", Some(Thing::Object(thing.id.clone())));
        self.sound(&stick.in_sound, stick.volume.middle());
        self.noise(stick.volume.middle(), stick.loudness);
        self.hold_in_its_place(world, physics, (row, stick), &thing.id)
    }
}
