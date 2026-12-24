use std::collections::BTreeSet;

use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::grid::{Grid, Tile};
use crate::mover::distance;

pub fn is_lit(grid: &Grid, lamp_mark: &str, reach_cm: i32, at: &Location) -> bool {
    grid.tiles()
        .filter(|tile| grid.has_mark(*tile, lamp_mark))
        .map(|tile| grid.centre(tile))
        .any(|lamp| reaches(grid, &lamp, reach_cm, at))
}

pub fn reaches(grid: &Grid, lamp: &Location, reach_cm: i32, at: &Location) -> bool {
    distance(*at, *lamp) <= Fx::from_int(reach_cm) && grid.line_clear(at, lamp)
}

pub fn lit_tiles(grid: &Grid, lamp_mark: &str, reach_cm: i32) -> BTreeSet<Tile> {
    grid.tiles()
        .filter(|tile| {
            !grid.blocks_walking(*tile) && is_lit(grid, lamp_mark, reach_cm, &grid.centre(*tile))
        })
        .collect()
}
