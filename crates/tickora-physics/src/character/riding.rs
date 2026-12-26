use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_solver::body::body_apply_force;

use crate::body::Mobility;
use crate::character::{CharacterMovement, CharacterStep, CharacterTuning, STILL};
use crate::query::Struck;
use crate::units::{metres, to_centimetres};
use crate::world::PhysicsWorld;

impl CharacterMovement {
    pub(super) fn carried_at(
        &self,
        world: &PhysicsWorld,
        tuning: &CharacterTuning,
        feet: Location,
    ) -> Location {
        let Some(floor) = self.floor.filter(|_| tuning.rides) else {
            return Location::default();
        };
        match floor.struck {
            Struck::Body(entity) => {
                let under = Location::new(feet.x, feet.y, floor.height);
                world.speed_there(entity, under).unwrap_or_default()
            }
            Struck::Level => Location::default(),
        }
    }

    pub fn press_down(
        &self,
        world: &mut PhysicsWorld,
        tuning: &CharacterTuning,
        feet: Location,
        step: &CharacterStep,
    ) {
        let Some(floor) = self.floor.filter(|_| tuning.mass > Fx::ZERO) else {
            return;
        };
        let Struck::Body(entity) = floor.struck else {
            return;
        };
        let Some(entry) = world.bodies.get(&entity) else {
            return;
        };
        if entry.setup.mobility != Mobility::Dynamic {
            return;
        }
        let id = entry.id;
        let gravity = to_centimetres(world.solver.gravity.z);
        let weight = Location::new(Fx::ZERO, Fx::ZERO, tuning.mass * gravity);
        let under = Location::new(feet.x, feet.y, floor.height);
        let wakes = step.travelled > STILL || step.landed_at.is_some();
        body_apply_force(
            &mut world.solver,
            id,
            metres(weight),
            metres(under),
            wakes,
        );
    }
}
