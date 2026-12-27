use serde::{Deserialize, Serialize};
use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_solver::body::{
    body_get_angular_velocity, body_get_linear_velocity, body_set_angular_velocity,
    body_set_linear_velocity, create_body,
};
use tickora_solver::id::{BodyId, JointId};
use tickora_solver::joint::{
    create_prismatic_joint, create_revolute_joint, joint_wake_bodies,
    prismatic_joint_get_lower_limit, prismatic_joint_get_max_motor_force,
    prismatic_joint_get_motor_speed, prismatic_joint_get_translation,
    prismatic_joint_get_upper_limit, prismatic_joint_set_limits,
    prismatic_joint_set_max_motor_force, prismatic_joint_set_motor_speed, revolute_joint_get_angle,
    revolute_joint_get_lower_limit, revolute_joint_get_max_motor_torque,
    revolute_joint_get_motor_speed, revolute_joint_get_upper_limit, revolute_joint_set_limits,
    revolute_joint_set_max_motor_torque, revolute_joint_set_motor_speed,
};
use tickora_solver::math_functions::{Transform, Vec3, dot, mul_sv, rotate_vector};
use tickora_solver::real::Real;
use tickora_solver::types::{
    BodyDef, PrismaticJointDef, RevoluteJointDef, default_prismatic_joint_def,
    default_revolute_joint_def,
};

