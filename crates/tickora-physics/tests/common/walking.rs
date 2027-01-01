use tickora_core::ecs::Component;
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{
    Body, BodySetup, Channel, CharacterInput, CharacterMovement, CharacterStep, CharacterTuning,
    Lift, Mobility, Passenger, PhysicsWorld, Placed, QueryParams, Shape,
};

use super::entity;

pub const REST: CharacterInput = CharacterInput {
    forward: 0,
    right: 0,
    lean: None,
    yaw: Fx::ZERO,
    pitch: Fx::ZERO,
    running: false,
    crouching: false,
    jumping: false,
};
pub const EAST: CharacterInput = CharacterInput { forward: 1, ..REST };
pub const BACK: CharacterInput = CharacterInput {
    forward: -1,
    ..REST
};
pub const LEAP: CharacterInput = CharacterInput {
    jumping: true,
    ..EAST
};

pub struct Walker {
    pub world: PhysicsWorld,
    pub tuning: CharacterTuning,
    pub movement: CharacterMovement,
    pub feet: Location,
    pub lift: Option<(u32, Lift)>,
}

impl Walker {
    pub fn new(world: PhysicsWorld, feet: Location) -> Walker {
        let tuning = CharacterTuning::default().among_loose_things();
        Walker {
            world,
            tuning,
            movement: CharacterMovement::standing(&tuning, feet),
            feet,
            lift: None,
        }
    }

    pub fn step(&mut self, input: CharacterInput) -> CharacterStep {
        let params = QueryParams::on(Channel::Characters);
        if let Some((index, lift)) = &mut self.lift {
            let passenger = Passenger {
                tuning: &self.tuning,
                movement: &self.movement,
                feet: self.feet,
            };
            lift.drive(&mut self.world, entity(*index), Some(passenger))
                .unwrap();
        }
        self.world.step();
        let step = self
            .movement
            .step(&self.world, &self.tuning, &mut self.feet, &input, &params);
        let (world, tuning) = (&mut self.world, &self.tuning);
        self.movement.press_down(world, tuning, self.feet, &step);
        self.movement
            .push_what_is_ahead(world, tuning, self.feet, &input, &params);
        step
    }

    pub fn go(&mut self, input: CharacterInput, ticks: u32) {
        for _ in 0..ticks {
            self.step(input);
        }
    }

    pub fn place(&self) -> [f64; 3] {
        [self.feet.x, self.feet.y, self.feet.z].map(Fx::to_f64)
    }

    pub fn body(&self, index: u32) -> Body {
        self.world.body(entity(index)).unwrap()
    }

    pub fn at(&self, index: u32) -> [f64; 3] {
        let at = self.body(index).place.at;
        [at.x, at.y, at.z].map(Fx::to_f64)
    }

    pub fn hash(&self) -> u64 {
        let mut hasher = StateHasher::new();
        self.movement.hash_into(&mut hasher);
        Component::hash_into(&self.feet, &mut hasher);
        if let Some((_, lift)) = &self.lift {
            lift.hash_into(&mut hasher);
        }
        self.world.hash_into(&mut hasher);
        hasher.finish()
    }
}

pub fn platform(half: Location) -> BodySetup {
    BodySetup {
        mobility: Mobility::Kinematic,
        ..BodySetup::fixed(vec![Placed::from(Shape::Box { half })])
    }
}
