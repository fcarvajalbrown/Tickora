use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{
    Axes, Body as Pose, CharacterInput, CharacterMovement, CharacterStep, CharacterTuning, Climb,
    ClimbTuning, PhysicsError, PhysicsWorld, QueryParams, Surroundings, SwimTuning,
};
use tickora_script::{Kept, Thing};

use crate::climb::Climbed;
use crate::crank;
use crate::events::{hash_thing, name_of};
use crate::lamp::{self, LampPlan};
use crate::lift;
use crate::no_go::NoGoPlan;
use crate::plan::{Body, Plan, Row};
use crate::progress::ObjectProgress;
use crate::stages::{Objects, Seen};
use crate::volume::Volume;
use crate::way::Person;

const TICKS_PER_SECOND: i32 = 60;
const PUTS_OUT_LAMP: &str = "water_puts_out_lamp";
const FAR_ABOVE: Fx = Fx::from_int(100_000);
const UNDER_ITS_BED: Fx = Fx::from_int(50);
const SHALLOWEST: Fx = Fx::from_int(3);
const LEAST_SPLASH: Fx = Fx::from_int(150);
const LOUDEST_SPLASH: Fx = Fx::from_int(700);
const HEAVIEST_SPLASH: Fx = Fx::from_int(20);
const LEAST_HEARD_SPLASH: Fx = Fx::from_raw(Fx::ONE.raw() / 5);
const QUIET_UNDER_WATER: Fx = Fx::from_raw(Fx::ONE.raw() / 4);
const NEAR_ENOUGH_TO_CLIMB_OUT: Fx = Fx::from_int(40);
const HEIGHTS_TRIED: i64 = 8;

pub(crate) enum InWater {
    Swam(CharacterStep),
    Walks(CharacterTuning),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaterState {
    pub share: Fx,
    pub goal: Fx,
    pub holds_him: bool,
    pub covers_his_eyes: bool,
    pub by: Option<Thing>,
}

#[derive(Clone, Debug)]
pub(crate) struct TooDeep {
    at_height: i64,
    pub area: NoGoPlan,
}

#[derive(Clone, Debug)]
pub(crate) struct WaterPlan {
    volume: Volume,
    bed: Fx,
    height: Fx,
    starts_at: Fx,
    low: Fx,
    a_tick: Fx,
    follows: String,
    slows: Fx,
    louder: Fx,
    step_sound: String,
    splash_sound: String,
    pub too_deep: Vec<TooDeep>,
    pub driven_by: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WetStep {
    pub loudness: Fx,
    pub was_heard: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filled {
    pub id: String,
    pub share: Fx,
}

pub(crate) struct Wet<'a> {
    row: &'a Row,
    plan: &'a WaterPlan,
    pub surface: Fx,
}

impl Component for WaterState {
    const NAME: &'static str = "water";

    fn hash_into(&self, hasher: &mut StateHasher) {
        self.share.hash_into(hasher);
        self.goal.hash_into(hasher);
        hasher.write_bool(self.holds_him);
        hasher.write_bool(self.covers_his_eyes);
        hash_thing(hasher, self.by.as_ref());
    }

