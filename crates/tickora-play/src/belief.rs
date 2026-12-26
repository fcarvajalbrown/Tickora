use tickora_core::hash::StateHasher;
use tickora_core::rng::Rng;

use crate::grid::{Grid, Tile};

pub const SIDE: i32 = 32;
pub const FULL: u16 = u16::MAX;
const DOUBLED_UNDER: u16 = 4_096;
const SHARE: u32 = 8;

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Belief {
    corner: Tile,
    cells: Vec<u16>,
}

impl Belief {
    pub fn lost_at(tile: Tile) -> Belief {
        let mut belief = Belief {
            corner: Tile::new(tile.row - SIDE / 2, tile.column - SIDE / 2),
            cells: vec![0; (SIDE * SIDE) as usize],
        };
        belief.heard_at(tile);
        belief
    }

    pub fn forget(&mut self) {
        self.cells.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.cells.iter().all(|cell| *cell == 0)
    }

    fn index(&self, tile: Tile) -> Option<usize> {
        let row = tile.row - self.corner.row;
        let column = tile.column - self.corner.column;
        let inside = (0..SIDE).contains(&row) && (0..SIDE).contains(&column);
        (inside && !self.cells.is_empty()).then(|| (row * SIDE + column) as usize)
    }

    fn tile(&self, index: usize) -> Tile {
        let index = index as i32;
        Tile::new(
            self.corner.row + index / SIDE,
            self.corner.column + index % SIDE,
        )
    }

    pub fn of(&self, tile: Tile) -> u16 {
        self.index(tile).map_or(0, |index| self.cells[index])
    }

    pub fn heard_at(&mut self, tile: Tile) {
        if let Some(index) = self.index(tile) {
            self.cells[index] = FULL;
        }
    }

    pub fn rule_out(&mut self, tile: Tile) {
        if let Some(index) = self.index(tile) {
            self.cells[index] = 0;
        }
    }

    pub fn rule_out_around(&mut self, tile: Tile) {
        self.rule_out(tile);
        for beside in tile.neighbours() {
            self.rule_out(beside);
        }
    }

    pub fn spread(&mut self, grid: &Grid) {
        let open = |tile: Tile| grid.contains(tile) && !grid.blocks_walking(tile);
        let mut next: Vec<u32> = self.cells.iter().map(|cell| u32::from(*cell)).collect();
        for index in 0..self.cells.len() {
            let tile = self.tile(index);
            let share = u32::from(self.cells[index]) / SHARE;
            if share == 0 || !open(tile) {
                continue;
            }
            for beside in tile.neighbours() {
                let Some(to) = self.index(beside).filter(|_| open(beside)) else {
                    continue;
                };
                next[index] -= share;
                next[to] += share;
            }
        }
        for (cell, number) in self.cells.iter_mut().zip(next) {
            *cell = u16::try_from(number).unwrap_or(FULL);
        }
        self.swell();
    }

    fn swell(&mut self) {
        let largest = self.cells.iter().copied().max().unwrap_or(0);
        if largest == 0 || largest >= DOUBLED_UNDER {
            return;
        }
        for cell in &mut self.cells {
            *cell = cell.saturating_mul(2);
        }
    }

    pub fn likeliest(&self, count: usize, reached: impl Fn(Tile) -> bool) -> Vec<(Tile, u16)> {
        let mut held: Vec<(Tile, u16)> = self
            .cells
            .iter()
            .enumerate()
            .filter(|(_, number)| **number > 0)
            .map(|(index, number)| (self.tile(index), *number))
            .filter(|(tile, _)| reached(*tile))
            .collect();
        held.sort_by_key(|(tile, number)| (std::cmp::Reverse(*number), *tile));
        held.truncate(count);
        held
    }

    pub fn draw(
        &self,
        count: usize,
        reached: impl Fn(Tile) -> bool,
        dice: &mut Rng,
    ) -> Option<Tile> {
        let held = self.likeliest(count, reached);
        let all: u32 = held.iter().map(|(_, number)| u32::from(*number)).sum();
        if all == 0 {
            return None;
        }
        let mut drawn = dice.below(all);
        for (tile, number) in &held {
            if drawn < u32::from(*number) {
                return Some(*tile);
            }
            drawn -= u32::from(*number);
        }
        held.last().map(|(tile, _)| *tile)
    }

    pub fn held(&self) -> impl Iterator<Item = (Tile, u16)> + '_ {
        self.cells
            .iter()
            .enumerate()
            .filter(|(_, number)| **number > 0)
            .map(|(index, number)| (self.tile(index), *number))
    }

    pub fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_i32(self.corner.row);
        hasher.write_i32(self.corner.column);
        hasher.write_u64(self.cells.len() as u64);
        for cell in &self.cells {
            hasher.write_u32(u32::from(*cell));
        }
    }
}
