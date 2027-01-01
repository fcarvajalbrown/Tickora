use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{
    Body as Pose, BodySetup, Lift, Mobility, Passenger, PhysicalMaterial, PhysicsError,
    PhysicsWorld, Placed, Placement, Rotation, Shape, Struck,
};
use tickora_play::Prompt;
use tickora_play::mover::distance;
use tickora_script::Thing;

use crate::crank;
use crate::events::{hash_thing, name_of};
use crate::hand::Offer;
use crate::plan::{Body, Plan, Row};
use crate::progress::{ObjectProgress, share_of};
use crate::sound::Playing;
use crate::stages::Objects;
use crate::volume::Volume;

const FREE_AGAIN_AFTER: u32 = 30;
const HEARD_TO: Fx = Fx::from_int(2_400);
const NOT_MOVED: Fx = Fx::from_raw(Fx::ONE.raw() / 1_000);

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiftState {
    pub moves: bool,
    pub is_blocked: bool,
    pub told_of_it: bool,
    pub ticks_free: u32,
    pub ticks: u32,
    pub by: Option<Thing>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LiftPlan {
    setup: BodySetup,
    low: Placement,
    high: Location,
    half: Location,
    starts_up: bool,
    by_hand: bool,
    speed: Fx,
    gain: Fx,
    loudness: Fx,
    start_sound: String,
    stop_sound: String,
    moving_sound: String,
    pub driven_by: Option<String>,
}

impl Component for LiftState {
    const NAME: &'static str = "lift_ride";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.moves);
        hasher.write_bool(self.is_blocked);
        hasher.write_bool(self.told_of_it);
        hasher.write_u32(self.ticks_free);
        hasher.write_u32(self.ticks);
        hash_thing(hasher, self.by.as_ref());
    }

    fn fields(&self) -> Fields {
        vec![
            ("moves", FieldValue::Bool(self.moves)),
            ("is_blocked", FieldValue::Bool(self.is_blocked)),
            (
                "by",
                FieldValue::Text(self.by.as_ref().map(name_of).unwrap_or_default()),
            ),
        ]
    }
}

impl LiftPlan {
    pub fn new(row: &Row) -> LiftPlan {
        let [x, y, z] = row.size().map(|side| side.to_fx() / Fx::from_int(2));
        let half = Location::new(x, y, z);
        let shape = Placed {
            shape: Shape::Box { half },
            place: Placement::at(Location::new(Fx::ZERO, Fx::ZERO, z)),
        };
        let [pitch, yaw, roll] = row.turn;
        let turn = Rotation::from_degrees(pitch, yaw, roll);
        let [ahead, aside, up] = row.vector("moves").map(|part| part.to_fx());
        let away = turn.axes().turn(Location::new(ahead, aside, up));
        LiftPlan {
            setup: BodySetup {
                mobility: Mobility::Kinematic,
                material: PhysicalMaterial::known("metal").unwrap_or_default(),
                ..BodySetup::fixed(vec![shape])
            },
            low: Placement { at: row.at, turn },
            high: Location::new(row.at.x + away.x, row.at.y + away.y, row.at.z + away.z),
            half,
            starts_up: row.flag("starts_up"),
            by_hand: row.text("called_by") == "hand",
            speed: row.number("speed").to_fx(),
            gain: row.number("gain").to_fx(),
            loudness: row.share("loudness"),
            start_sound: row.text("start_sound"),
            stop_sound: row.text("stop_sound"),
            moving_sound: row.text("moving_sound"),
            driven_by: None,
        }
    }

    pub fn at_start(&self) -> Lift {
        let mut lift = Lift::between(self.low.at, self.high);
        lift.goes_up = self.starts_up;
        (lift.speed, lift.gain) = (self.speed, self.gain);
        lift
    }

    pub fn pose_at_start(&self) -> Pose {
        Pose {
            place: Placement {
                at: if self.starts_up {
                    self.high
                } else {
                    self.low.at
                },
                ..self.low
            },
            velocity: Location::default(),
            spin: Location::default(),
            asleep: false,
        }
    }

    pub fn stand(&self, row: &Row, physics: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        match row.entity.filter(|it| physics.setup(*it).is_none()) {
            Some(entity) => {
                physics.spawn_body(entity, self.setup.clone(), self.pose_at_start().place)
            }
            None => Ok(()),
        }
    }

    fn volume(&self, pose: &Pose) -> Volume {
        let axes = pose.place.turn.axes();
        let up = axes.turn(Location::new(Fx::ZERO, Fx::ZERO, self.half.z));
        let at = pose.place.at;
        let middle = Location::new(at.x + up.x, at.y + up.y, at.z + up.z);
        Volume::around(middle, axes, self.half)
    }
}

