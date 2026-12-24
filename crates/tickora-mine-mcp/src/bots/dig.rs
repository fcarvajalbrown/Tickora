use tickora_mine::component::Pickaxe;
use tickora_mine::grid::{BROKEN_WALL, STORE, WEAK_WALL};
use tickora_mine::power::{Action, BREACH_TUNING};
use tickora_mine::{FuelCan, Grid, Tile};

use super::{Bot, Command, Tool, engine};

const TICKS_PER_TILE: u32 = 75;
const DIG_LOOK_TICKS: u64 = 6;
const START_DIGGING_TILES: u32 = 12;
const DOWN_TOOLS_TILES: u32 = 6;
const NOISE_IS_WORTH_TILES: u32 = 4;
const ON_THE_WAY_TILES: u32 = 5;
const DIG_TRIPS: u32 = 4;
const PATIENCE_TICKS: u64 = 7_200;

type Way = fn(&Bot, &Grid, Tile) -> Option<u32>;

fn digging_tiles() -> u32 {
    (BREACH_TUNING.swing_ticks * BREACH_TUNING.blows).div_ceil(TICKS_PER_TILE)
}

fn opened(grid: &Grid, wall: Tile) -> Grid {
    let mut open = grid.clone();
    open.set_cell(wall, BROKEN_WALL)
        .expect("the legend has a broken wall");
    open
}

impl Bot {
    fn may_dig(&self) -> bool {
        !self.forbidden.contains(&Tool::Pickaxe)
    }

    fn aware_of(&self, tile: Tile) -> bool {
        self.knows(tile)
            || self.grid().has_mark(tile, WEAK_WALL) && self.beside(tile).is_some()
            || self.grid().has_mark(tile, STORE)
                && tile.neighbours().into_iter().any(|wall| {
                    self.grid().has_mark(wall, WEAK_WALL) && self.beside(wall).is_some()
                })
    }

    fn beside(&self, wall: Tile) -> Option<Tile> {
        let grid = self.grid();
        wall.neighbours()
            .into_iter()
            .filter(|tile| !grid.blocks_walking(*tile) && self.knows(*tile))
            .filter_map(|tile| self.walk_to(tile).map(|steps| (steps, tile)))
            .min()
            .map(|(_, tile)| tile)
    }

    fn walls_known(&self) -> Vec<Tile> {
        let grid = self.grid();
        grid.marked(WEAK_WALL)
            .into_iter()
            .filter(|wall| grid.is_weak_wall(*wall) && self.beside(*wall).is_some())
            .collect()
    }

    fn pickaxe_known(&self) -> Option<Tile> {
        let mine = self.mine();
        let (pickaxe, _) = mine.world().query::<Pickaxe>().into_iter().next()?;
        let at = mine.location(pickaxe);
        let tile = self.grid().tile_at(at.x, at.y);
        (self.knows(tile) && self.walk_to(tile).is_some()).then_some(tile)
    }

    pub(super) fn steps_to_the_engine(&self, grid: &Grid, from: Tile) -> Option<u32> {
        let reach = grid.walking_distances_through(from, |tile| self.aware_of(tile));
        engine(grid)
            .neighbours()
            .into_iter()
            .filter_map(|tile| grid.distance_in(&reach, tile))
            .min()
    }

    pub(super) fn steps_for_fuel(&self, grid: &Grid, from: Tile) -> Option<u32> {
        if self.forbidden.contains(&Tool::Cans) {
            return None;
        }
        let mine = self.mine();
        let out = grid.walking_distances_through(from, |tile| self.aware_of(tile));
        let back = grid.walking_distances_through(engine(grid), |tile| self.aware_of(tile));
        mine.world()
            .query::<FuelCan>()
            .into_iter()
            .filter_map(|(can, _)| {
                let at = mine.location(can);
                let tile = grid.tile_at(at.x, at.y);
                let home = grid.distance_in(&back, tile).unwrap_or(0);
                grid.distance_in(&out, tile).map(|steps| steps + home)
            })
            .min()
    }

    fn nearest_walls(&self) -> Vec<Tile> {
        let mut walls: Vec<(u32, Tile)> = self
            .walls_known()
            .into_iter()
            .filter_map(|wall| Some((self.walk_to(self.beside(wall)?)?, wall)))
            .collect();
        walls.sort_unstable();
        walls.into_iter().map(|(_, wall)| wall).collect()
    }

    pub(super) fn can_dig(&self) -> bool {
        (self.mine().has_pickaxe() || self.pickaxe_known().is_some())
            && !self.walls_known().is_empty()
    }