use crate::body::BodySetup;
use crate::error::PhysicsError;
use crate::shape::Placement;
use crate::turn::{DEGREES_IN_A_RADIAN, Rotation};
use crate::units::{metres, solver_plain, to_centimetres, to_fx, to_metres, to_real};
use crate::world::PhysicsWorld;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Joint {
    Hinge,
    Slide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hang {
    pub joint: Joint,
    pub at: Location,
    pub along: Location,
    pub opens_to: Fx,
    pub starts_at: Fx,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Hung {
    pub frame: BodyId,
    pub joint: JointId,
    kind: Joint,
    along: Location,
    weight: Fx,
}

fn turn_to(axis: Location, joint: Joint) -> Rotation {
    let (x, y) = (axis.x, axis.y);
    let flat = (x * x + y * y).sqrt();
    let up = if flat < Fx::from_ratio(1, 100) {
        Location::new(Fx::ONE, Fx::ZERO, Fx::ZERO)
    } else {
        Location::new(-y / flat, x / flat, Fx::ZERO)
    };
    let third = cross(axis, up);
    let axes = match joint {
        Joint::Slide => [axis, up, third],
        Joint::Hinge => [up, third, axis],
    };
    let [forward, right, up] = axes;
    Rotation::from_axes(&crate::turn::Axes { forward, right, up })
}

pub(crate) fn cross(a: Location, b: Location) -> Location {
    Location::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

pub(crate) fn minus(a: Location, b: Location) -> Location {
    Location::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

pub(crate) fn plus(a: Location, b: Location) -> Location {
    Location::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

pub(crate) fn times(a: Location, share: Fx) -> Location {
    Location::new(a.x * share, a.y * share, a.z * share)
}

pub(crate) fn along(a: Location, b: Location) -> Fx {
    a.x * b.x + a.y * b.y + a.z * b.z
}

impl Joint {
    fn into_solver(self, value: Fx) -> Real {
        match self {
            Joint::Hinge => to_real(value / DEGREES_IN_A_RADIAN),
            Joint::Slide => to_metres(value),
        }
    }

    fn out_of_solver(self, value: Real) -> Fx {
        match self {
            Joint::Hinge => to_fx(value) * DEGREES_IN_A_RADIAN,
            Joint::Slide => to_centimetres(value),
        }
    }
}

impl Hang {
    pub fn place_when_at(&self, shut: Placement, at: Fx) -> Placement {
        match self.joint {
            Joint::Slide => Placement {
                at: plus(shut.at, shut.turn.axes().turn(times(self.along, at))),
                ..shut
            },
            Joint::Hinge => {
                let to_the_joint = turn_to(self.along, Joint::Hinge);
                let about = Rotation::from_degrees(Fx::ZERO, at, Fx::ZERO);
                let turned = to_the_joint.after(about).after(to_the_joint.back());
                let hinge = plus(shut.at, shut.turn.axes().turn(self.at));
                let turn = shut.turn.after(turned);
                Placement {
                    at: minus(hinge, turn.axes().turn(self.at)),
                    turn,
                }
            }
        }
    }
}

impl PhysicsWorld {
    pub fn spawn_hung(
        &mut self,
        entity: Entity,
        setup: BodySetup,
        shut: Placement,
        hang: &Hang,
    ) -> Result<(), PhysicsError> {
        let mass = setup.mass;
        self.spawn_among_loose_things(entity, setup, hang.place_when_at(shut, hang.starts_at))?;
        let body = self.bodies[&entity].id;
        let place = shut.to_solver();
        let frame = create_body(
            &mut self.solver,
            &BodyDef {
                position: place.p,
                rotation: place.q,
                ..BodyDef::default()
            },
        );
        let on_both = Transform {
            p: metres(hang.at),
            q: turn_to(hang.along, hang.joint).to_solver(),
        };
        let limit = hang.joint.into_solver(hang.opens_to);
        let joint = match hang.joint {
            Joint::Hinge => {
                let mut def = RevoluteJointDef {
                    enable_limit: true,
                    upper_angle: limit,
                    enable_motor: true,
                    ..default_revolute_joint_def()
                };
                (def.base.body_id_a, def.base.body_id_b) = (frame, body);
                (def.base.local_frame_a, def.base.local_frame_b) = (on_both, on_both);
                create_revolute_joint(&mut self.solver, &def)
            }
            Joint::Slide => {
                let mut def = PrismaticJointDef {
                    enable_limit: true,
                    upper_translation: limit,
                    enable_motor: true,
                    ..default_prismatic_joint_def()
                };
                (def.base.body_id_a, def.base.body_id_b) = (frame, body);
                (def.base.local_frame_a, def.base.local_frame_b) = (on_both, on_both);
                create_prismatic_joint(&mut self.solver, &def)
            }
        };
        let weight = match hang.joint {
            Joint::Slide => mass,
            Joint::Hinge => self.weight_about(entity, hang, mass),
        };
        let hung = Hung {
            frame,
            joint,
            kind: hang.joint,
            along: hang.along,
            weight,
        };
        self.hung.insert(entity, hung);
        Ok(())
    }

    fn weight_about(&self, entity: Entity, hang: &Hang, mass: Fx) -> Fx {
        let inertia = self.turning_weight(entity).unwrap_or_default();
        let axis = hang.along;
        let own =
            inertia.x * axis.x * axis.x + inertia.y * axis.y * axis.y + inertia.z * axis.z * axis.z;
        let middle = self.middle_of_mass(entity).unwrap_or_default();
        let arm = times(minus(middle, hang.at), Fx::from_ratio(1, 100));
        let beside = cross(arm, axis);
        own + mass * along(beside, beside)
    }

    pub fn hung_at(&self, entity: Entity) -> Option<Fx> {
        let hung = self.hung.get(&entity)?;
        let value = match hung.kind {
            Joint::Hinge => revolute_joint_get_angle(&self.solver, hung.joint),
            Joint::Slide => prismatic_joint_get_translation(&self.solver, hung.joint),
        };
        Some(hung.kind.out_of_solver(value))
    }

    fn axis_in_the_world(&self, entity: Entity) -> Option<Vec3> {
        let hung = self.hung.get(&entity)?;
        let turn = self.body(entity)?.place.turn;
        Some(rotate_vector(turn.to_solver(), solver_plain(hung.along)))
    }

    pub fn hung_speed(&self, entity: Entity) -> Option<Fx> {
        let hung = self.hung.get(&entity)?;
        let id = self.bodies.get(&entity)?.id;
        let axis = self.axis_in_the_world(entity)?;
        let speed = match hung.kind {
            Joint::Hinge => body_get_angular_velocity(&self.solver, id),
            Joint::Slide => body_get_linear_velocity(&self.solver, id),
        };
        Some(hung.kind.out_of_solver(dot(speed, axis)))
    }

    pub fn drive(&mut self, entity: Entity, speed: Fx, gain: Fx) {
        let Some(hung) = self.hung.get(&entity) else {
            return;
        };
        let speed = hung.kind.into_solver(speed);
        let most = to_real(to_fx(hung.kind.into_solver(gain)) * hung.weight);
        let joint = hung.joint;
        let world = &mut self.solver;
        let now = match hung.kind {
            Joint::Hinge => (
                revolute_joint_get_motor_speed(world, joint),
                revolute_joint_get_max_motor_torque(world, joint),
            ),
            Joint::Slide => (
                prismatic_joint_get_motor_speed(world, joint),
                prismatic_joint_get_max_motor_force(world, joint),
            ),
        };
        if now == (speed, most) {
            return;
        }
        match hung.kind {
            Joint::Hinge => {
                revolute_joint_set_motor_speed(world, joint, speed);
                revolute_joint_set_max_motor_torque(world, joint, most);
            }
            Joint::Slide => {
                prismatic_joint_set_motor_speed(world, joint, speed);
                prismatic_joint_set_max_motor_force(world, joint, most);
            }
        }
        joint_wake_bodies(world, joint);
    }

    pub fn let_it_open(&mut self, entity: Entity, opens_to: Fx) {
        let Some(hung) = self.hung.get(&entity) else {
            return;
        };
        let upper = hung.kind.into_solver(opens_to);
        let joint = hung.joint;
        let world = &mut self.solver;
        let now = match hung.kind {
            Joint::Hinge => (
                revolute_joint_get_lower_limit(world, joint),
                revolute_joint_get_upper_limit(world, joint),
            ),
            Joint::Slide => (
                prismatic_joint_get_lower_limit(world, joint),
                prismatic_joint_get_upper_limit(world, joint),
            ),
        };
        if now == (Real::ZERO, upper) {
            return;
        }
        match hung.kind {
            Joint::Hinge => revolute_joint_set_limits(world, joint, Real::ZERO, upper),
            Joint::Slide => prismatic_joint_set_limits(world, joint, Real::ZERO, upper),
        }
        joint_wake_bodies(world, joint);
    }

    pub fn fling(&mut self, entity: Entity, speed: Fx) {
        let Some(axis) = self.axis_in_the_world(entity) else {
            return;
        };
        let (kind, id) = (self.hung[&entity].kind, self.bodies[&entity].id);
        let velocity = mul_sv(kind.into_solver(speed), axis);
        match kind {
            Joint::Slide => body_set_linear_velocity(&mut self.solver, id, velocity),
            Joint::Hinge => {
                let hinge = self.hinge_to_middle(entity);
                body_set_angular_velocity(&mut self.solver, id, velocity);
                let around = tickora_solver::math_functions::cross(velocity, hinge);
                body_set_linear_velocity(&mut self.solver, id, around);
            }
        }
    }

    fn hinge_to_middle(&self, entity: Entity) -> Vec3 {
        let middle = metres(self.middle_of_mass(entity).unwrap_or_default());
        let frame =
            tickora_solver::joint::joint_get_local_frame_b(&self.solver, self.hung[&entity].joint);
        let turn = self.body(entity).map_or(Rotation::NONE, |it| it.place.turn);
        rotate_vector(turn.to_solver(), middle - frame.p)
    }
}