    fn fields(&self) -> Fields {
        vec![
            ("share", FieldValue::Fx(self.share)),
            ("goal", FieldValue::Fx(self.goal)),
            ("holds_him", FieldValue::Bool(self.holds_him)),
            ("covers_his_eyes", FieldValue::Bool(self.covers_his_eyes)),
            (
                "by",
                FieldValue::Text(self.by.as_ref().map(name_of).unwrap_or_default()),
            ),
        ]
    }
}

impl WaterPlan {
    pub fn new(row: &Row) -> WaterPlan {
        let two = Fx::from_int(2);
        let [x, y, height] = row.size().map(|side| side.to_fx());
        let half = Location::new(x / two, y / two, height / two);
        let axes = Axes::from_degrees(Fx::ZERO, row.turn[1], Fx::ZERO);
        let bed = row.at.z - half.z;
        let wades_to = row.number("creatures_wade_to").to_fx();
        let too_deep = (1..=HEIGHTS_TRIED).filter_map(|at_height| {
            let surface = height * Fx::from_ratio(at_height, HEIGHTS_TRIED);
            let tall = surface - wades_to;
            (tall > Fx::ZERO).then(|| {
                let middle = Location::new(row.at.x, row.at.y, bed + tall / two);
                let half = Location::new(half.x, half.y, tall / two);
                TooDeep {
                    at_height,
                    area: NoGoPlan::around(Volume::around(middle, axes, half)),
                }
            })
        });
        let a_tick = row.number("moves_at").to_fx() / Fx::from_int(TICKS_PER_SECOND);
        WaterPlan {
            volume: Volume::around(row.at, axes, half),
            bed,
            height,
            starts_at: row.share("level"),
            low: row.share("low_level"),
            a_tick: a_tick / height,
            follows: row.text("follows"),
            slows: row.share("slows"),
            louder: row.share("louder"),
            step_sound: row.text("step_sound"),
            splash_sound: row.text("splash_sound"),
            too_deep: too_deep.collect(),
            driven_by: None,
        }
    }

    pub fn at_start(&self) -> WaterState {
        WaterState {
            share: self.starts_at,
            goal: self.starts_at,
            holds_him: false,
            covers_his_eyes: false,
            by: None,
        }
    }

    fn surface(&self, share: Fx) -> Option<Fx> {
        let deep = self.height * share;
        (deep > SHALLOWEST).then_some(self.bed + deep)
    }

    fn wanted(&self, world: &World, plan: &Plan) -> Option<Fx> {
        let moved_by = match &self.driven_by {
            Some(wheel) => crank::share_of(world, plan, wheel),
            None => plan.row(&self.follows).and_then(|row| match &row.body {
                Body::Lift(lift) => lift::share_now(world, row, lift),
                _ => None,
            }),
        }?;
        Some(self.low + (Fx::ONE - self.low) * moved_by)
    }

    fn is_driven(&self) -> bool {
        self.driven_by.is_some() || !self.follows.is_empty()
    }
}

impl TooDeep {
    pub fn is_shut(&self, world: &World, row: &Row) -> bool {
        let share = state(world, row).map_or(Fx::ZERO, |it| it.share);
        row.is_on(world) && height_of(share) == self.at_height
    }

    pub fn is_shut_at_the_start(&self, row: &Row) -> bool {
        row.flag("enabled") && height_of(row.share("level")) == self.at_height
    }
}

fn height_of(share: Fx) -> i64 {
    let parts = share * Fx::from_int(HEIGHTS_TRIED as i32);
    (parts + Fx::ONE - Fx::EPSILON).floor_to_int()
}

fn state<'a>(world: &'a World, row: &Row) -> Option<&'a WaterState> {
    world.get::<WaterState>(row.entity?)
}

pub(crate) fn is_moved_by(plan: &WaterPlan) -> Option<&'static str> {
    if plan.driven_by.is_some() {
        Some("a wheel moves it")
    } else if plan.is_driven() {
        Some("it follows a lift")
    } else {
        None
    }
}

pub(crate) fn act(
    world: &mut World,
    row: &Row,
    plan: &WaterPlan,
    action: &str,
    who: Option<Thing>,
) -> Result<bool, &'static str> {
    if let Some(why) = is_moved_by(plan) {
        return Err(why);
    }
    let Some(state) = row.entity.and_then(|it| world.get_mut::<WaterState>(it)) else {
        return Ok(false);
    };
    let goal = match action {
        "rise" => Fx::ONE,
        "sink" => plan.low,
        _ => state.share,
    };
    let changed = std::mem::replace(&mut state.goal, goal) != goal;
    if changed {
        state.by = who;
    }
    Ok(changed)
}

