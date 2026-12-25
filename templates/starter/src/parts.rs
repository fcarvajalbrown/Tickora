use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::hash::StateHasher;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Outcome {
    #[default]
    Playing,
    Escaped,
    Caught,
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Door {
    pub open: bool,
    pub swing: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Flask;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Gait {
    pub steps: u32,
    pub yaw: i32,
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

impl Component for Door {
    const NAME: &'static str = "door";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.open);
        hasher.write_u32(self.swing);
    }

    fn fields(&self) -> Fields {
        vec![
            ("open", FieldValue::Bool(self.open)),
            ("swing", FieldValue::Int(self.swing.into())),
        ]
    }
}

impl Component for Flask {
    const NAME: &'static str = "flask";

    fn hash_into(&self, _hasher: &mut StateHasher) {}

    fn fields(&self) -> Fields {
        Vec::new()
    }
}

impl Component for Gait {
    const NAME: &'static str = "gait";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.steps);
        hasher.write_i32(self.yaw);
    }

    fn fields(&self) -> Fields {
        vec![
            ("steps", FieldValue::Int(self.steps.into())),
            ("yaw", FieldValue::Int(self.yaw.into())),
        ]
    }
}
