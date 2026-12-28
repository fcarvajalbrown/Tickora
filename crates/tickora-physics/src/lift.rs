use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, Entity, FieldValue, Fields};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_solver::body::body_set_awake;

use crate::body::Body;
use crate::character::{CharacterMovement, CharacterTuning};
use crate::error::PhysicsError;
use crate::hung::{along, minus, plus, times};
use crate::query::{Channel, QueryParams, Struck};
use crate::shape::Placement;
use crate::world::PhysicsWorld;

const TICKS_PER_SECOND: Fx = Fx::from_int(60);
const THERE: Fx = Fx::from_raw(Fx::ONE.raw() / 100);
const A_LITTLE_FARTHER: Fx = Fx::from_raw(Fx::ONE.raw() / 20 * 21);
const SLOWEST: Fx = Fx::from_int(5);
const LOOKS_AHEAD: Fx = Fx::from_int(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lift {
    pub low: Location,
    pub high: Location,
    pub speed: Fx,
    pub gain: Fx,
    pub slows_within: Fx,
    pub goes_up: bool,
    #[serde(default)]
    pub share: Option<Fx>,
    speed_now: Fx,
    is_blocked: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Passenger<'a> {
    pub tuning: &'a CharacterTuning,
    pub movement: &'a CharacterMovement,
    pub feet: Location,
}

impl Lift {
    pub fn between(low: Location, high: Location) -> Lift {
        Lift {
            low,
            high,
            speed: Fx::from_int(80),
            gain: Fx::from_int(100),
            slows_within: Fx::from_int(30),
            goes_up: false,
            share: None,
            speed_now: Fx::ZERO,
            is_blocked: false,
        }
    }

    pub fn is_blocked(&self) -> bool {
        self.is_blocked
    }

    pub fn goal(&self) -> Location {
        match self.share {
            Some(share) => plus(self.low, times(minus(self.high, self.low), share)),
            None if self.goes_up => self.high,
            None => self.low,
        }
    }

    pub fn stand_still(
        &mut self,
        world: &mut PhysicsWorld,
        entity: Entity,
    ) -> Result<(), PhysicsError> {
        self.speed_now = Fx::ZERO;
        self.is_blocked = false;
        world.set_speeds(entity, Location::default(), Location::default())
    }

    fn velocity_from(&mut self, at: Location) -> Location {
        let goal = self.goal();
        let way = minus(goal, at);
        let far = along(way, way).sqrt();
        if far <= THERE {
            self.speed_now = Fx::ZERO;
            return Location::default();
        }
        if far <= self.speed_now / TICKS_PER_SECOND * A_LITTLE_FARTHER {
            self.speed_now = Fx::ZERO;
            return times(way, TICKS_PER_SECOND);
        }
        let mut most = self.speed;
        if far < self.slows_within {
            most = (self.speed * (far / self.slows_within)).max(SLOWEST);
        }
        self.speed_now = (self.speed_now + self.gain / TICKS_PER_SECOND).min(most);
        times(way, self.speed_now / far)
    }

    pub fn drive(
        &mut self,
        world: &mut PhysicsWorld,
        entity: Entity,
        passenger: Option<Passenger>,
    ) -> Result<(), PhysicsError> {
        let body = world.body(entity).ok_or(PhysicsError::Unknown)?;
        let mut velocity = self.velocity_from(body.place.at);
        self.is_blocked = velocity != Location::default()
            && passenger.is_some_and(|it| it.would_be_squeezed(world, entity, velocity));
        if self.is_blocked {
            self.speed_now = Fx::ZERO;
            velocity = Location::default();
        }
        if velocity == body.velocity {
            return Ok(());
        }
        if body.velocity == Location::default() {
            world.wake_what_lies_on(entity, &body);
        }
        world.set_speeds(entity, velocity, Location::default())
    }
}

impl Passenger<'_> {
    fn would_be_squeezed(&self, world: &PhysicsWorld, lift: Entity, velocity: Location) -> bool {
        let speed = along(velocity, velocity).sqrt();
        let look = a_look_ahead(velocity, speed);
        let params = QueryParams::on(Channel::Characters);
        let size = self.movement.size;
        let touched = |feet: Location| {
            let touched = self.tuning.touches(world, feet, size, &params);
            touched.unwrap_or_default()
        };
        let it = Struck::Body(lift);
        let already = touched(self.feet);
        let rides = self.movement.floor.is_some_and(|floor| floor.struck == it);
        if rides {
            let next = touched(plus(self.feet, look));
            next.iter().any(|one| *one != it && !already.contains(one))
        } else {
            !already.contains(&it) && touched(minus(self.feet, look)).contains(&it)
        }
    }
}

fn a_look_ahead(velocity: Location, speed: Fx) -> Location {
    let ahead = speed / TICKS_PER_SECOND + LOOKS_AHEAD;
    times(velocity, ahead / speed.max(Fx::ONE))
}

impl PhysicsWorld {
    fn wake_what_lies_on(&mut self, entity: Entity, body: &Body) {
        let Some(entry) = self.bodies.get(&entity) else {
            return;
        };
        let ignore = [entity];
        let params = QueryParams {
            ignore: &ignore,
            ..QueryParams::on(Channel::Bodies)
        };
        let axes = body.place.turn.axes();
        let mut found: Vec<Struck> = Vec::new();
        for placed in &entry.setup.shapes {
            let mut at = plus(body.place.at, axes.turn(placed.place.at));
            at.z += LOOKS_AHEAD;
            let place = Placement {
                at,
                turn: body.place.turn.after(placed.place.turn),
            };
            found.extend(
                self.overlap(&placed.shape, place, &params)
                    .unwrap_or_default(),
            );
        }
        for one in found {
            if let Struck::Body(other) = one
                && let Some(entry) = self.bodies.get(&other)
            {
                body_set_awake(&mut self.solver, entry.id, true);
            }
        }
    }
}

impl Component for Lift {
    const NAME: &'static str = "lift";

    fn hash_into(&self, hasher: &mut StateHasher) {
        for place in [self.low, self.high] {
            for part in [place.x, place.y, place.z] {
                part.hash_into(hasher);
            }
        }
        for part in [self.speed, self.gain, self.slows_within, self.speed_now] {
            part.hash_into(hasher);
        }
        hasher.write_bool(self.goes_up);
        hasher.write_bool(self.is_blocked);
        if let Some(share) = self.share {
            share.hash_into(hasher);
        }
    }

    fn fields(&self) -> Fields {
        vec![
            ("goes_up", FieldValue::Bool(self.goes_up)),
            ("speed", FieldValue::Fx(self.speed_now)),
            ("is_blocked", FieldValue::Bool(self.is_blocked)),
        ]
    }
}
