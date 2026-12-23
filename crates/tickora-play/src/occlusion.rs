use std::cell::RefCell;

use tickora_audio::Occluder;
use tickora_audio::mixer::UNITY;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::grid::{Grid, Tile};
use crate::mover::distance;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcclusionTuning {
    pub blocked_at_least: i64,
    pub detour_for_full_cm: i64,
}

pub struct GridOccluder<'a> {
    grid: &'a Grid,
    tuning: OcclusionTuning,
    walked: RefCell<Option<(Tile, Vec<Option<u32>>)>>,
}

impl<'a> GridOccluder<'a> {
    pub fn new(grid: &'a Grid, tuning: OcclusionTuning) -> Self {
        GridOccluder {
            grid,
            tuning,
            walked: RefCell::new(None),
        }
    }

    pub fn walking_tiles(&self, from: Location, to: Location) -> Option<u32> {
        let here = self.grid.tile_at(from.x, from.y);
        let there = self.grid.tile_at(to.x, to.y);
        let mut walked = self.walked.borrow_mut();
        if walked.as_ref().is_none_or(|(tile, _)| *tile != here) {
            *walked = Some((here, self.grid.walking_distances(here)));
        }
        let (_, distances) = walked.as_ref().expect("filled just above");
        let at = |tile: Tile| self.grid.distance_in(distances, tile);
        at(there).or_else(|| {
            there
                .neighbours()
                .into_iter()
                .filter_map(at)
                .min()
                .map(|steps| steps + 1)
        })
    }
}

impl Occluder for GridOccluder<'_> {
    fn occlusion(&self, listener: Location, source: Location) -> i64 {
        if self.grid.line_clear(&listener, &source) {
            return 0;
        }
        let Some(tiles) = self.walking_tiles(listener, source) else {
            return UNITY;
        };
        let OcclusionTuning {
            blocked_at_least,
            detour_for_full_cm,
        } = self.tuning;
        let detour_for_full_cm = detour_for_full_cm.max(1);
        let walk = Fx::from_int(tiles as i32 * self.grid.tile_cm());
        let detour = (walk - distance(listener, source))
            .floor_to_int()
            .clamp(0, detour_for_full_cm);
        blocked_at_least + (UNITY - blocked_at_least) * detour / detour_for_full_cm
    }
}