pub(crate) fn answer(world: &World, row: &Row, reading: &str) -> Option<Kept> {
    let state = state(world, row)?;
    Some(match reading {
        "percent_full" => {
            let hundredths = state.share * Fx::from_int(10_000) + Fx::from_ratio(1, 2);
            Kept::Hundredths(hundredths.floor_to_int())
        }
        "is_rising" => Kept::Flag(state.goal > state.share),
        "is_sinking" => Kept::Flag(state.goal < state.share),
        "is_occupied" => Kept::Flag(state.holds_him),
        "is_under" => Kept::Flag(state.covers_his_eyes),
        _ => return None,
    })
}

pub(crate) fn keep(world: &World, row: &Row, plan: &WaterPlan, done: &mut ObjectProgress) {
    let Some(state) = state(world, row) else {
        return;
    };
    let start = plan.at_start();
    if (state.share, state.goal) != (start.share, start.goal) {
        done.share = state.share;
        done.goal = Some(state.goal);
        done.by.clone_from(&state.by);
    }
    done.inside = state.holds_him;
}

pub(crate) fn lay(world: &mut World, row: &Row, plan: &WaterPlan, done: &ObjectProgress) {
    let Some(state) = row.entity.and_then(|it| world.get_mut::<WaterState>(it)) else {
        return;
    };
    state.holds_him = done.inside;
    if let Some(goal) = done.goal {
        let within = |share: Fx| share.clamp(Fx::ZERO, Fx::ONE);
        state.share = within(done.share);
        state.goal = within(goal);
        state.by.clone_from(&done.by);
    }
    if is_moved_by(plan).is_some() {
        state.goal = state.goal.max(plan.low.min(state.share));
    }
}

pub(crate) fn look(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    plan: &WaterPlan,
    seen: &Seen,
) {
    let Some(before) = state(world, row).cloned() else {
        return;
    };
    let surface = plan.surface(before.share);
    let holds = |at: Location| {
        plan.volume
            .is_near(at, Fx::ZERO, [UNDER_ITS_BED, FAR_ABOVE])
            && surface.is_some_and(|surface| at.z < surface)
    };
    let (holds_him, covers_his_eyes) = (holds(seen.feet), holds(seen.eye));
    for (was, is, comes, goes) in [
        (before.holds_him, holds_him, "entered", "left"),
        (
            before.covers_his_eyes,
            covers_his_eyes,
            "went_under",
            "came_up",
        ),
    ] {
        if was != is {
            objects.raise(row, if is { comes } else { goes }, Some(Thing::Player));
        }
    }
    if let Some(state) = row.entity.and_then(|it| world.get_mut::<WaterState>(it)) {
        state.holds_him = holds_him;
        state.covers_his_eyes = covers_his_eyes;
    }
}

fn waters(plan: &Plan) -> impl Iterator<Item = (&Row, &WaterPlan)> {
    plan.rows.iter().filter_map(|row| match &row.body {
        Body::Water(water) => Some((row, water.as_ref())),
        _ => None,
    })
}

pub(crate) fn water_at<'a>(plan: &'a Plan, world: &World, at: Location) -> Option<Wet<'a>> {
    let here = waters(plan).filter(|(row, water)| {
        row.is_on(world)
            && water
                .volume
                .is_near(at, Fx::ZERO, [UNDER_ITS_BED, FAR_ABOVE])
    });
    here.filter_map(|(row, plan)| {
        let surface = plan.surface(state(world, row)?.share)?;
        Some(Wet { row, plan, surface })
    })
    .max_by_key(|wet| wet.surface)
}

impl Wet<'_> {
    fn deepness(&self, feet: Location, deep: Fx) -> Fx {
        ((self.surface - feet.z) / deep).clamp(Fx::ZERO, Fx::ONE)
    }

    pub fn speed_left(&self, feet: Location, deep: Fx) -> Fx {
        Fx::ONE - self.plan.slows * self.deepness(feet, deep)
    }
}

