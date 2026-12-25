use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::hash::StateHasher;

use crate::grid::{Grid, Tile};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BreachTuning {
    pub swing_ticks: u32,
    pub strike_at: u32,
    pub blows: u32,
    pub broken_cell: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Breach {
    pub tile: Tile,
    pub swing: u32,
    pub blows: u32,
    pub broken: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BreachReport {
    pub struck: bool,
    pub broke: bool,
}

impl Breach {
    pub fn whole(tile: Tile) -> Breach {
        Breach {
            tile,
            swing: 0,
            blows: 0,
            broken: false,
        }
    }

    pub fn step(
        &mut self,
        tuning: &BreachTuning,
        swinging: bool,
        grid: &mut Grid,
    ) -> Result<BreachReport, String> {
        if self.broken || !swinging {
            self.swing = 0;
            return Ok(BreachReport::default());
        }
        let struck = self.swing == tuning.strike_at;
        let broke = struck && self.blows + 1 >= tuning.blows;
        if broke {
            grid.set_cell(self.tile, tuning.broken_cell)?;
            self.broken = true;
        }
        self.blows += u32::from(struck);
        self.swing = if broke {
            0
        } else {
            (self.swing + 1) % tuning.swing_ticks.max(tuning.strike_at + 1)
        };
        Ok(BreachReport { struck, broke })
    }
}

impl Component for Breach {
    const NAME: &'static str = "breach";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_i32(self.tile.row);
        hasher.write_i32(self.tile.column);
        hasher.write_u32(self.swing);
        hasher.write_u32(self.blows);
        hasher.write_bool(self.broken);
    }

    fn fields(&self) -> Fields {
        vec![
            ("row", FieldValue::Int(i64::from(self.tile.row))),
            ("column", FieldValue::Int(i64::from(self.tile.column))),
            ("swing", FieldValue::Int(i64::from(self.swing))),
            ("blows", FieldValue::Int(i64::from(self.blows))),
            ("broken", FieldValue::Bool(self.broken)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{Cell, Legend};

    const TUNING: BreachTuning = BreachTuning {
        swing_ticks: 10,
        strike_at: 4,
        blows: 3,
        broken_cell: b'_',
    };

    fn hall() -> Grid {
        let cells = [Cell::open(b'_'), Cell::wall(b'%'), Cell::wall(b'#')];
        Grid::parse(Legend::new(&cells, b'#', 100).unwrap(), "_%_").unwrap()
    }

    fn swung(breach: &mut Breach, grid: &mut Grid, ticks: u32) -> Vec<BreachReport> {
        (0..ticks)
            .map(|_| breach.step(&TUNING, true, grid).unwrap())
            .collect()
    }

    #[test]
    fn each_swing_strikes_once_and_the_last_blow_opens_the_tile_for_good() {
        let mut grid = hall();
        let middle = Tile::new(0, 1);
        let mut breach = Breach::whole(middle);
        let first = swung(&mut breach, &mut grid, 24);
        assert_eq!(first.iter().filter(|report| report.struck).count(), 2);
        assert!(grid.blocks_walking(middle) && !breach.broken);
        assert!(swung(&mut breach, &mut grid, 1)[0].broke);
        assert!(!grid.blocks_walking(middle) && !grid.blocks_sight(middle));
        assert!(
            swung(&mut breach, &mut grid, 30)
                .iter()
                .all(|report| *report == BreachReport::default())
        );
    }

    #[test]
    fn letting_go_loses_the_swing_but_not_the_blows() {
        let mut grid = hall();
        let mut breach = Breach::whole(Tile::new(0, 1));
        swung(&mut breach, &mut grid, 8);
        assert_eq!((breach.blows, breach.swing), (1, 8));
        breach.step(&TUNING, false, &mut grid).unwrap();
        assert_eq!((breach.blows, breach.swing), (1, 0));
    }

    #[test]
    fn a_legend_without_the_broken_cell_is_an_error_and_the_wall_stands() {
        let mut grid = hall();
        let mut breach = Breach::whole(Tile::new(0, 1));
        let wrong = BreachTuning {
            blows: 1,
            strike_at: 0,
            broken_cell: b'?',
            ..TUNING
        };
        assert!(breach.step(&wrong, true, &mut grid).is_err());
        assert!(!breach.broken);
        assert_eq!(grid, hall());
    }
}
