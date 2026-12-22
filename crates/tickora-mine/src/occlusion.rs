use std::cell::RefCell;

use tickora_audio::Occluder;
use tickora_audio::mixer::UNITY;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::grid::{Grid, TILE_CM, Tile};
use crate::movement;

const BLOCKED_AT_LEAST: i64 = UNITY * 2 / 5;
const DETOUR_FOR_FULL_CM: i64 = 900;

pub struct Rock<'a> {
    grid: &'a Grid,
    walked: RefCell<Option<(Tile, Vec<Option<u32>>)>>,
}

impl<'a> Rock<'a> {
    pub fn new(grid: &'a Grid) -> Self {
        Rock {
            grid,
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

impl Occluder for Rock<'_> {
    fn occlusion(&self, listener: Location, source: Location) -> i64 {
        if self.grid.line_clear(&listener, &source) {
            return 0;
        }
        let Some(tiles) = self.walking_tiles(listener, source) else {
            return UNITY;
        };
        let walk = Fx::from_int(tiles as i32 * TILE_CM);
        let detour = (walk - movement::distance(listener, source))
            .floor_to_int()
            .clamp(0, DETOUR_FOR_FULL_CM);
        BLOCKED_AT_LEAST + (UNITY - BLOCKED_AT_LEAST) * detour / DETOUR_FOR_FULL_CM
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO_ROADS: &str = "#########\n#S.....L#\n#######.#\n#GM.....#\n#########\n";

    #[test]
    fn rock_between_occludes_more_the_longer_the_way_round() {
        let grid = Grid::parse(TWO_ROADS).unwrap();
        let rock = Rock::new(&grid);
        let at = |row, column| grid.centre(Tile::new(row, column));
        assert_eq!(rock.occlusion(at(1, 1), at(1, 6)), 0);
        assert_eq!(rock.occlusion(at(3, 1), at(3, 7)), 0);
        let far_round = rock.occlusion(at(1, 1), at(3, 1));
        let short_round = rock.occlusion(at(1, 6), at(3, 6));
        assert_eq!(far_round, UNITY);
        assert_eq!(rock.walking_tiles(at(1, 6), at(3, 6)), Some(4));
        assert!(short_round > BLOCKED_AT_LEAST && short_round < far_round);
        assert_eq!(rock.walking_tiles(at(1, 1), at(0, 1)), Some(1));
    }
}
