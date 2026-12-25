use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::hash::StateHasher;

use crate::grid::{Grid, Tile};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CollapseTuning {
    pub fallen_cell: u8,
    pub settle_ticks: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stage {
    #[default]
    Standing,
    Propped,
    Cracking,
    Fallen,
}

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::Standing => "standing",
            Stage::Propped => "propped",
            Stage::Cracking => "cracking",
            Stage::Fallen => "fallen",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Collapse {
    pub tile: Tile,
    pub stage: Stage,
    pub ticks: u32,
}

impl Collapse {
    pub fn standing(tile: Tile) -> Collapse {
        Collapse {
            tile,
            stage: Stage::Standing,
            ticks: 0,
        }
    }

    pub fn propped(tile: Tile) -> Collapse {
        Collapse {
            stage: Stage::Propped,
            ..Collapse::standing(tile)
        }
    }

    pub fn prop(&mut self) -> bool {
        if !matches!(self.stage, Stage::Standing | Stage::Cracking) {
            return false;
        }
        self.stage = Stage::Propped;
        self.ticks = 0;
        true
    }

    pub fn knock_out(&mut self, warning_ticks: u32) -> bool {
        if self.stage != Stage::Propped {
            return false;
        }
        self.stage = Stage::Standing;
        self.crack(warning_ticks)
    }

    pub fn crack(&mut self, warning_ticks: u32) -> bool {
        if self.stage != Stage::Standing {
            return false;
        }
        self.stage = Stage::Cracking;
        self.ticks = warning_ticks.max(1);
        true
    }

    pub fn step(&mut self, tuning: &CollapseTuning, grid: &mut Grid) -> Result<bool, String> {
        match self.stage {
            Stage::Standing | Stage::Propped => Ok(false),
            Stage::Cracking if self.ticks > 1 => {
                self.ticks -= 1;
                Ok(false)
            }
            Stage::Cracking => {
                grid.set_cell(self.tile, tuning.fallen_cell)?;
                self.stage = Stage::Fallen;
                self.ticks = 0;
                Ok(true)
            }
            Stage::Fallen => {
                self.ticks = (self.ticks + 1).min(tuning.settle_ticks);
                Ok(false)
            }
        }
    }

    pub fn is_fallen(&self) -> bool {
        self.stage == Stage::Fallen
    }

    pub fn is_propped(&self) -> bool {
        self.stage == Stage::Propped
    }

    pub fn is_cracking(&self) -> bool {
        self.stage == Stage::Cracking
    }
}

impl Component for Collapse {
    const NAME: &'static str = "collapse";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_i32(self.tile.row);
        hasher.write_i32(self.tile.column);
        hasher.write_len_prefixed(self.stage.name().as_bytes());
        hasher.write_u32(self.ticks);
    }

    fn fields(&self) -> Fields {
        vec![
            ("row", FieldValue::Int(i64::from(self.tile.row))),
            ("column", FieldValue::Int(i64::from(self.tile.column))),
            ("stage", FieldValue::Text(self.stage.name().to_string())),
            ("ticks", FieldValue::Int(i64::from(self.ticks))),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{Cell, Legend};

    const TUNING: CollapseTuning = CollapseTuning {
        fallen_cell: b'%',
        settle_ticks: 5,
    };

    fn hall() -> Grid {
        let cells = [Cell::open(b'_'), Cell::wall(b'%'), Cell::wall(b'#')];
        Grid::parse(Legend::new(&cells, b'#', 100).unwrap(), "___").unwrap()
    }

    #[test]
    fn a_prop_holds_a_cracking_roof_until_it_is_knocked_out() {
        let mut grid = hall();
        let mut roof = Collapse::standing(Tile::new(0, 1));
        assert!(!roof.knock_out(2));
        assert!(roof.crack(2) && roof.prop());
        for _ in 0..20 {
            assert_eq!(roof.step(&TUNING, &mut grid), Ok(false));
        }
        assert!(roof.is_propped() && !roof.crack(2) && !roof.prop());
        assert!(roof.knock_out(2));
        assert_eq!(roof.step(&TUNING, &mut grid), Ok(false));
        assert_eq!(roof.step(&TUNING, &mut grid), Ok(true));
        assert!(!roof.prop() && !roof.knock_out(2));
    }

    #[test]
    fn a_roof_warns_for_its_ticks_then_closes_its_tile_once() {
        let mut grid = hall();
        let middle = Tile::new(0, 1);
        let mut roof = Collapse::standing(middle);
        assert_eq!(roof.step(&TUNING, &mut grid), Ok(false));
        assert!(roof.crack(3));
        assert!(!roof.crack(50));
        let fell: Vec<bool> = (0..5)
            .map(|_| roof.step(&TUNING, &mut grid).unwrap())
            .collect();
        assert_eq!(fell, [false, false, true, false, false]);
        assert!(roof.is_fallen() && !roof.is_cracking());
        assert!(grid.blocks_walking(middle) && grid.blocks_sight(middle));
        assert_eq!(roof.ticks, 2);
        for _ in 0..9 {
            roof.step(&TUNING, &mut grid).unwrap();
        }
        assert_eq!(roof.ticks, TUNING.settle_ticks);
        assert!(!roof.crack(3));
    }

    #[test]
    fn a_legend_without_the_rubble_is_an_error_and_the_roof_stays_up() {
        let mut grid = hall();
        let mut roof = Collapse::standing(Tile::new(0, 1));
        roof.crack(1);
        let wrong = CollapseTuning {
            fallen_cell: b'?',
            ..TUNING
        };
        assert!(roof.step(&wrong, &mut grid).is_err());
        assert!(roof.is_cracking());
        assert_eq!(grid, hall());
    }
}
