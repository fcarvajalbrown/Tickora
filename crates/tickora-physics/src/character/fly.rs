use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::character::motion::Motion;
use crate::character::{
    CharacterInput, CharacterMovement, CharacterStep, CharacterTuning, per_tick,
};
use crate::query::QueryParams;
use crate::turn::sin_cos;
use crate::units::metres;
use crate::world::PhysicsWorld;

const SPEED: Fx = Fx::from_int(400);
const FAST: Fx = Fx::from_int(1_200);

impl CharacterMovement {
    pub fn fly(
        &mut self,
        world: &PhysicsWorld,
        tuning: &CharacterTuning,
        feet: &mut Location,
        input: &CharacterInput,
        through_walls: Option<&QueryParams>,
    ) -> CharacterStep {
        let speed = if input.running { FAST } else { SPEED };
        let (up, along) = sin_cos(input.pitch);
        let level = CharacterInput {
            yaw: Fx::ZERO,
            ..*input
        }
        .direction();
        let (sin, cos) = sin_cos(input.yaw);
        let (forward, right) = (level.x * along, level.y);
        self.velocity = Location::new(
            (cos * forward - sin * right) * speed,
            (sin * forward + cos * right) * speed,
            level.x * up * speed,
        );
        let step = Location::new(
            per_tick(self.velocity.x),
            per_tick(self.velocity.y),
            per_tick(self.velocity.z),
        );
        *feet = match through_walls {
            None => Location::new(feet.x + step.x, feet.y + step.y, feet.z + step.z),
            Some(params) => {
                let motion = Motion {
                    body: tuning.body(self.size),
                    feet: *feet,
                    step: metres(step),
                    velocity: self.velocity,
                    footing: None,
                    fences: &[],
                };
                world.move_character(&motion, params).feet
            }
        };
        self.floor = None;
        self.fall_speed = Fx::ZERO;
        self.floor_height = feet.z;
        self.still_ticks = 0;
        CharacterStep::default()
    }
}
