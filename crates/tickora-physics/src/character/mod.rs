pub mod climb;
mod fly;
mod ground;
mod motion;
mod pushing;
mod riding;
pub mod swim;
mod walkable;

use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_solver::geometry::Capsule;
use tickora_solver::math_functions::Vec3;
use tickora_solver::real::Real;

pub use ground::Floor;
pub use walkable::Walkable;

use crate::hung::{plus, times};
use crate::query::{QueryParams, Struck};
use crate::turn::sin_cos;
use crate::units::{metres, solver_plain, to_centimetres, to_metres};
use crate::world::PhysicsWorld;
use ground::Under;
use motion::{Footing, Motion, sideways};

const TICKS_PER_SECOND: i32 = 60;
const HALF_SQRT_2: Fx = Fx::from_raw(3_037_000_500);
const LEVELLING_SHARE: Fx = Fx::from_raw(Fx::ONE.raw() / 5 * 2);
const SETTLING_SHARE: Fx = Fx::from_raw(Fx::ONE.raw() / 8);
const NEARLY: Fx = Fx::from_raw(Fx::ONE.raw() / 100);
const LANDING_REACH: Fx = Fx::from_raw(Fx::ONE.raw() / 2);
const STILL: Fx = Fx::from_raw(Fx::ONE.raw() / 20);
const TOE: Fx = Fx::from_int(10);
const WEDGED_TICKS: u32 = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Size {
    #[default]
    Standing,
    Crouching,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterTuning {
    pub radius: Fx,
    pub standing_height: Fx,
    pub crouched_height: Fx,
    pub eye_below_top: Fx,
    pub eye_speed: Fx,
    pub max_step_height: Fx,
    pub walkable_floor_angle: Fx,
    pub walk_speed: Fx,
    pub run_speed: Fx,
    pub crouched_speed: Fx,
    pub acceleration: Fx,
    pub air_acceleration: Fx,
    pub jump_z_velocity: Fx,
    pub fastest_fall: Fx,
    pub rides: bool,
    pub mass: Fx,
    pub push_force: Fx,
    pub heaviest_push: Fx,
}

impl Default for CharacterTuning {
    fn default() -> CharacterTuning {
        CharacterTuning {
            radius: Fx::from_int(35),
            standing_height: Fx::from_int(190),
            crouched_height: Fx::from_int(120),
            eye_below_top: Fx::from_int(10),
            eye_speed: Fx::from_int(300),
            max_step_height: Fx::from_int(30),
            walkable_floor_angle: Fx::from_int(45),
            walk_speed: Fx::from_int(240),
            run_speed: Fx::from_int(480),
            crouched_speed: Fx::from_int(120),
            acceleration: Fx::from_int(2_400),
            air_acceleration: Fx::from_int(500),
            jump_z_velocity: Fx::from_int(300),
            fastest_fall: Fx::from_int(3_000),
            rides: false,
            mass: Fx::ZERO,
            push_force: Fx::ZERO,
            heaviest_push: Fx::ZERO,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CharacterInput {
    pub forward: i8,
    pub right: i8,
    pub lean: Option<[Fx; 2]>,
    pub yaw: Fx,
    pub pitch: Fx,
    pub running: bool,
    pub crouching: bool,
    pub jumping: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CharacterMovement {
    pub velocity: Location,
    pub size: Size,
    pub floor: Option<Floor>,
    pub floor_height: Fx,
    pub fall_speed: Fx,
    pub eye_height: Fx,
    pub eye_lag: Fx,
    pub still_ticks: u32,
    pub blocked_by: Option<(Struck, Option<u32>)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CharacterStep {
    pub travelled: Fx,
    pub landed_at: Option<Fx>,
    pub jumped: bool,
    pub swam: bool,
}

fn per_tick(speed: Fx) -> Fx {
    speed / Fx::from_int(TICKS_PER_SECOND)
}

fn towards(from: Fx, to: Fx, most: Fx) -> Fx {
    from + (to - from).clamp(-most, most)
}

fn at_height(at: Location, z: Fx) -> Location {
    Location::new(at.x, at.y, z)
}

fn flat_length(x: Fx, y: Fx) -> Fx {
    (x * x + y * y).sqrt()
}

impl CharacterTuning {
    pub fn among_loose_things(self) -> CharacterTuning {
        CharacterTuning {
            rides: true,
            mass: Fx::from_int(80),
            push_force: Fx::from_int(100),
            heaviest_push: Fx::from_int(35),
            ..self
        }
    }

    pub fn height(&self, size: Size) -> Fx {
        match size {
            Size::Standing => self.standing_height,
            Size::Crouching => self.crouched_height,
        }
    }

    fn body(&self, size: Size) -> Capsule {
        let at = |z: Fx| Vec3 {
            x: Real::ZERO,
            y: Real::ZERO,
            z: to_metres(z),
        };
        Capsule {
            center1: at(self.max_step_height + self.radius),
            center2: at(self.height(size) - self.radius),
            radius: to_metres(self.radius),
        }
    }

    pub fn speed(&self, size: Size, running: bool) -> Fx {
        match (size, running) {
            (Size::Crouching, _) => self.crouched_speed,
            (Size::Standing, true) => self.run_speed,
            (Size::Standing, false) => self.walk_speed,
        }
    }
}

impl CharacterInput {
    fn is_moving(&self) -> bool {
        self.lean.is_some() || self.forward != 0 || self.right != 0
    }

    pub fn direction(&self) -> Location {
        let (sin, cos) = sin_cos(self.yaw);
        let share = if self.forward != 0 && self.right != 0 {
            HALF_SQRT_2
        } else {
            Fx::ONE
        };
        let steps = [self.forward, self.right].map(|way| Fx::from_int(way.signum().into()) * share);
        let [forward, right] = self.lean.unwrap_or(steps);
        Location::new(
            cos * forward - sin * right,
            sin * forward + cos * right,
            Fx::ZERO,
        )
    }
}

impl CharacterMovement {
    pub fn standing(tuning: &CharacterTuning, feet: Location) -> CharacterMovement {
        CharacterMovement {
            floor_height: feet.z,
            eye_height: tuning.standing_height - tuning.eye_below_top,
            ..CharacterMovement::default()
        }
    }

    pub fn on_ground(&self) -> bool {
        self.floor.is_some()
    }

    pub fn eye(&self, feet: Location) -> Location {
        Location::new(feet.x, feet.y, feet.z + self.eye_height - self.eye_lag)
    }

    fn change_size(
        &mut self,
        world: &PhysicsWorld,
        tuning: &CharacterTuning,
        feet: Location,
        crouching: bool,
        params: &QueryParams,
    ) -> Location {
        if crouching {
            self.size = Size::Crouching;
            return feet;
        }
        if self.size == Size::Standing {
            return feet;
        }
        match tuning.place_that_fits(world, feet, Size::Standing, params) {
            Some(place) => {
                self.size = Size::Standing;
                place
            }
            None => feet,
        }
    }

    fn find_floor(
        &mut self,
        world: &PhysicsWorld,
        tuning: &CharacterTuning,
        feet: Location,
        params: &QueryParams,
    ) -> Option<Fx> {
        let was_on_ground = self.on_ground();
        let lowest = if was_on_ground {
            self.floor_height - tuning.max_step_height - NEARLY
        } else {
            feet.z - LANDING_REACH
        };
        self.floor = (self.velocity.z <= Fx::ZERO)
            .then(|| tuning.floor_below(world, feet, lowest, params))
            .flatten();
        let floor = self.floor?;
        self.floor_height = floor.height;
        self.velocity.z = Fx::ZERO;
        let landed = (!was_on_ground && self.fall_speed > Fx::ZERO).then_some(self.fall_speed);
        self.fall_speed = Fx::ZERO;
        landed
    }

    fn speed_up(&mut self, tuning: &CharacterTuning, wanted: Location, steered: bool) {
        let gain = if self.on_ground() || self.still_ticks >= WEDGED_TICKS {
            tuning.acceleration
        } else if steered {
            tuning.air_acceleration
        } else {
            return;
        };
        let most = per_tick(gain);
        let (x, y) = (wanted.x - self.velocity.x, wanted.y - self.velocity.y);
        let length = flat_length(x, y);
        let share = if length <= most {
            Fx::ONE
        } else {
            most / length
        };
        self.velocity.x += x * share;
        self.velocity.y += y * share;
    }

    fn fence(
        &self,
        world: &PhysicsWorld,
        tuning: &CharacterTuning,
        feet: Location,
        params: &QueryParams,
    ) -> Option<Vec3> {
        let floor = self.floor?;
        let (x, y) = (per_tick(self.velocity.x), per_tick(self.velocity.y));
        if x == Fx::ZERO && y == Fx::ZERO {
            return None;
        }
        let back = || sideways(solver_plain(Location::new(-x, -y, Fx::ZERO)));
        let ahead = Location::new(feet.x + x, feet.y + y, feet.z);
        let lowest = floor.height - tuning.max_step_height;
        let next = match tuning.straight_below(world, ahead, lowest, params) {
            Under::Nothing => return None,
            Under::Steep(next) if next.height > floor.height => {
                return sideways(solver_plain(next.normal)).or_else(back);
            }
            Under::Walkable(next)
                if next.height > floor.height + tuning.max_step_height + NEARLY =>
            {
                return back();
            }
            Under::Steep(next) | Under::Walkable(next) => next,
        };
        let ceiling = tuning.low_ceiling(world, ahead, next.height, self.size, params)?;
        sideways(solver_plain(ceiling))
            .or_else(|| sideways(solver_plain(next.normal)))
            .or_else(back)
    }

    fn height_to_reach(
        &self,
        world: &PhysicsWorld,
        tuning: &CharacterTuning,
        feet: Location,
        floor: Floor,
        params: &QueryParams,
    ) -> Fx {
        let speed = flat_length(self.velocity.x, self.velocity.y);
        if speed <= Fx::ONE {
            return floor.height;
        }
        let share = TOE / speed;
        let toe = Location::new(
            feet.x + self.velocity.x * share,
            feet.y + self.velocity.y * share,
            feet.z,
        );
        match tuning.straight_below(world, toe, floor.height, params) {
            Under::Walkable(next)
                if next.height > floor.height + TOE + Fx::ONE
                    && next.height <= floor.height + tuning.max_step_height + NEARLY =>
            {
                next.height
            }
            _ => floor.height,
        }
    }

    fn settle_eye(&mut self, tuning: &CharacterTuning, risen: Fx, travelled: Fx) {
        let wanted = tuning.height(self.size) - tuning.eye_below_top;
        self.eye_height = towards(self.eye_height, wanted, per_tick(tuning.eye_speed));
        if self.on_ground() {
            self.eye_lag += risen - risen.clamp(-travelled, travelled);
        }
        self.eye_lag -= self.eye_lag * SETTLING_SHARE;
        let most = tuning.max_step_height;
        self.eye_lag = self.eye_lag.clamp(-most, most);
    }

    pub fn step(
        &mut self,
        world: &PhysicsWorld,
        tuning: &CharacterTuning,
        feet: &mut Location,
        input: &CharacterInput,
        params: &QueryParams,
    ) -> CharacterStep {
        let before = *feet;
        let carried = self.carried_at(world, tuning, *feet);
        let stood = self.on_ground();
        *feet = self.change_size(world, tuning, *feet, input.crouching, params);
        let landed_at = self.find_floor(world, tuning, *feet, params);
        if stood && !self.on_ground() {
            self.velocity = plus(self.velocity, carried);
        }
        let direction = input.direction();
        let speed = tuning.speed(self.size, input.running);
        let wanted = Location::new(direction.x * speed, direction.y * speed, Fx::ZERO);
        self.speed_up(tuning, wanted, input.is_moving());
        let held = self.on_ground() || self.still_ticks >= WEDGED_TICKS;
        let jumped = input.jumping
            && held
            && self.size == Size::Standing
            && tuning.jump_z_velocity > Fx::ZERO;
        if jumped {
            self.velocity.z = tuning.jump_z_velocity;
            if self.on_ground() {
                self.velocity = plus(self.velocity, carried);
            }
            self.floor = None;
        }
        let ride = if stood && self.on_ground() {
            times(carried, Fx::ONE / Fx::from_int(TICKS_PER_SECOND))
        } else {
            Location::default()
        };
        let fence = self.fence(world, tuning, *feet, params);
        let rise = match self.floor {
            Some(floor) => {
                let gap =
                    self.height_to_reach(world, tuning, *feet, floor, params) - feet.z - ride.z;
                if gap.abs() <= NEARLY {
                    ride.z
                } else {
                    ride.z + gap * LEVELLING_SHARE
                }
            }
            None => {
                let gravity = to_centimetres(world.solver.gravity.z);
                self.velocity.z = (self.velocity.z + per_tick(gravity)).max(-tuning.fastest_fall);
                self.fall_speed = (-self.velocity.z).max(Fx::ZERO);
                per_tick(self.velocity.z)
            }
        };
        let motion = Motion {
            body: tuning.body(self.size),
            feet: *feet,
            step: metres(Location::new(
                per_tick(self.velocity.x) + ride.x,
                per_tick(self.velocity.y) + ride.y,
                rise,
            )),
            velocity: self.velocity,
            footing: self.floor.map(|floor| Footing {
                floor: floor.height,
                tuning,
            }),
            fences: fence.as_slice(),
        };
        let moved = world.move_character(&motion, params);
        *feet = moved.feet;
        self.velocity = moved.velocity;
        self.blocked_by = moved.blocked_by;
        if self.on_ground() {
            self.velocity.z = Fx::ZERO;
        }
        let travelled = flat_length(feet.x - before.x - ride.x, feet.y - before.y - ride.y);
        let risen = feet.z - before.z - ride.z;
        self.still_ticks = if self.on_ground() || travelled > STILL || risen.abs() > STILL {
            0
        } else {
            self.still_ticks.saturating_add(1)
        };
        self.settle_eye(tuning, risen, travelled);
        CharacterStep {
            travelled,
            landed_at,
            jumped,
            swam: false,
        }
    }
}

fn name_of(blocker: Option<(Struck, Option<u32>)>) -> String {
    match blocker {
        None => String::new(),
        Some((Struck::Body(entity), _)) => format!("entity {}", entity.index()),
        Some((Struck::Level, Some(part))) => format!("level part {part}"),
        Some((Struck::Level, None)) => "level".to_string(),
    }
}

fn hash_place(place: Option<(Struck, Option<u32>)>, hasher: &mut StateHasher) {
    match place {
        None => hasher.write_u8(0),
        Some((Struck::Level, part)) => {
            hasher.write_u8(1);
            hasher.write_u64(part.map_or(0, |part| u64::from(part) + 1));
        }
        Some((Struck::Body(entity), _)) => {
            hasher.write_u8(2);
            hasher.write_u32(entity.index());
            hasher.write_u32(entity.generation());
        }
    }
}

fn hash_location(at: Location, hasher: &mut StateHasher) {
    for part in [at.x, at.y, at.z] {
        part.hash_into(hasher);
    }
}

impl Component for CharacterMovement {
    const NAME: &'static str = "character";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hash_location(self.velocity, hasher);
        hasher.write_u8(self.size as u8);
        hash_place(self.floor.map(|floor| (floor.struck, floor.part)), hasher);
        if let Some(floor) = self.floor {
            floor.height.hash_into(hasher);
            hash_location(floor.normal, hasher);
        }
        for part in [
            self.floor_height,
            self.fall_speed,
            self.eye_height,
            self.eye_lag,
        ] {
            part.hash_into(hasher);
        }
        hasher.write_u32(self.still_ticks);
        hash_place(self.blocked_by, hasher);
    }

    fn fields(&self) -> Fields {
        let up = self.floor.map_or(Fx::ZERO, |floor| floor.normal.z);
        let stands_on = self.floor.map(|floor| (floor.struck, floor.part));
        vec![
            ("crouching", FieldValue::Bool(self.size == Size::Crouching)),
            ("on_ground", FieldValue::Bool(self.on_ground())),
            ("floor_height", FieldValue::Fx(self.floor_height)),
            ("floor_normal_z", FieldValue::Fx(up)),
            ("stands_on", FieldValue::Text(name_of(stands_on))),
            ("blocked_by", FieldValue::Text(name_of(self.blocked_by))),
            ("velocity_x", FieldValue::Fx(self.velocity.x)),
            ("velocity_y", FieldValue::Fx(self.velocity.y)),
            ("velocity_z", FieldValue::Fx(self.velocity.z)),
            ("fall_speed", FieldValue::Fx(self.fall_speed)),
            ("eye_height", FieldValue::Fx(self.eye_height)),
            ("eye_lag", FieldValue::Fx(self.eye_lag)),
            ("still_ticks", FieldValue::Int(self.still_ticks.into())),
        ]
    }
}
