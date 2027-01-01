use serde::{Deserialize, Serialize};
use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_solver::body::{
    body_set_angular_damping, body_set_linear_damping, body_set_sleep_threshold, create_body,
    destroy_body,
};
use tickora_solver::id::{BodyId, JointId};
use tickora_solver::joint::{
    create_distance_joint, destroy_joint, distance_joint_set_length,
    distance_joint_set_length_range, joint_wake_bodies,
};
use tickora_solver::math_functions::Transform;
use tickora_solver::real::Real;
use tickora_solver::types::{BodyDef, DistanceJointDef, default_distance_joint_def};

use crate::error::PhysicsError;
use crate::hung::plus;
use crate::units::{metres, to_metres};
use crate::world::PhysicsWorld;

const SWING_SLOWS: Real = Real::from_raw(Real::ONE.raw() / 4);
const SPIN_SLOWS: Real = Real::from_raw(Real::ONE.raw());
const RESTS_BELOW: Real = Real::from_raw(Real::ONE.raw() / 100);
const OTHERS_REST_BELOW: Real = Real::from_raw(Real::ONE.raw() / 20);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Tied {
    pub thing: Entity,
    pub joint: JointId,
    frame: BodyId,
    on_the_thing: Location,
}

impl PhysicsWorld {
    pub fn tie(
        &mut self,
        rope: Entity,
        thing: Entity,
        from: Location,
        on_the_thing: Location,
        long: Fx,
    ) -> Result<(), PhysicsError> {
        if self.tied.contains_key(&rope) {
            return Err(PhysicsError::Taken);
        }
        let body = self.bodies.get(&thing).ok_or(PhysicsError::Unknown)?.id;
        let frame = create_body(
            &mut self.solver,
            &BodyDef {
                position: metres(from),
                ..BodyDef::default()
            },
        );
        let mut def = DistanceJointDef {
            length: to_metres(long),
            enable_limit: true,
            max_length: to_metres(long),
            enable_spring: true,
            ..default_distance_joint_def()
        };
        (def.base.body_id_a, def.base.body_id_b) = (frame, body);
        def.base.local_frame_b = Transform {
            p: metres(on_the_thing),
            ..def.base.local_frame_b
        };
        def.base.collide_connected = true;
        let joint = create_distance_joint(&mut self.solver, &def);
        body_set_linear_damping(&mut self.solver, body, SWING_SLOWS);
        body_set_angular_damping(&mut self.solver, body, SPIN_SLOWS);
        body_set_sleep_threshold(&mut self.solver, body, RESTS_BELOW);
        let tied = Tied {
            thing,
            joint,
            frame,
            on_the_thing,
        };
        self.tied.insert(rope, tied);
        Ok(())
    }

    pub fn wind(&mut self, rope: Entity, long: Fx) {
        if let Some(tied) = self.tied.get(&rope) {
            let long = to_metres(long);
            distance_joint_set_length_range(&mut self.solver, tied.joint, Real::ZERO, long);
            distance_joint_set_length(&mut self.solver, tied.joint, long);
            joint_wake_bodies(&mut self.solver, tied.joint);
        }
    }

    pub fn untie(&mut self, rope: Entity) -> bool {
        let Some(tied) = self.tied.remove(&rope) else {
            return false;
        };
        destroy_joint(&mut self.solver, tied.joint, true);
        destroy_body(&mut self.solver, tied.frame);
        let is_free = self.tied.values().all(|other| other.thing != tied.thing);
        if let Some(entry) = self.bodies.get(&tied.thing).filter(|_| is_free) {
            body_set_linear_damping(&mut self.solver, entry.id, Real::ZERO);
            body_set_angular_damping(&mut self.solver, entry.id, Real::ZERO);
            body_set_sleep_threshold(&mut self.solver, entry.id, OTHERS_REST_BELOW);
        }
        true
    }

    pub fn tied_at(&self, rope: Entity) -> Option<Location> {
        let tied = self.tied.get(&rope)?;
        let place = self.body(tied.thing)?.place;
        Some(plus(place.at, place.turn.axes().turn(tied.on_the_thing)))
    }

    pub(crate) fn untie_all_from(&mut self, thing: Entity) {
        let ropes = self.tied.iter().filter(|(_, tied)| tied.thing == thing);
        let ropes: Vec<Entity> = ropes.map(|(rope, _)| *rope).collect();
        for rope in ropes {
            self.untie(rope);
        }
    }
}
