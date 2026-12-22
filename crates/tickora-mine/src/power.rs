use tickora_core::noise::Location;

use crate::grid::Grid;

pub const START_FUEL: u32 = 3_600;
pub const MAX_FUEL: u32 = 10_800;
pub const CAN_FUEL: u32 = 2_700;

pub fn is_lit(_grid: &Grid, _at: &Location) -> bool {
    false
}