fn slower(body: &CharacterTuning, share: Fx) -> CharacterTuning {
    CharacterTuning {
        walk_speed: body.walk_speed * share,
        run_speed: body.run_speed * share,
        crouched_speed: body.crouched_speed * share,
        jump_z_velocity: body.jump_z_velocity * share,
        ..*body
    }
}

impl Objects {
    fn has_water(&self) -> bool {
        waters(&self.plan()).next().is_some()
    }

    pub fn filled(&self, world: &World) -> Vec<Filled> {
        let plan = self.plan();
        let on = waters(&plan).filter(|(row, _)| row.is_on(world));
        let filled = on.filter_map(|(row, water)| {
            let share = state(world, row)?.share;
            water.surface(share)?;
            Some(Filled {
                id: row.id.clone(),
                share,
            })
        });
        filled.collect()
    }

    pub fn is_in_water(&self, world: &World, at: Location) -> bool {
        water_at(&self.plan(), world, at).is_some_and(|wet| at.z < wet.surface)
    }

    pub(crate) fn is_drowned(&self, world: &World, lamp: &LampPlan) -> bool {
        lamp.goes_out_in_water && self.is_in_water(world, lamp.place())
    }

    pub fn puts_out_his_lamp(&self, world: &World, eye: Location) -> bool {
        self.plan().setting(&Thing::Level, PUTS_OUT_LAMP) == Ok(Kept::Flag(true))
            && self.is_in_water(world, eye)
    }

    pub fn wet_step(
        &mut self,
        world: &World,
        body: &CharacterTuning,
        (feet, eye): (Location, Location),
        loudness: Fx,
    ) -> Option<WetStep> {
        let plan = self.plan();
        let wet = water_at(&plan, world, feet).filter(|wet| wet.surface - feet.z > SHALLOWEST)?;
        let louder = Fx::ONE + wet.plan.louder * wet.deepness(feet, body.swims_from());
        let hushed = if eye.z < wet.surface {
            QUIET_UNDER_WATER
        } else {
            Fx::ONE
        };
        let sound = &wet.plan.step_sound;
        let at = Location::new(feet.x, feet.y, wet.surface.min(eye.z));
        self.sound_of_strength(sound, at, hushed);
        Some(WetStep {
            loudness: loudness * louder * hushed,
            was_heard: !sound.is_empty(),
        })
    }

    pub(crate) fn wades(&self, plan: &Plan, world: &World, feet: Location, body: &Person) -> Fx {
        let wet = water_at(plan, world, feet);
        wet.map_or(Fx::ONE, |wet| wet.speed_left(feet, body.body.swims_from()))
    }

    pub(crate) fn step_sound_in_water(&self, world: &World, at: Location) -> Option<String> {
        let plan = self.plan();
        let wet = water_at(&plan, world, at)?;
        let is_heard = wet.surface - at.z > SHALLOWEST && !wet.plan.step_sound.is_empty();
        is_heard.then(|| wet.plan.step_sound.clone())
    }

    fn splash(&mut self, wet: &Wet, at: Location, speed: Fx, weight: Fx) {
        let hard = (speed / LOUDEST_SPLASH).min(Fx::ONE) * weight;
        let at = Location::new(at.x, at.y, wet.surface);
        self.sound_of_strength(
            &wet.plan.splash_sound,
            at,
            hard.clamp(LEAST_HEARD_SPLASH, Fx::ONE),
        );
        self.noise(at, hard);
    }

    pub(crate) fn splashes(
        &mut self,
        world: &World,
        (from, to): (Location, Location),
        speed: Fx,
        weight: Fx,
    ) {
        if speed < LEAST_SPLASH || to.z >= from.z {
            return;
        }
        let plan = self.plan();
        if let Some(wet) = water_at(&plan, world, to)
            && from.z >= wet.surface
            && to.z < wet.surface
        {
            self.splash(&wet, to, speed, (weight / HEAVIEST_SPLASH).min(Fx::ONE));
        }
    }

