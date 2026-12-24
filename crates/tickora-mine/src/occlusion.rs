use tickora_audio::Occluder;
use tickora_audio::mixer::UNITY;
use tickora_core::noise::Location;
use tickora_play::{GridOccluder, OcclusionTuning};

use crate::grid::Grid;

pub const TUNING: OcclusionTuning = OcclusionTuning {
    blocked_at_least: UNITY * 2 / 5,
    detour_for_full_cm: 900,
};

pub struct Rock<'a>(GridOccluder<'a>);

impl<'a> Rock<'a> {
    pub fn new(grid: &'a Grid) -> Self {
        Rock(GridOccluder::new(grid, TUNING))
    }

    pub fn walking_tiles(&self, from: Location, to: Location) -> Option<u32> {
        self.0.walking_tiles(from, to)
    }
}

impl Occluder for Rock<'_> {
    fn occlusion(&self, listener: Location, source: Location) -> i64 {
        self.0.occlusion(listener, source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Tile;

    const TWO_ROADS: &str = "##########\n#S......##\n#######.##\n#GM.....L#\n##########\n";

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
        assert!(short_round > TUNING.blocked_at_least && short_round < far_round);
        assert_eq!(rock.walking_tiles(at(1, 1), at(0, 1)), Some(1));
    }
}
