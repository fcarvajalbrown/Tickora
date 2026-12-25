use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::hash::StateHasher;

use crate::grid::{Grid, Tile};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorTuning {
    pub open_cell: u8,
    pub swing_ticks: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Door {
    pub tile: Tile,
    pub open: bool,
    pub swing: u32,
}

impl Door {
    pub fn shut(tile: Tile) -> Door {
        Door {
            tile,
            open: false,
            swing: 0,
        }
    }

    pub fn open(&mut self, tuning: &DoorTuning, grid: &mut Grid) -> Result<bool, String> {
        if self.open {
            return Ok(false);
        }
        grid.set_cell(self.tile, tuning.open_cell)?;
        self.open = true;
        Ok(true)
    }

    pub fn step(&mut self, tuning: &DoorTuning) {
        if self.open {
            self.swing = (self.swing + 1).min(tuning.swing_ticks);
        }
    }

    pub fn finish(&mut self, tuning: &DoorTuning) {
        if self.open {
            self.swing = tuning.swing_ticks;
        }
    }
}

impl Component for Door {
    const NAME: &'static str = "door";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_i32(self.tile.row);
        hasher.write_i32(self.tile.column);
        hasher.write_bool(self.open);
        hasher.write_u32(self.swing);
    }

    fn fields(&self) -> Fields {
        vec![
            ("row", FieldValue::Int(i64::from(self.tile.row))),
            ("column", FieldValue::Int(i64::from(self.tile.column))),
            ("open", FieldValue::Bool(self.open)),
            ("swing", FieldValue::Int(i64::from(self.swing))),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{Cell, Legend};

    const TUNING: DoorTuning = DoorTuning {
        open_cell: b'/',
        swing_ticks: 3,
    };

    fn hall() -> Grid {
        let cells = [Cell::open(b'_'), Cell::wall(b'|'), Cell::open(b'/')];
        Grid::parse(Legend::new(&cells, b'|', 200).unwrap(), "_|_").unwrap()
    }

    #[test]
    fn a_door_opens_the_way_at_once_and_its_leaf_swings_after() {
        let mut grid = hall();
        let mut door = Door::shut(Tile::new(0, 1));
        let (here, there) = (Tile::new(0, 0), Tile::new(0, 2));
        door.step(&TUNING);
        assert_eq!((door.open, door.swing), (false, 0));
        assert_eq!(grid.path(here, there), None);
        assert_eq!(door.open(&TUNING, &mut grid), Ok(true));
        assert!(grid.path(here, there).is_some());
        assert_eq!(door.swing, 0);
        for _ in 0..9 {
            door.step(&TUNING);
        }
        assert_eq!(door.swing, 3);
        assert_eq!(door.open(&TUNING, &mut grid), Ok(false));
    }

    #[test]
    fn a_door_that_cannot_change_its_cell_stays_shut() {
        let mut grid = hall();
        let unknown = DoorTuning {
            open_cell: b'?',
            ..TUNING
        };
        let mut door = Door::shut(Tile::new(0, 1));
        assert!(door.open(&unknown, &mut grid).is_err());
        assert!(!door.open);
        door.finish(&TUNING);
        assert_eq!(door.swing, 0);
    }
}
