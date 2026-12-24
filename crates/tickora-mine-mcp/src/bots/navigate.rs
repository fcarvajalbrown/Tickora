use tickora_mine::{FuelCan, Lamp, Mode, Monster, Tile, monster, power};

use super::{Bot, Command, Nerve, Threat, Tool, engine, ground, landing, mode};

pub(super) const ALARM_TILES: u32 = 7;
const CALM_TILES: u32 = 11;
const LEAVE_TILES: u32 = 10;
const HEED_TILES: u32 = 18;
const STARTLE_TILES: u32 = 5;
const RUN_TICKS_PER_TILE: u32 = 40;
const HUNT_TICKS_PER_TILE: u32 = 50;

struct Gaps<'a> {
    bot: &'a Bot,
    threat: Option<Tile>,
    distances: Vec<Option<u32>>,
}

impl Gaps<'_> {
    fn to(&self, tile: Tile) -> u32 {
        let Some(threat) = self.threat else {
            return u32::MAX;
        };
        let known = self.bot.grid().distance_in(&self.distances, tile);
        match known {
            Some(tiles) => tiles,
            None if self.bot.senses.is_none() => u32::MAX,
            None => tile.row.abs_diff(threat.row) + tile.column.abs_diff(threat.column),
        }
    }
}

impl Bot {
    pub(super) fn threat(&self) -> Option<Threat> {
        match &self.senses {
            Some(senses) => senses.threat(self.tick()),
            None => {
                let at = self.mine().location(self.mine().monster());
                Some(Threat {
                    tile: self.grid().tile_at(at.x, at.y),
                    mode: mode(self),
                })
            }
        }
    }

    pub(super) fn knows(&self, tile: Tile) -> bool {
        self.senses
            .as_ref()
            .is_none_or(|senses| self.by_the_chalk || senses.knows(tile))
    }

