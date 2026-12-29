use serde::{Deserialize, Serialize};
use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_solver::body::{
    body_apply_force, body_get_world_center, body_get_world_point_velocity, body_set_awake,
    body_set_bullet, body_set_gravity_scale,
};
use tickora_solver::real::Real;

use crate::hung::{along, cross, minus, plus, times};
use crate::turn::{Axes, Rotation};
use crate::units::{centimetres, metres};
use crate::world::PhysicsWorld;

const TICKS_PER_SECOND: Fx = Fx::from_int(60);
const FORCE_BY_ERROR: Fx = Fx::from_int(400);
const FORCE_BY_CHANGE: Fx = Fx::from_int(40);
const TURN_BY_ERROR: Fx = Fx::from_int(40);
const TURN_BY_CHANGE: Fx = Fx::from_raw(Fx::ONE.raw() / 5 * 2);
const SPIN_BY_ANGLE: Fx = Fx::from_int(100);
const AN_ANGLE_BEYOND_A_QUARTER: Fx = Fx::from_int(2);
const IN_FRONT_OF_THE_POINT: Fx = Fx::from_int(8);
const FARTHER: Fx = Fx::from_raw(Fx::ONE.raw() / 10 * 11);
const AND_MORE: Fx = Fx::from_int(20);
const DRAG_FARTHER: Fx = Fx::from_raw(Fx::ONE.raw() / 5 * 6);
const DRAG_AND_MORE: Fx = Fx::from_int(30);
const DRAG_BY_ERROR: Fx = Fx::from_int(15);
const CENTIMETRES_IN_A_METRE: Fx = Fx::from_int(100);
const PUSHES_LESS_FROM: Fx = Fx::from_raw(Fx::ONE.raw() / 5);
const NO_NEARER_THAN: Fx = Fx::from_int(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrabTuning {
    pub lifts_up_to: Fx,
    pub nearest: Fx,
    pub farthest: Fx,
    pub a_notch: Fx,
    pub most_force: Fx,
    pub most_spin: Fx,
    pub most_spin_gain: Fx,
    pub leaves_at: Fx,
    pub leaves_spinning_at: Fx,
    pub throw_push: Fx,
    pub most_throw_speed: Fx,
    pub slows_from: Fx,
    pub slowest: Fx,
    pub drag_speed: Fx,
    pub drag_force: Fx,
}

impl Default for GrabTuning {
    fn default() -> GrabTuning {
        GrabTuning {
            lifts_up_to: Fx::from_int(35),
            nearest: Fx::from_int(100),
            farthest: Fx::from_int(220),
            a_notch: Fx::from_int(15),
            most_force: Fx::from_int(600),
            most_spin: Fx::from_int(6),
            most_spin_gain: Fx::from_int(400),
            leaves_at: Fx::from_int(300),
            leaves_spinning_at: Fx::from_int(3),
            throw_push: Fx::from_int(40),
            most_throw_speed: Fx::from_int(1_200),
            slows_from: Fx::from_int(10),
            slowest: Fx::from_ratio(1, 2),
            drag_speed: Fx::from_int(110),
            drag_force: Fx::from_int(900),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Eye {
    pub at: Location,
    pub pitch: Fx,
    pub yaw: Fx,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Steps {
    pub feet: Location,
    pub wanted: Location,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Way {
    Lift,
    Drag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hold {
    pub entity: Entity,
    pub way: Way,
    turn: Rotation,
    offset: Location,
    depth: Fx,
    farthest: Fx,
    error: Option<Location>,
    turn_error: Option<Location>,
}

fn length(a: Location) -> Fx {
    along(a, a).sqrt()
}

fn at_most(a: Location, most: Fx) -> Location {
    let long = length(a);
    if long > most {
        times(a, most / long)
    } else {
        a
    }
}

fn change(now: Location, before: Option<Location>) -> Location {
    times(minus(now, before.unwrap_or(now)), TICKS_PER_SECOND)
}

fn level(a: Location) -> Location {
    Location::new(a.x, a.y, Fx::ZERO)
}

impl Eye {
    fn axes(&self) -> Axes {
        Axes::from_degrees(self.pitch, self.yaw, Fx::ZERO)
    }

    fn turn(&self) -> Rotation {
        Rotation::from_axes(&self.axes())
    }
}

impl GrabTuning {
    pub fn way_to_move(&self, mass: Fx) -> Way {
        if mass <= self.lifts_up_to {
            Way::Lift
        } else {
            Way::Drag
        }
    }

    pub fn walks_at(&self, mass: Fx) -> Fx {
        let share = (mass - self.slows_from) / (self.lifts_up_to - self.slows_from);
        Fx::ONE - share.clamp(Fx::ZERO, Fx::ONE) * (Fx::ONE - self.slowest)
    }
}

impl Hold {
    pub fn scroll(&mut self, notches: i32, tuning: &GrabTuning) {
        let depth = self.depth + tuning.a_notch * Fx::from_int(notches);
        self.depth = depth.clamp(tuning.nearest, tuning.farthest);
    }

    pub fn turn_by(&mut self, yaw: Fx, pitch: Fx) {
        let turn = Rotation::from_degrees(pitch, yaw, Fx::ZERO);
        self.turn = turn.after(self.turn);
        self.turn_error = None;
    }

    pub fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.entity.index());
        hasher.write_u32(self.entity.generation());
        hasher.write_u8(self.way as u8);
        let turn = self.turn;
        for value in [turn.x, turn.y, turn.z, turn.w, self.depth, self.farthest] {
            value.hash_into(hasher);
        }
        for place in [Some(self.offset), self.error, self.turn_error] {
            hasher.write_bool(place.is_some());
            let place = place.unwrap_or_default();
            for value in [place.x, place.y, place.z] {
                value.hash_into(hasher);
            }
        }
    }
}

impl PhysicsWorld {
    pub(crate) fn middle(&self, entity: Entity) -> Option<Location> {
        let id = self.bodies.get(&entity)?.id;
        Some(centimetres(body_get_world_center(&self.solver, id)))
    }

    fn weighs_nothing(&mut self, entity: Entity, is_so: bool) {
        if let Some(entry) = self.bodies.get(&entity) {
            let scale = if is_so { Real::ZERO } else { Real::ONE };
            body_set_gravity_scale(&mut self.solver, entry.id, scale);
            body_set_awake(&mut self.solver, entry.id, true);
            let index = entry.id.index1 - 1;
            self.solver.bodies[index as usize].sleep_time = Real::ZERO;
        }
    }

    pub fn take_hold(
        &mut self,
        entity: Entity,
        focus: Location,
        eye: &Eye,
        feet: Location,
        tuning: &GrabTuning,
    ) -> Option<Hold> {
        let body = self.body(entity)?;
        let middle = self.middle(entity)?;
        let way = tuning.way_to_move(self.setup(entity)?.mass);
        let back = eye.turn().back();
        let hold = match way {
            Way::Lift => {
                self.set_speeds(entity, Location::default(), Location::default())
                    .ok()?;
                self.weighs_nothing(entity, true);
                let reach = length(minus(middle, eye.at)).max(tuning.farthest);
                Hold {
                    entity,
                    way,
                    turn: back.after(body.place.turn),
                    offset: back.axes().turn(minus(middle, focus)),
                    depth: length(minus(focus, eye.at)) - IN_FRONT_OF_THE_POINT,
                    farthest: reach * FARTHER + AND_MORE,
                    error: None,
                    turn_error: None,
                }
            }
            Way::Drag => Hold {
                entity,
                way,
                turn: Rotation::NONE,
                offset: body
                    .place
                    .turn
                    .back()
                    .axes()
                    .turn(minus(focus, body.place.at)),
                depth: length(level(minus(middle, feet))),
                farthest: length(minus(focus, feet)) * DRAG_FARTHER + DRAG_AND_MORE,
                error: None,
                turn_error: None,
            },
        };
        Some(hold)
    }

    pub fn carry(&mut self, hold: &mut Hold, eye: &Eye, tuning: &GrabTuning) -> bool {
        let (Some(body), Some(middle)) = (self.body(hold.entity), self.middle(hold.entity)) else {
            return false;
        };
        if length(minus(middle, eye.at)) > hold.farthest {
            return false;
        }
        let mass = self.setup(hold.entity).map_or(Fx::ONE, |it| it.mass);
        let ahead = Location::new(hold.depth, Fx::ZERO, Fx::ZERO);
        let goal = plus(eye.at, eye.axes().turn(plus(ahead, hold.offset)));
        let error = minus(goal, middle);
        let gain = plus(
            times(error, FORCE_BY_ERROR),
            times(change(error, hold.error), FORCE_BY_CHANGE),
        );
        hold.error = Some(error);
        let gain = at_most(gain, tuning.most_force * CENTIMETRES_IN_A_METRE / mass);
        let velocity = plus(body.velocity, times(gain, Fx::ONE / TICKS_PER_SECOND));
        let spin = PhysicsWorld::turned_towards(hold, eye, &body.place.turn, body.spin, tuning);
        self.set_speeds(hold.entity, velocity, spin).is_ok()
    }

    fn turned_towards(
        hold: &mut Hold,
        eye: &Eye,
        now: &Rotation,
        spin: Location,
        tuning: &GrabTuning,
    ) -> Location {
        let (now, goal) = (now.axes(), eye.turn().after(hold.turn).axes());
        let wanted = [(now.up, goal.up), (now.right, goal.right)]
            .into_iter()
            .fold(Location::default(), |sum, (is, should)| {
                let about = cross(is, should);
                let angle = if along(is, should) > Fx::ZERO {
                    length(about)
                } else {
                    AN_ANGLE_BEYOND_A_QUARTER
                };
                plus(sum, times(about, angle * SPIN_BY_ANGLE))
            });
        let error = minus(at_most(wanted, tuning.most_spin), spin);
        let gain = plus(
            times(error, TURN_BY_ERROR),
            times(change(error, hold.turn_error), TURN_BY_CHANGE),
        );
        hold.turn_error = Some(error);
        let gain = at_most(gain, tuning.most_spin_gain);
        plus(spin, times(gain, Fx::ONE / TICKS_PER_SECOND))
    }

    pub fn drag(&mut self, hold: &Hold, steps: &Steps, tuning: &GrabTuning) -> bool {
        let Some((point, middle)) = self.held_point(hold).zip(self.middle(hold.entity)) else {
            return false;
        };
        if length(minus(point, steps.feet)) > hold.farthest {
            return false;
        }
        let away = level(minus(middle, steps.feet));
        let is_too_near = length(away) < hold.depth - NO_NEARER_THAN;
        let mut wanted = at_most(level(steps.wanted), tuning.drag_speed);
        if is_too_near && along(wanted, away) < Fx::ZERO {
            wanted = Location::default();
        }
        let mass = self.setup(hold.entity).map_or(Fx::ONE, |it| it.mass);
        let speed = self.speed_there(hold.entity, point).unwrap_or_default();
        let error = level(minus(wanted, speed));
        if wanted == Location::default() && length(error) < Fx::ONE {
            return true;
        }
        let most = tuning.drag_force * CENTIMETRES_IN_A_METRE;
        let fast = length(wanted).max(Fx::ONE);
        let short_of_it = Fx::ONE - along(speed, wanted) / (fast * fast);
        let share = (short_of_it / PUSHES_LESS_FROM).clamp(Fx::ZERO, Fx::ONE);
        let push = plus(
            times(error, DRAG_BY_ERROR * mass),
            times(wanted, most / fast * share),
        );
        let push = at_most(push, most);
        let id = self.bodies[&hold.entity].id;
        let low = Location::new(point.x, point.y, middle.z.min(point.z));
        body_apply_force(&mut self.solver, id, metres(push), metres(low), true);
        true
    }

    pub fn held_point(&self, hold: &Hold) -> Option<Location> {
        let place = self.body(hold.entity)?.place;
        Some(plus(place.at, place.turn.axes().turn(hold.offset)))
    }

    pub(crate) fn speed_there(&self, entity: Entity, point: Location) -> Option<Location> {
        let id = self.bodies.get(&entity)?.id;
        Some(centimetres(body_get_world_point_velocity(
            &self.solver,
            id,
            metres(point),
        )))
    }

    pub fn dragged_at(&self, hold: &Hold, way: Location) -> Fx {
        let long = length(level(way));
        let Some(point) = self.held_point(hold).filter(|_| long > Fx::ZERO) else {
            return Fx::ZERO;
        };
        let speed = self.speed_there(hold.entity, point).unwrap_or_default();
        (along(speed, level(way)) / long).max(Fx::ZERO)
    }

    pub fn let_go(&mut self, hold: &Hold, tuning: &GrabTuning) {
        if hold.way == Way::Drag {
            return;
        }
        self.weighs_nothing(hold.entity, false);
        if let Some(body) = self.body(hold.entity) {
            let velocity = at_most(body.velocity, tuning.leaves_at);
            let spin = at_most(body.spin, tuning.leaves_spinning_at);
            let _ = self.set_speeds(hold.entity, velocity, spin);
        }
    }

    pub fn throw(&mut self, hold: &Hold, gaze: Location, tuning: &GrabTuning) {
        if hold.way == Way::Drag {
            return;
        }
        self.weighs_nothing(hold.entity, false);
        let mass = self.setup(hold.entity).map_or(Fx::ONE, |it| it.mass);
        let speed = tuning.throw_push * CENTIMETRES_IN_A_METRE / mass;
        let velocity = times(gaze, speed.min(tuning.most_throw_speed));
        let _ = self.set_speeds(hold.entity, velocity, Location::default());
        self.is_fast(hold.entity, true);
    }

    pub fn is_fast(&mut self, entity: Entity, is_so: bool) {
        if let Some(entry) = self.bodies.get(&entity) {
            body_set_bullet(&mut self.solver, entry.id, is_so);
        }
    }
}
