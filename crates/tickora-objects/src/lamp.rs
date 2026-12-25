use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::hash::StateHasher;

use crate::plan::Row;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LampState {
    pub lit: bool,
}

impl Component for LampState {
    const NAME: &'static str = "lamp";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.lit);
    }

    fn fields(&self) -> Fields {
        vec![("lit", FieldValue::Bool(self.lit))]
    }
}

impl LampState {
    pub(crate) fn new(lit: bool) -> LampState {
        LampState { lit }
    }
}

pub(crate) fn act(world: &mut World, row: &Row, action: &str) -> Option<&'static str> {
    let state = world.get_mut::<LampState>(row.entity?)?;
    let lit = match action {
        "light" => true,
        "put_out" => false,
        _ => !state.lit,
    };
    if lit == state.lit {
        return None;
    }
    state.lit = lit;
    Some(if lit { "lit" } else { "put_out" })
}