    pub(crate) fn wades_or_swims(
        &mut self,
        world: &World,
        physics: &PhysicsWorld,
        body: &CharacterTuning,
        (movement, feet): (&mut CharacterMovement, &mut Location),
        input: &CharacterInput,
        on: &QueryParams,
    ) -> InWater {
        let plan = self.plan();
        let Some(wet) = water_at(&plan, world, *feet) else {
            return InWater::Walks(*body);
        };
        if !body.swims(physics, *feet, wet.surface, on) {
            let share = wet.speed_left(*feet, body.swims_from());
            return InWater::Walks(slower(body, share));
        }
        if self.climbs_out(&wet, physics, body, (&mut *movement, *feet), input, on) {
            return InWater::Swam(CharacterStep::default());
        }
        let swimming = SwimTuning::default();
        let him = (feet, wet.surface);
        InWater::Swam(movement.swim(physics, body, &swimming, him, input, on))
    }

    fn climbs_out(
        &mut self,
        wet: &Wet,
        physics: &PhysicsWorld,
        body: &CharacterTuning,
        (movement, feet): (&mut CharacterMovement, Location),
        input: &CharacterInput,
        on: &QueryParams,
    ) -> bool {
        let below = wet.surface - body.floats_at() - feet.z;
        let goes_ahead = input.forward > 0 || input.lean.is_some_and(|[ahead, _]| ahead > Fx::ZERO);
        let wants_out = input.jumping || goes_ahead && movement.blocked_by.is_some();
        if below > NEAR_ENOUGH_TO_CLIMB_OUT || !wants_out || input.crouching {
            return false;
        }
        let Some(area) = body.edge_ahead(physics, feet, wet.surface, input.yaw, on) else {
            return false;
        };
        let around = Surroundings {
            world: physics,
            body,
            climbing: &ClimbTuning::default(),
            params: *on,
        };
        let Some(climb) = Climb::begin(&around, &area, movement, feet) else {
            return false;
        };
        *self.climbed_mut() = Some(Climbed::new(&wet.row.id, climb));
        let at = Location::new(feet.x, feet.y, wet.surface);
        self.sound(&wet.plan.step_sound, at);
        true
    }

    pub(crate) fn move_the_waters(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
    ) -> Result<(), PhysicsError> {
        if !self.has_water() {
            return Ok(());
        }
        let plan = self.plan();
        let mut moved = BTreeSet::new();
        for (row, water) in waters(&plan) {
            if !row.is_on(world) {
                continue;
            }
            let wanted = water.wanted(world, &plan);
            let Some(state) = row.entity.and_then(|it| world.get_mut::<WaterState>(it)) else {
                continue;
            };
            if let Some(wanted) = wanted {
                state.goal = wanted;
                state.by = Some(Thing::Player);
            }
            if state.share == state.goal {
                continue;
            }
            let gap = state.goal - state.share;
            state.share += gap.clamp(-water.a_tick, water.a_tick);
            moved.insert(row.id.as_str());
            if state.share != state.goal {
                continue;
            }
            let by = state.by.clone();
            if state.share == Fx::ONE {
                self.raise(row, "full", by);
            } else if state.share == water.low {
                self.raise(row, "low", by);
            }
        }
        for row in &plan.rows {
            match &row.body {
                Body::Lamp(lamp) if self.is_drowned(world, lamp) => {
                    lamp::act(self, world, row, lamp, "put_out", None);
                }
                Body::Loose(_) => {
                    let held = self.lifted();
                    let Some(entity) = row.entity.filter(|it| Some(*it) != held) else {
                        continue;
                    };
                    let Some(at) = world.get::<Pose>(entity).map(|it| it.place.at) else {
                        continue;
                    };
                    if let Some(wet) = water_at(&plan, world, at) {
                        let has_moved = moved.contains(wet.row.id.as_str());
                        physics.float(entity, wet.surface, has_moved)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}
