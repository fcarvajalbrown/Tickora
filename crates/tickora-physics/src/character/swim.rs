use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::body::Mobility;
use crate::character::climb::{ClimbArea, ClimbWay};
use crate::character::motion::Motion;
use crate::character::{
    CharacterInput, CharacterMovement, CharacterStep, CharacterTuning, Size, at_height,
    flat_length, per_tick, towards,
};
use crate::query::{QueryParams, Struck};
use crate::turn::sin_cos;
use crate::units::metres;
use crate::world::PhysicsWorld;

const EYES_ABOVE_THE_WATER: Fx = Fx::from_int(12);
const SWIMS_BEFORE_HE_FLOATS: Fx = Fx::from_int(13);
const NEAR_THE_SURFACE: Fx = Fx::from_int(20);
const LOOKS_DOWN_TO_DIVE: Fx = Fx::from_int(25);
const HIGHEST_EDGE: Fx = Fx::from_int(70);
const EDGE_BEYOND_HIS_BODY: [Fx; 3] = [Fx::from_int(15), Fx::from_int(30), Fx::from_int(45)];
const AWAY_FROM_THE_WALL: Fx = Fx::from_raw(Fx::ONE.raw() / 5 * 6);
const DRIFTS_BACK: Fx = Fx::from_int(4);
const NARROW: Fx = Fx::from_int(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwimTuning {
    pub speed: Fx,
    pub fast_speed: Fx,
    pub rise: Fx,
    pub sink: Fx,
    pub stroke_up: Fx,
    pub gain: Fx,
}

impl Default for SwimTuning {
    fn default() -> SwimTuning {
        SwimTuning {
            speed: Fx::from_int(150),
            fast_speed: Fx::from_int(230),
            rise: Fx::from_int(45),
            sink: Fx::from_int(110),
            stroke_up: Fx::from_int(160),
            gain: Fx::from_int(420),
        }
    }
}

impl CharacterTuning {
    pub fn floats_at(&self) -> Fx {
        self.standing_height - self.eye_below_top - EYES_ABOVE_THE_WATER
    }

    pub fn swims_from(&self) -> Fx {
        self.floats_at() - SWIMS_BEFORE_HE_FLOATS
    }

    pub fn swims(
        &self,
        world: &PhysicsWorld,
        feet: Location,
        surface: Fx,
        params: &QueryParams,
    ) -> bool {
        let shallow = surface - self.swims_from();
        feet.z < shallow && self.floor_below(world, feet, shallow, params).is_none()
    }

    pub fn edge_ahead(
        &self,
        world: &PhysicsWorld,
        feet: Location,
        surface: Fx,
        yaw: Fx,
        params: &QueryParams,
    ) -> Option<ClimbArea> {
        let (sin, cos) = sin_cos(yaw);
        let ahead = |far: Fx| Location::new(feet.x + cos * far, feet.y + sin * far, feet.z);
        let onto = EDGE_BEYOND_HIS_BODY.iter().find_map(|beyond| {
            let over = at_height(ahead(self.radius + *beyond), surface + HIGHEST_EDGE);
            let hit = world.line_trace(over, at_height(over, feet.z), params)?;
            let stands_still = match hit.struck {
                Struck::Level => true,
                Struck::Body(entity) => world
                    .setup(entity)
                    .is_some_and(|it| it.mobility != Mobility::Dynamic),
            };
            let is_shallow = hit.at.z > surface - self.swims_from();
            let onto = at_height(over, hit.at.z);
            let has_room = [Size::Standing, Size::Crouching]
                .into_iter()
                .any(|size| self.fits(world, onto, size, params));
            (stands_still && is_shallow && hit.normal.z > cos_of_a_steep_floor() && has_room)
                .then_some(onto)
        })?;
        Some(ClimbArea {
            way: ClimbWay::Ledge { onto },
            foot: ahead(self.radius * AWAY_FROM_THE_WALL),
            yaw,
            half_width: NARROW,
            height: onto.z - feet.z,
        })
    }
}

fn cos_of_a_steep_floor() -> Fx {
    Fx::from_ratio(7, 10)
}

impl CharacterMovement {
    fn swims_towards(
        &self,
        tuning: &CharacterTuning,
        swimming: &SwimTuning,
        input: &CharacterInput,
        (feet, surface): (Location, Fx),
    ) -> Location {
        let speed = if input.running {
            swimming.fast_speed
        } else {
            swimming.speed
        };
        let below = surface - tuning.floats_at() - feet.z;
        let is_level = below < NEAR_THE_SURFACE && input.pitch > -LOOKS_DOWN_TO_DIVE;
        let pitch = if is_level { Fx::ZERO } else { input.pitch };
        let (up, along) = sin_cos(pitch);
        let level = CharacterInput {
            yaw: Fx::ZERO,
            ..*input
        }
        .direction();
        let (sin, cos) = sin_cos(input.yaw);
        let (forward, right) = (level.x * along, level.y);
        let steers_up = level.x * up * speed;
        let drifts = (below * DRIFTS_BACK).clamp(-swimming.rise, swimming.rise);
        let rises = if input.crouching {
            -swimming.sink
        } else if steers_up == Fx::ZERO {
            drifts
        } else {
            steers_up
        };
        Location::new(
            (cos * forward - sin * right) * speed,
            (sin * forward + cos * right) * speed,
            rises,
        )
    }

    pub fn swim(
        &mut self,
        world: &PhysicsWorld,
        tuning: &CharacterTuning,
        swimming: &SwimTuning,
        (feet, surface): (&mut Location, Fx),
        input: &CharacterInput,
        params: &QueryParams,
    ) -> CharacterStep {
        let before = *feet;
        *feet = self.change_size(world, tuning, *feet, false, params);
        self.floor = None;
        self.fall_speed = Fx::ZERO;
        self.floor_height = feet.z;
        let wanted = self.swims_towards(tuning, swimming, input, (*feet, surface));
        let most = per_tick(swimming.gain);
        self.velocity = Location::new(
            towards(self.velocity.x, wanted.x, most),
            towards(self.velocity.y, wanted.y, most),
            towards(self.velocity.z, wanted.z, most + most),
        );
        if input.jumping {
            self.velocity.z = self.velocity.z.max(swimming.stroke_up);
        }
        let highest = surface - tuning.floats_at() - feet.z;
        let rise = per_tick(self.velocity.z);
        let rise = if rise > Fx::ZERO {
            rise.min(highest.max(Fx::ZERO))
        } else {
            rise
        };
        let motion = Motion {
            body: tuning.body(self.size),
            feet: *feet,
            step: metres(Location::new(
                per_tick(self.velocity.x),
                per_tick(self.velocity.y),
                rise,
            )),
            velocity: self.velocity,
            footing: None,
            fences: &[],
        };
        let moved = world.move_character(&motion, params);
        *feet = moved.feet;
        self.velocity = moved.velocity;
        self.blocked_by = moved.blocked_by;
        self.still_ticks = 0;
        let flat = flat_length(feet.x - before.x, feet.y - before.y);
        let risen = feet.z - before.z;
        self.settle_eye(tuning, risen, flat);
        CharacterStep {
            travelled: flat_length(flat, risen),
            swam: true,
            ..CharacterStep::default()
        }
    }
}
