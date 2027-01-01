use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_physics::CharacterInput;

pub const FULL_TURN: i32 = 36_000;
pub const MOST_PITCH: i32 = 8_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Player {
    pub yaw: i32,
    pub pitch: i32,
    pub forward: i8,
    pub right: i8,
    pub running: bool,
    pub crouching: bool,
    pub jumping: bool,
    pub lamp: bool,
    pub stride: Fx,
}

impl Player {
    pub fn turn(&mut self, yaw: i32, pitch: i32) {
        self.yaw = (self.yaw + yaw).rem_euclid(FULL_TURN);
        self.pitch = (self.pitch + pitch).clamp(-MOST_PITCH, MOST_PITCH);
    }

    pub fn yaw_degrees(&self) -> Fx {
        Fx::from_ratio(self.yaw.into(), 100)
    }

    pub fn pitch_degrees(&self) -> Fx {
        Fx::from_ratio(self.pitch.into(), 100)
    }

    pub fn look_to(&mut self, yaw: Fx, pitch: Fx) {
        let half = Fx::from_ratio(1, 2);
        let hundredths = |degrees: Fx| (degrees * Fx::from_int(100) + half).floor_to_int() as i32;
        self.yaw = hundredths(yaw).rem_euclid(FULL_TURN);
        self.pitch = hundredths(pitch).clamp(-MOST_PITCH, MOST_PITCH);
    }

    pub fn input(&self) -> CharacterInput {
        CharacterInput {
            forward: self.forward,
            right: self.right,
            lean: None,
            yaw: Fx::from_ratio(self.yaw.into(), 100),
            pitch: Fx::from_ratio(self.pitch.into(), 100),
            running: self.running,
            crouching: self.crouching,
            jumping: self.jumping,
        }
    }
}

impl Component for Player {
    const NAME: &'static str = "player";

    fn hash_into(&self, hasher: &mut StateHasher) {
        for part in [self.yaw, self.pitch, self.forward.into(), self.right.into()] {
            hasher.write_i32(part);
        }
        for part in [self.running, self.crouching, self.jumping, self.lamp] {
            hasher.write_bool(part);
        }
        self.stride.hash_into(hasher);
    }

    fn fields(&self) -> Fields {
        vec![
            ("yaw", FieldValue::Int(self.yaw.into())),
            ("pitch", FieldValue::Int(self.pitch.into())),
            ("forward", FieldValue::Int(self.forward.into())),
            ("right", FieldValue::Int(self.right.into())),
            ("running", FieldValue::Bool(self.running)),
            ("wants_to_crouch", FieldValue::Bool(self.crouching)),
            ("lamp", FieldValue::Bool(self.lamp)),
            ("stride", FieldValue::Fx(self.stride)),
        ]
    }
}
