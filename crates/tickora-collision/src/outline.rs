use tickora_assets::AssetSource;
use tickora_project::{Kinds, Level};
use tickora_render::Lines;

use crate::{Parts, parts};

pub const SOLID: [u8; 4] = [80, 225, 165, 255];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outline {
    pub lines: Lines,
    pub left_out: Vec<String>,
}

pub fn outline(level: &Level, kinds: &Kinds, source: &dyn AssetSource) -> Outline {
    let Parts {
        parts,
        faults,
        warnings,
        ..
    } = parts(level, kinds, source);
    let edges = parts.iter().flat_map(|part| part.form.outline()).flatten();
    let ends = edges.map(|at| [at.x, at.y, at.z].map(|part| part.to_f64() as f32));
    let left_out = faults.into_iter().chain(warnings);
    Outline {
        lines: Lines {
            ends: ends.collect(),
            color: SOLID,
        },
        left_out: left_out.map(|warning| warning.to_string()).collect(),
    }
}