    fn gaps(&self) -> Gaps<'_> {
        let threat = self.threat().map(|threat| threat.tile);
        let distances = threat.map_or(Vec::new(), |tile| {
            self.grid()
                .walking_distances_through(tile, |tile| self.knows(tile))
        });
        Gaps {
            bot: self,
            threat,
            distances,
        }
    }

    pub(super) fn gap(&self, tile: Tile) -> u32 {
        self.gaps().to(tile)
    }

    pub(super) fn hunted(&self) -> bool {
        self.threat().is_some_and(|t| t.mode == Mode::Hunt)
    }

    pub(super) fn coming(&self) -> bool {
        let gap = self.gap(self.tile());
        let leave = match self.nerve {
            Nerve::Hurried => STARTLE_TILES,
            _ => LEAVE_TILES,
        };
        let looking = self.threat().is_some_and(|t| t.mode == Mode::Investigate);
        self.hunted() || looking && gap <= HEED_TILES || gap <= leave
    }

    fn exposed(&self) -> Vec<Tile> {
        let Some(threat) = self.threat() else {
            return Vec::new();
        };
        let mine = self.mine();
        let grid = ground(mine);
        let blind = self.senses.is_some();
        let from = if blind {
            grid.centre(threat.tile)
        } else {
            mine.location(mine.monster())
        };
        let lamp = mine.lamp_shining();
        grid.tiles()
            .filter(|tile| !grid.blocks_walking(*tile))
            .filter(|tile| {
                let at = grid.centre(*tile);
                let lit = lamp || mine.lamps_powered() && power::is_lit(grid, &at);
                if blind {
                    return lit && grid.line_clear(&from, &at);
                }
                let watcher: &Monster = mine.get(mine.monster());
                let quarry = monster::Quarry {
                    entity: mine.player(),
                    at,
                    lit,
                };
                monster::sees(grid, watcher, from, quarry)
            })
            .collect()
    }

    fn lamp(&mut self, on: bool) {
        if self.mine().get::<Lamp>(self.mine().player()).on != on {
            self.press(Command::Lamp);
            self.wait(1);
        }
    }

    fn wind(&mut self) {
        if self.forbidden.contains(&Tool::Wind) {
            return;
        }
        self.halt();
        self.press(Command::Wind(true));
        while self.playing() {
            let (charge, full) = self.mine().lamp_charge();
            let wary = self.nerve != Nerve::Careless;
            if charge >= full - 1 || wary && self.gap(self.tile()) <= ALARM_TILES {
                break;
            }
            self.wait(10);
        }
        self.press(Command::Wind(false));
        self.wait(1);
    }

    pub(super) fn tend_lamp(&mut self) {
        if self.nerve == Nerve::Careful {
            let safe = !self.hunted() && self.gap(self.tile()) > CALM_TILES;
            self.lamp(safe && !self.mine().lamps_powered());
        } else {
            self.lamp(true);
        }
        let (charge, full) = self.mine().lamp_charge();
        let low = match self.nerve {
            Nerve::Hurried => 1,
            _ if self.senses.is_some() => full / 4,
            _ => full / 2,
        };
        if self.mine().lamp_shining() && charge < low || charge == 0 {
            self.wind();
        }
    }

    pub(super) fn stand_by(&mut self) {
        self.halt();
        self.wait(30);
    }

    pub(super) fn advance_one(&mut self, to: Tile) {
        let here = self.tile();
        if self.nerve != Nerve::Careful {
            if self.nerve == Nerve::Hurried {
                if self.coming() {
                    if !self.hunted() || !self.step_ahead_of_it(to) {
                        self.flee();
                    }
                    return;
                }
                let calm = self.threat().is_none();
                if self.run != calm {
                    self.set_run(calm);
                }
            }
            match self.safe_step(here, to, 0, &[]) {
                Some(next) => self.step_to(next),
                None => self.stand_by(),
            }
            return;
        }
        if self.hunted() {
            if !self.step_ahead_of_it(to) {
                self.flee();
            }
            return;
        }
        let exposed = self.exposed();
        if self.run {
            self.set_run(false);
        }
        let next = [8, 6, 4, 3, 2]
            .into_iter()
            .find_map(|clearance| self.safe_step(here, to, clearance, &exposed));
        match (next, self.retreat(&exposed)) {
            (Some(next), _) => self.step_to(next),
            (None, Some(away)) if self.gap(here) <= ALARM_TILES => self.step_to(away),
            _ => self.stand_by(),
        }
    }

    pub(super) fn flee(&mut self) {
        let exposed = self.exposed();
        let grid = self.grid().clone();
        let here = self.tile();
        let known: Vec<Tile> = grid
            .tiles()
            .filter(|tile| !grid.blocks_walking(*tile) && self.knows(*tile))
            .collect();
        let gaps = self.gaps();
        let near_misses: Vec<(Tile, u32)> =
            known.iter().map(|tile| (*tile, gaps.to(*tile))).collect();
        let monster_gap = |tile: Tile| {
            near_misses
                .binary_search_by_key(&tile, |(tile, _)| *tile)
                .map_or(0, |index| near_misses[index].1)
        };
        let open = |next: Tile| next == here || monster_gap(next) > 2;
        let ahead = |tile: Tile| {
            let steps = grid.walking_distances_through(tile, open);
            grid.distance_in(&steps, here)
                .filter(|steps| monster_gap(tile) > *steps + 3)
        };
        let from_lift = grid.walking_distances(landing(self));
        let shelter = known
            .iter()
            .copied()
            .filter(|tile| !grid.is_dead_end(*tile))
            .filter_map(|tile| ahead(tile).map(|steps| (tile, steps)))
            .max_by_key(|(tile, steps)| {
                let away = grid
                    .distance_in(&from_lift, *tile)
                    .unwrap_or(0)
                    .min(HEED_TILES);
                let score = i64::from(monster_gap(*tile).min(HEED_TILES)) + i64::from(away) * 2
                    - i64::from(*steps) / 2;
                (!exposed.contains(tile), score)
            })
            .map(|(tile, _)| tile);
        let next = match shelter {
            Some(tile) => grid.next_step_through(here, tile, open),
            None => self.retreat(&exposed),
        };
        match next {
            Some(next) if next != here => {
                let urgent = self.hunted() || self.gap(here) <= ALARM_TILES;
                if self.run != urgent {
                    self.set_run(urgent);
                }
                self.step_to(next);
            }
            _ => self.stand_by(),
        }
    }

    fn safe_step(&self, from: Tile, to: Tile, clearance: u32, seen: &[Tile]) -> Option<Tile> {
        let grid = self.grid();
        let gaps = self.gaps();
        let safe =
            |tile: Tile| self.knows(tile) && !seen.contains(&tile) && gaps.to(tile) >= clearance;
        grid.next_step_through(from, to, |tile| tile == from || safe(tile))
            .filter(|next| safe(*next))
    }

    fn retreat(&self, exposed: &[Tile]) -> Option<Tile> {
        let grid = self.grid();
        let here = self.tile();
        let gaps = self.gaps();
        here.neighbours()
            .into_iter()
            .filter(|t| !grid.blocks_walking(*t) && gaps.to(*t) > gaps.to(here))
            .max_by_key(|t| (!exposed.contains(t), gaps.to(*t)))
    }

    pub(super) fn walk_to(&self, to: Tile) -> Option<u32> {
        let grid = self.grid();
        let here = self.tile();
        let distances = grid.walking_distances_through(to, |tile| tile == here || self.knows(tile));
        grid.distance_in(&distances, here)
    }

    pub(super) fn go(&mut self, to: Tile) {
        while self.playing() && self.tile() != to {
            if self.walk_to(to).is_none() {
                self.stand_by();
                return;
            }
            self.tend_lamp();
            self.advance_one(to);
        }
        self.halt();
    }

    pub fn nearest_can(&self) -> Option<Tile> {
        let mine = self.mine();
        let grid = ground(mine);
        mine.world()
            .query::<FuelCan>()
            .into_iter()
            .map(|(entity, _)| {
                let at = mine.location(entity);
                grid.tile_at(at.x, at.y)
            })
            .filter(|tile| self.knows(*tile))
            .filter_map(|tile| self.walk_to(tile).map(|steps| (steps, tile)))
            .min()
            .map(|(_, tile)| tile)
    }

    pub fn beside_the_generator(&self) -> Option<Tile> {
        let grid = self.grid();
        engine(grid)
            .neighbours()
            .into_iter()
            .filter(|tile| !grid.blocks_walking(*tile) && self.knows(*tile))
            .filter_map(|tile| self.walk_to(tile).map(|steps| (steps, tile)))
            .min()
            .map(|(_, tile)| tile)
    }

    pub(super) fn hide(&mut self) {
        let lift = landing(self);
        let watched = |bot: &Bot| match bot.nerve {
            Nerve::Hurried => false,
            _ => bot.gap(lift) <= LEAVE_TILES,
        };
        while self.playing() && (self.coming() || watched(self)) {
            if self.can_dash() {
                self.dash();
                return;
            }
            self.flee();
        }
        if self.run {
            self.set_run(false);
        }
        self.halt();
    }

    fn way_to_the_cage(&self) -> Option<Vec<Tile>> {
        let mut way = self.known_way(landing(self))?;
        way.push(super::cage(self));
        Some(way)
    }

    fn known_way(&self, to: Tile) -> Option<Vec<Tile>> {
        let grid = self.grid();
        let here = self.tile();
        let distances = grid.walking_distances_through(to, |tile| tile == here || self.knows(tile));
        let mut left = grid.distance_in(&distances, here)?;
        let mut tile = here;
        let mut way = Vec::new();
        while left > 0 {
            left -= 1;
            tile = tile
                .neighbours()
                .into_iter()
                .find(|next| grid.distance_in(&distances, *next) == Some(left))?;
            way.push(tile);
        }
        Some(way)
    }

    fn outruns_it(&self, way: &[Tile]) -> bool {
        let gaps = self.gaps();
        (1..).zip(way).all(|(steps, tile)| {
            let reach = match gaps.to(*tile) {
                u32::MAX => gaps.to(landing(self)),
                gap => gap,
            };
            u64::from(reach) * u64::from(HUNT_TICKS_PER_TILE)
                > u64::from((steps + 1) * RUN_TICKS_PER_TILE)
        })
    }

    pub(super) fn can_dash(&self) -> bool {
        self.cage_is_here()
            && self.nerve != Nerve::Careless
            && self
                .way_to_the_cage()
                .is_some_and(|way| self.outruns_it(&way))
    }

    fn step_ahead_of_it(&mut self, to: Tile) -> bool {
        let next = self
            .known_way(to)
            .filter(|way| self.outruns_it(way))
            .and_then(|way| way.first().copied());
        let Some(next) = next else {
            return false;
        };
        if !self.run {
            self.set_run(true);
        }
        self.step_to(next);
        true
    }

    pub(super) fn dash(&mut self) {
        self.set_run(true);
        for next in self.way_to_the_cage().unwrap_or_default() {
            if self.playing() {
                self.step_to(next);
            }
        }
    }
}
