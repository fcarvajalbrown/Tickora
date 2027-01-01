use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::grid::{Grid, Tile};
use crate::mover::{approach, distance};

pub trait Place {
    fn grid(&self) -> &Grid;

    fn tile_of(&self, at: Location) -> Tile;

    fn centre(&self, tile: Tile) -> Location;

    fn clear(&self, from: &Location, to: &Location) -> bool;

    fn within_arms(&self, from: &Location, to: &Location) -> bool;

    fn within_reach(&self, from: Location, to: Location) -> bool;

    fn step_towards(&self, from: Location, target: Tile, speed: Fx) -> Location;

    fn ahead(&self, from: Location, to: Location) -> Tile;

    fn reached_from(&self, here: Tile) -> impl Fn(Tile) -> bool {
        let grid = self.grid();
        let distances = grid.walking_distances(here);
        move |tile| grid.distance_in(&distances, tile).is_some()
    }

    fn steps_to(&self, goal: Tile) -> impl Fn(Tile) -> Option<u32> {
        let grid = self.grid();
        let distances = grid.walking_distances(goal);
        move |tile| grid.distance_in(&distances, tile)
    }

    fn tiles_reached_from(&self, here: Tile) -> Vec<Tile> {
        let is_reached = self.reached_from(here);
        self.grid()
            .tiles()
            .filter(|tile| is_reached(*tile))
            .collect()
    }

    fn is_dead_end(&self, tile: Tile) -> bool {
        self.grid().is_dead_end(tile)
    }

    fn away(&self, from: Location, to: Location) -> Fx {
        distance(from, to)
    }

    fn tiles_apart(&self, here: Tile, there: Tile) -> u32 {
        here.row.abs_diff(there.row) + here.column.abs_diff(there.column)
    }
}

impl Place for Grid {
    fn grid(&self) -> &Grid {
        self
    }

    fn tile_of(&self, at: Location) -> Tile {
        self.tile_at(at.x, at.y)
    }

    fn centre(&self, tile: Tile) -> Location {
        Grid::centre(self, tile)
    }

    fn clear(&self, from: &Location, to: &Location) -> bool {
        self.line_clear(from, to)
    }

    fn within_arms(&self, from: &Location, to: &Location) -> bool {
        self.line_clear(from, to)
    }

    fn within_reach(&self, from: Location, to: Location) -> bool {
        within_reach(self, self.tile_of(from), self.tile_of(to))
    }

    fn step_towards(&self, from: Location, target: Tile, speed: Fx) -> Location {
        advance(self, from, target, speed)
    }

    fn ahead(&self, from: Location, to: Location) -> Tile {
        let here = self.tile_of(to);
        let x = (to.x - from.x).raw();
        let y = (to.y - from.y).raw();
        if x.unsigned_abs() >= y.unsigned_abs() {
            Tile::new(here.row - x.signum() as i32, here.column)
        } else {
            Tile::new(here.row, here.column + y.signum() as i32)
        }
    }
}

pub fn within_reach(grid: &Grid, here: Tile, there: Tile) -> bool {
    let near = (here.row - there.row).abs() <= 1 && (here.column - there.column).abs() <= 1;
    near && [here.row, there.row].into_iter().all(|row| {
        [here.column, there.column]
            .into_iter()
            .all(|column| !grid.blocks_walking(Tile::new(row, column)))
    })
}

pub fn advance(grid: &Grid, from: Location, target: Tile, speed: Fx) -> Location {
    advance_through(grid, from, target, speed, |_| true)
}

pub(crate) fn advance_through(
    grid: &Grid,
    from: Location,
    target: Tile,
    speed: Fx,
    passable: impl Fn(Tile) -> bool,
) -> Location {
    let here = grid.tile_at(from.x, from.y);
    let next = if here == target {
        target
    } else {
        match grid.next_step_through(here, target, passable) {
            Some(next) => next,
            None => return from,
        }
    };
    approach(from, grid.centre(next), speed)
}
