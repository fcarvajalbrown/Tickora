#![allow(deprecated)]

use std::rc::Rc;

use rhai::{Engine, NativeCallContextStore};
use tickora_core::debugging::Named;

use crate::language::Running;

#[derive(Default)]
pub(crate) struct Lines;

impl Lines {
    pub fn of(_: &Running) -> Lines {
        Lines
    }
}

pub(crate) fn register(_: &mut Engine, _: &Rc<Running>) {}

impl Running {
    pub(crate) fn looks_at_lines(&self) -> bool {
        false
    }

    pub(crate) fn enter_graph(&self, _: &str, _: &str, _: &NativeCallContextStore) {}

    pub(crate) fn leave_graph(&self) {}

    pub(crate) fn stands_at_a_box(&self, _: &str, _: &str) {}

    pub(crate) fn reach_a_box(
        &self,
        _: (&str, &str, &str),
        _: impl FnOnce() -> Vec<Named>,
        _: &NativeCallContextStore,
    ) {
    }
}
