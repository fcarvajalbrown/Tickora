use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_physics::{CharacterMovement, Size};
use tickora_play::Mover;

use crate::tuning::{
    CROUCHED_LOUDNESS, CROUCHED_STRIDE_CM, RUN_LOUDNESS, SWUM_STRIDE_CM, WALK_LOUDNESS, WALKER,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Outcome {
    #[default]
    Playing,
    Escaped,
    Caught,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gait {
    Crouching,
    Walking,
    Running,
}

impl Gait {
    pub fn of(mover: &Mover, movement: &CharacterMovement) -> Gait {
        match (movement.size, mover.running) {
            (Size::Crouching, _) => Gait::Crouching,
            (Size::Standing, true) => Gait::Running,
            (Size::Standing, false) => Gait::Walking,
        }
    }

    pub fn loudness(self) -> Fx {
        match self {
            Gait::Crouching => CROUCHED_LOUDNESS,
            Gait::Walking => WALK_LOUDNESS,
            Gait::Running => RUN_LOUDNESS,
        }
    }

    pub fn stride_cm(self, swims: bool) -> i32 {
        match self {
            _ if swims => SWUM_STRIDE_CM,
            Gait::Crouching => CROUCHED_STRIDE_CM,
            Gait::Walking => WALKER.walk_stride_cm,
            Gait::Running => WALKER.run_stride_cm,
        }
    }
}

impl Outcome {
    pub fn name(self) -> &'static str {
        match self {
            Outcome::Playing => "playing",
            Outcome::Escaped => "escaped",
            Outcome::Caught => "caught",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Player {
    pub outcome: Outcome,
    pub ended_ticks: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Lamp {
    pub on: bool,
}

impl Component for Player {
    const NAME: &'static str = "player";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_len_prefixed(self.outcome.name().as_bytes());
        hasher.write_u32(self.ended_ticks);
    }

    fn fields(&self) -> Fields {
        let outcome = self.outcome.name().to_string();
        vec![
            ("outcome", FieldValue::Text(outcome)),
            ("ended_ticks", FieldValue::Int(self.ended_ticks.into())),
        ]
    }
}

impl Component for Lamp {
    const NAME: &'static str = "lamp";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.on);
    }

    fn fields(&self) -> Fields {
        vec![("on", FieldValue::Bool(self.on))]
    }
}