    pub(super) fn dig_on_trial(&mut self) -> bool {
        if !self.may_ask(Tool::Pickaxe)
            || self.coming()
            || self.gap(self.tile()) <= START_DIGGING_TILES
            || !self.can_dig()
        {
            return false;
        }
        let walls = self.nearest_walls();
        let answer = self.ask(1 + walls.len().min(2));
        let Some(wall) = answer.checked_sub(1).and_then(|index| walls.get(index)) else {
            return false;
        };
        self.dig_out(*wall);
        true
    }

    fn dig_out(&mut self, wall: Tile) {
        let until = self.tick() + PATIENCE_TICKS;
        while self.playing() && self.tick() < until && self.grid().is_weak_wall(wall) {
            let before = self.tick();
            if self.cage_is_here() {
                return;
            } else if self.coming() {
                self.hide();
            } else if let Some(tile) = self.pickaxe_known() {
                self.take_the_pickaxe(tile);
            } else {
                self.dig(wall);
            }
            if self.tick() == before {
                self.stand_by();
            }
        }
    }

    pub(super) fn dig_if_shorter(&mut self, way: Way) -> bool {
        let tired = self.dig_trips >= DIG_TRIPS || self.told_not_to(Tool::Pickaxe);
        if tired || !self.may_dig() || self.coming() || self.gap(self.tile()) <= START_DIGGING_TILES
        {
            return false;
        }
        let grid = self.grid();
        let here = self.tile();
        let round = way(self, grid, here).unwrap_or(u32::MAX);
        let (from, detour, pickaxe) = if self.mine().has_pickaxe() {
            (here, 0, None)
        } else {
            let Some(pickaxe) = self.pickaxe_known() else {
                return false;
            };
            let steps = self.walk_to(pickaxe).unwrap_or(u32::MAX);
            (pickaxe, steps, Some(pickaxe))
        };
        let best = self
            .walls_known()
            .into_iter()
            .filter_map(|wall| {
                let through = way(self, &opened(grid, wall), from)?;
                Some((through + digging_tiles() + NOISE_IS_WORTH_TILES, wall))
            })
            .min();
        let Some((through, wall)) = best else {
            return false;
        };
        if detour.saturating_add(through) >= round {
            return false;
        }
        self.dig_trips += 1;
        match pickaxe {
            Some(tile) => self.take_the_pickaxe(tile),
            None => self.dig(wall),
        }
        true
    }

    pub(super) fn pick_up_what_is_close(&mut self) -> bool {
        if !self.may_dig() || self.mine().has_pickaxe() || self.coming() {
            return false;
        }
        let close = self.pickaxe_known().filter(|tile| {
            self.walk_to(*tile)
                .is_some_and(|steps| steps <= ON_THE_WAY_TILES)
        });
        let Some(tile) = close else {
            return false;
        };
        self.take_the_pickaxe(tile);
        true
    }

    fn take_the_pickaxe(&mut self, tile: Tile) {
        self.go(tile);
        let offered = |bot: &Bot| {
            bot.mine()
                .prompt()
                .is_some_and(|prompt| prompt.ends_with("TAKE THE PICKAXE"))
        };
        if self.playing() && self.tile() == tile && offered(self) {
            self.use_it();
        }
    }

    fn dig(&mut self, wall: Tile) {
        let Some(place) = self.beside(wall) else {
            return;
        };
        self.go(place);
        if !self.playing() || self.tile() != place || self.coming() {
            return;
        }
        self.halt();
        let begun = self.mine().prompt() == Some(Action::Dig(wall).prompt());
        self.tally.add("digs begun", i64::from(begun));
        self.press(Command::Hold(true));
        while self.playing()
            && self.mine().prompt() == Some(Action::Dig(wall).prompt())
            && !self.hunted()
            && self.gap(place) > DOWN_TOOLS_TILES
        {
            self.wait(DIG_LOOK_TICKS);
        }
        self.press(Command::Hold(false));
        if begun && self.grid().is_weak_wall(wall) {
            let left = !self.playing() || self.hunted() || self.gap(place) <= DOWN_TOOLS_TILES;
            self.tally.add("digs left for the monster", i64::from(left));
            self.tally.add("digs that failed", i64::from(!left));
        }
        if self.playing() && self.coming() {
            self.hide();
        }
    }

    pub(super) fn break_every_wall(&mut self) {
        let until = self.tick() + PATIENCE_TICKS;
        while self.playing() && self.tick() < until && self.may_dig() {
            let before = self.tick();
            if self.coming() {
                self.hide();
            } else if let Some(tile) = self.pickaxe_known() {
                self.take_the_pickaxe(tile);
            } else if let Some(wall) = self.walls_known().first().copied() {
                self.dig(wall);
            } else {
                return;
            }
            if self.tick() == before {
                self.stand_by();
            }
        }
    }
}
