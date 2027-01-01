use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_solver::body::body_apply_force_to_center;

use crate::body::Mobility;
use crate::error::PhysicsError;
use crate::hung::{plus, times};
use crate::shape::{Placed, Shape};
use crate::turn::Axes;
use crate::units::metres;
use crate::world::PhysicsWorld;

const TICKS_PER_SECOND: i32 = 60;
const GRAVITY: Fx = Fx::from_int(981);
const PI: Fx = Fx::from_raw(13_493_037_705);
const MOST_LIFT: Fx = Fx::from_int(3);
const WHOLLY_HELD_FROM: Fx = Fx::from_int(4);
const BARELY_TURNS: Fx = Fx::from_raw(Fx::ONE.raw() / 20);
const WATER_SLOWS: Fx = Fx::from_int(3);
const WATER_STOPS_SPIN: Fx = Fx::from_int(4);

fn litres(shape: &Shape) -> Fx {
    let tenths = |side: Fx| side / Fx::from_int(10);
    match shape {
        Shape::Sphere { radius } => {
            let radius = tenths(*radius);
            radius * radius * radius * PI * Fx::from_ratio(4, 3)
        }
        Shape::Capsule {
            radius,
            half_height,
        }
        | Shape::Cylinder {
            radius,
            half_height,
        } => {
            let radius = tenths(*radius);
            radius * radius * PI * tenths(*half_height) * Fx::from_int(2)
        }
        Shape::Box { half } => tenths(half.x) * tenths(half.y) * tenths(half.z) * Fx::from_int(8),
        Shape::Convex { .. } => Fx::ZERO,
    }
}

fn reach_up(shape: &Shape, axes: &Axes) -> Fx {
    let along_up = |x: Fx, y: Fx, z: Fx| {
        x * axes.forward.z.abs() + y * axes.right.z.abs() + z * axes.up.z.abs()
    };
    match shape {
        Shape::Sphere { radius } => *radius,
        Shape::Capsule {
            radius,
            half_height,
        }
        | Shape::Cylinder {
            radius,
            half_height,
        } => along_up(*radius, *radius, *half_height),
        Shape::Box { half } => along_up(half.x, half.y, half.z),
        Shape::Convex { .. } => Fx::ZERO,
    }
}

fn share_under(part: &Placed, axes: &Axes, at: Location, surface: Fx) -> Fx {
    let middle = plus(at, axes.turn(part.place.at));
    let reach = reach_up(&part.shape, axes);
    if reach == Fx::ZERO {
        return Fx::ZERO;
    }
    ((surface - middle.z + reach) / (reach * Fx::from_int(2))).clamp(Fx::ZERO, Fx::ONE)
}

impl PhysicsWorld {
    pub fn float(
        &mut self,
        entity: Entity,
        surface: Fx,
        has_moved: bool,
    ) -> Result<(), PhysicsError> {
        let (Some(body), Some(setup)) = (self.body(entity), self.setup(entity)) else {
            return Ok(());
        };
        if setup.mobility != Mobility::Dynamic || body.asleep && !has_moved {
            return Ok(());
        }
        let axes = body.place.turn.axes();
        let second = Fx::ONE / Fx::from_int(TICKS_PER_SECOND);
        let soon = plus(body.place.at, times(body.velocity, second));
        let (mut whole, mut wet) = (Fx::ZERO, Fx::ZERO);
        for part in &setup.shapes {
            let volume = litres(&part.shape);
            whole += volume;
            wet += volume * share_under(part, &axes, soon, surface);
        }
        if wet == Fx::ZERO || setup.mass <= Fx::ZERO {
            return Ok(());
        }
        let held = (wet / whole * WHOLLY_HELD_FROM).min(Fx::ONE);
        let lift = (wet / setup.mass).min(MOST_LIFT) * GRAVITY;
        let mut gain = times(body.velocity, -WATER_SLOWS * held);
        gain.z += lift;
        let force = metres(times(gain, setup.mass));
        let Some(id) = self.bodies.get(&entity).map(|it| it.id) else {
            return Ok(());
        };
        body_apply_force_to_center(&mut self.solver, id, force, has_moved);
        let turns = [body.spin.x, body.spin.y, body.spin.z]
            .iter()
            .any(|part| part.abs() > BARELY_TURNS);
        if !turns {
            return Ok(());
        }
        let kept = Fx::ONE - WATER_STOPS_SPIN * held * second;
        self.set_speeds(entity, body.velocity, times(body.spin, kept))
    }
}
