use tickora_mine::grid::COAL_PILE;
use tickora_mine::power::Action;
use tickora_mine::{Mode, RELEASE_TICKS, THROW_TICKS, Tile};

use super::tally::THROW;
use super::{Bot, Command, Tool, landing};

pub(super) const ON_THE_WAY_TILES: u32 = 2;
const STOCKING_TILES: u32 = 14;
const LURE_EVERY_TICKS: u64 = 240;
const THROW_TILES: i32 = 4;
const NEAREST_TILES: u32 = 4;
const FARTHEST_TILES: u32 = 12;
const TOO_NEAR_TO_CREEP_TILES: u32 = 3;
const DIRECTIONS: [(i32, i32, i32); 4] =
    [(-1, 0, 0), (0, 1, 9_000), (1, 0, 18_000), (0, -1, 27_000)];

impl Bot {
    fn may_throw(&self) -> bool {
        !self.forbidden.contains(&Tool::Lumps)
    }

    pub(super) fn stay_stocked_with_coal(&mut self) {
        self.coal_trip_tiles = STOCKING_TILES;
    }

    pub(super) fn knows_a_pile(&self) -> bool {
        self.grid()
            .marked(COAL_PILE)
            .into_iter()
            .any(|tile| self.knows(tile) && self.walk_to(tile).is_some())
    }

    pub(super) fn take_coal_close_by(&mut self) -> bool {
        if !self.may_throw() || self.mine().lumps() > 0 || self.coming() {
            return false;
        }
        let close = self
            .grid()
            .marked(COAL_PILE)
            .into_iter()
            .filter(|tile| self.knows(*tile))
            .filter_map(|tile| self.walk_to(tile).map(|steps| (steps, tile)))
            .min()
            .filter(|(steps, _)| *steps <= self.coal_trip_tiles);
        let Some((_, pile)) = close else {
            return false;
        };
        self.go(pile);
        let offered = self.playing() && self.mine().prompt() == Some(Action::TakeCoal.prompt());
        if offered && self.tile() == pile {
            self.use_it();
        }
        true
    }

    pub(super) fn throw_a_lure(&mut self) {
        let ready = self.playing()
            && (self.mine().lumps() > 0 || !self.may_throw())
            && !self.mine().has_prop()
            && self.tick() >= self.next_lure;
        let Some(hunter) = self.threat().filter(|_| ready) else {
            return;
        };
        let roused = matches!(hunter.mode, Mode::Hunt | Mode::Investigate);
        let gap = self.gap(self.tile());
        if !roused || !(NEAREST_TILES..=FARTHEST_TILES).contains(&gap) || self.in_its_view() {
            return;
        }
        let Some(yaw) = self.best_throw() else {
            return;
        };
        self.watch(&THROW);
        let throws = if self.may_ask(Tool::Lumps) {
            self.ask(2) == 1
        } else {
            self.may_throw() && !self.told_not_to(Tool::Lumps)
        };
        if !throws {
            self.next_lure = self.tick() + LURE_EVERY_TICKS;
            return;
        }
        self.halt();
        self.press(Command::Look {
            yaw: yaw - self.yaw,
            pitch: 0,
        });
        self.yaw = yaw;
        self.press(Command::Throw);
        self.wait(u64::from(THROW_TICKS - RELEASE_TICKS) + 1);
        self.next_lure = self.tick() + LURE_EVERY_TICKS;
        self.quiet_until = self.next_lure;
    }

    pub(super) fn keeps_quiet(&self) -> bool {
        self.tick() < self.quiet_until && self.gap(self.tile()) > TOO_NEAR_TO_CREEP_TILES
    }

    fn best_throw(&self) -> Option<i32> {
        let grid = self.grid();
        let here = self.tile();
        let to_lift = grid.walking_distances(landing(self));
        let from_lift = |tile: Tile| grid.distance_in(&to_lift, tile);
        let mine = from_lift(here)?;
        DIRECTIONS
            .into_iter()
            .filter_map(|(rows, columns, yaw)| {
                let lands = (1..=THROW_TILES)
                    .map(|step| Tile::new(here.row + rows * step, here.column + columns * step))
                    .take_while(|tile| !grid.blocks_walking(*tile))
                    .last()?;
                let away = i64::from(from_lift(lands)?) - i64::from(mine);
                (away >= 2).then_some((away, yaw))
            })
            .max()
            .map(|(_, yaw)| yaw)
    }
}