pub(crate) fn offer(world: &World, row: &Row, plan: &LiftPlan) -> Option<Offer> {
    if !plan.by_hand || plan.driven_by.is_some() {
        return None;
    }
    let pose = world.get::<Pose>(row.entity?)?;
    Some(Offer {
        prompt: Prompt::offer("start the lift"),
        volumes: vec![plan.volume(pose)],
    })
}

pub(crate) fn act_used(objects: &mut Objects, world: &mut World, row: &Row, plan: &LiftPlan) {
    if !plan.by_hand {
        objects.note(row, None, "cannot be used: only events move it");
        return;
    }
    if let Err(why) = act(world, row, plan, "toggle", Some(Thing::Player)) {
        objects.note(row, None, &format!("cannot be used: {why}"));
    }
}

pub(crate) fn act(
    world: &mut World,
    row: &Row,
    plan: &LiftPlan,
    action: &str,
    who: Option<Thing>,
) -> Result<bool, &'static str> {
    if plan.driven_by.is_some() {
        return Err("a wheel moves it");
    }
    let Some(lift) = row.entity.and_then(|it| world.get_mut::<Lift>(it)) else {
        return Ok(false);
    };
    let goes_up = match action {
        "go_up" => true,
        "go_down" => false,
        _ => !lift.goes_up,
    };
    if std::mem::replace(&mut lift.goes_up, goes_up) == goes_up {
        return Ok(false);
    }
    if let Some(state) = row.entity.and_then(|it| world.get_mut::<LiftState>(it)) {
        state.by = who;
    }
    Ok(true)
}

pub(crate) fn answer(world: &World, row: &Row, reading: &str) -> Option<bool> {
    let state = world.get::<LiftState>(row.entity?)?;
    let lift = world.get::<Lift>(row.entity?)?;
    let is_far = lift.share.map_or(lift.goes_up, |share| share == Fx::ONE);
    Some(match reading {
        "is_moving" => state.moves && !state.is_blocked,
        "is_blocked" => state.is_blocked,
        _ => is_far && !state.moves,
    })
}

pub(crate) fn playing<'a>(world: &World, row: &'a Row, plan: &'a LiftPlan) -> Option<Playing<'a>> {
    let state = world.get::<LiftState>(row.entity?)?;
    let pose = world.get::<Pose>(row.entity?)?;
    let is_heard = state.moves && !state.is_blocked && !plan.moving_sound.is_empty();
    is_heard.then_some(Playing {
        id: &row.id,
        file: &plan.moving_sound,
        at: pose.place.at,
        volume: Fx::ONE,
        subtitle: "",
        is_speech: false,
        reach: HEARD_TO,
        is_loop: true,
        ticks_played: state.ticks,
    })
}

fn drive(
    objects: &mut Objects,
    (world, physics): (&mut World, &mut PhysicsWorld),
    plan: &Plan,
    row: &Row,
    lift_plan: &LiftPlan,
    passenger: Option<Passenger>,
) -> Result<(), PhysicsError> {
    let Some(entity) = row.entity else {
        return Ok(());
    };
    let Some(mut lift) = world.get::<Lift>(entity).copied() else {
        return Ok(());
    };
    (lift.speed, lift.gain) = (lift_plan.speed, lift_plan.gain);
    let wheel = lift_plan.driven_by.as_deref();
    lift.share = wheel.and_then(|wheel| crank::share_of(world, plan, wheel));
    if row.is_on(world) {
        lift.drive(physics, entity, passenger)?;
    } else {
        lift.stand_still(physics, entity)?;
    }
    if let Some(kept) = world.get_mut::<Lift>(entity) {
        *kept = lift;
    }
    let is_blocked = lift.is_blocked();
    let velocity = physics.body(entity).map(|it| it.velocity);
    let moves = is_blocked || velocity.is_some_and(|it| it != Location::default());
    let at = physics.body(entity).map_or(row.at, |it| it.place.at);
    let Some(state) = world.get_mut::<LiftState>(entity) else {
        return Ok(());
    };
    let before = state.clone();
    state.ticks = if moves {
        before.ticks.saturating_add(1)
    } else {
        0
    };
    (state.moves, state.is_blocked) = (moves, is_blocked);
    state.ticks_free = if is_blocked {
        0
    } else {
        before.ticks_free.saturating_add(1)
    };
    state.told_of_it = is_blocked || before.told_of_it && state.ticks_free < FREE_AGAIN_AFTER;
    if !row.is_on(world) {
        return Ok(());
    }
    let by = if wheel.is_some() {
        Some(Thing::Player)
    } else {
        before.by
    };
    if moves && !before.moves {
        objects.raise(row, "sent", by.clone());
        objects.noise_by(by.as_ref(), at, lift_plan.loudness);
        objects.sound(&lift_plan.start_sound, at);
    }
    if is_blocked && !before.told_of_it {
        objects.raise(row, "blocked", by.clone());
    }
    if before.moves && !moves {
        objects.raise(row, "arrived", by.clone());
        objects.noise_by(by.as_ref(), at, lift_plan.loudness);
        objects.sound(&lift_plan.stop_sound, at);
    }
    Ok(())
}

impl Objects {
    pub fn has_lifts(&self) -> bool {
        let plan = self.plan();
        plan.rows
            .iter()
            .any(|row| matches!(row.body, Body::Lift(_)))
    }

    pub fn drive_lifts(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        passenger: Option<Passenger>,
    ) -> Result<(), PhysicsError> {
        let plan = self.plan();
        for row in &plan.rows {
            if let Body::Lift(lift) = &row.body {
                let open = (&mut *world, &mut *physics);
                drive(self, open, &plan, row, lift, passenger)?;
            }
        }
        for row in &plan.rows {
            if let (Body::Loose(loose), Some(entity)) = (&row.body, row.entity)
                && let Some(wheels) = &loose.wheels
            {
                physics.roll(entity, wheels);
            }
        }
        self.rides = passenger.and_then(|him| match him.movement.floor?.struck {
            Struck::Body(entity) => Some(entity),
            Struck::Level => None,
        });
        self.drive_carts(world, physics, passenger)?;
        Ok(())
    }

    pub(crate) fn follow_the_lifts(&self, world: &mut World, physics: &PhysicsWorld) {
        for row in &self.plan().rows {
            if let (Body::Lift(_) | Body::Cart(_), Some(entity)) = (&row.body, row.entity)
                && let Some(pose) = physics.body(entity)
                && let Some(kept) = world.get_mut::<Pose>(entity)
            {
                *kept = pose;
            }
        }
    }
}

impl LiftPlan {
    fn point_at(&self, share: Fx) -> Location {
        let low = self.low.at;
        let between = |low: Fx, high: Fx| low + (high - low) * share;
        Location::new(
            between(low.x, self.high.x),
            between(low.y, self.high.y),
            between(low.z, self.high.z),
        )
    }

    fn share_at(&self, at: Location) -> Fx {
        let low = self.low.at;
        let far = |to: Location| {
            let up = (to.z - low.z).abs();
            distance(low, to) + up
        };
        share_of(far(at), far(self.high))
    }
}

pub(crate) fn share_now(world: &World, row: &Row, plan: &LiftPlan) -> Option<Fx> {
    let pose = world.get::<Pose>(row.entity?)?;
    Some(plan.share_at(pose.place.at))
}

pub(crate) fn keep(world: &World, row: &Row, plan: &LiftPlan, done: &mut ObjectProgress) {
    let Some(entity) = row.entity else {
        return;
    };
    let (lift, pose) = (world.get::<Lift>(entity), world.get::<Pose>(entity));
    let (Some(lift), Some(pose)) = (lift, pose) else {
        return;
    };
    let start = if plan.starts_up { Fx::ONE } else { Fx::ZERO };
    let share = plan.share_at(pose.place.at);
    let is_elsewhere = (share - start).abs() > NOT_MOVED;
    if lift.goes_up != plan.starts_up || is_elsewhere {
        let state = world.get::<LiftState>(entity);
        done.open = Some(lift.goes_up);
        done.share = share;
        done.moves = state.is_some_and(|state| state.moves);
        done.by = state.and_then(|state| state.by.clone());
    }
}

pub(crate) fn lay(
    world: &mut World,
    physics: &mut PhysicsWorld,
    row: &Row,
    plan: &LiftPlan,
    done: &ObjectProgress,
) {
    let (Some(entity), Some(goes_up)) = (row.entity, done.open) else {
        return;
    };
    if let Some(lift) = world.get_mut::<Lift>(entity) {
        lift.goes_up = goes_up;
    }
    if let Some(state) = world.get_mut::<LiftState>(entity) {
        state.moves = done.moves;
        state.by.clone_from(&done.by);
    }
    stand_at(world, physics, row, plan, done.share);
}

fn stand_at(world: &mut World, physics: &mut PhysicsWorld, row: &Row, plan: &LiftPlan, share: Fx) {
    let Some(entity) = row.entity else {
        return;
    };
    let place = Placement {
        at: plan.point_at(share),
        ..plan.low
    };
    if let Some(pose) = world.get_mut::<Pose>(entity) {
        pose.place = place;
    }
    physics.remove_body(entity);
    physics
        .spawn_body(entity, plan.setup.clone(), place)
        .expect("it stood there when the level was opened");
}

pub(crate) fn follow_the_wheel(
    world: &mut World,
    physics: &mut PhysicsWorld,
    plan: &Plan,
    row: &Row,
    lift: &LiftPlan,
    laid: &BTreeSet<&str>,
) {
    let wheel = lift.driven_by.as_deref();
    let wheel = wheel.filter(|wheel| laid.contains(wheel));
    let share = wheel.and_then(|wheel| crank::share_of(world, plan, wheel));
    if let Some(share) = share {
        stand_at(world, physics, row, lift, share);
    }
}
