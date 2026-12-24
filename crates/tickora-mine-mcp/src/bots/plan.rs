use tickora_core::rng::Rng;
use tickora_mine::Tile;
use tickora_mine::power::{self, Action};

use super::{Bot, Command, Nerve, Tool, cage, engine, landing};

const BELL_TICKS: u32 = 121;
const WALK_TICKS_PER_TILE: u32 = 75;
const RUN_TICKS_PER_TILE: u32 = 40;
const WATCH_TICKS: u64 = 60;
const CRANK_LOOK_TICKS: u64 = 10;
const WHIM_TILES: u32 = 8;
const WHIM_STREAM: u64 = 0x7768_696d_0000_0000;

impl Bot {
    pub(super) fn cage_is_here(&self) -> bool {
        self.mine().cage_is_here()
            && self
                .senses
                .as_ref()
                .is_none_or(|senses| senses.cage_landed())
    }

    fn fuel_in_the_tank(&self) -> u32 {
        match &self.senses {
            Some(senses) => senses.fuel_guess(),
            None => self.generator().fuel,
        }
    }

    fn fetch(&mut self, cans: u32) {
        while self.playing() && self.player().cans < cans {
            let Some(can) = self.nearest_can() else {
                return;
            };
            self.go(can);
            if self.playing() && self.tile() == can {
                self.use_it();
            }
        }
    }

    fn feed(&mut self) {
        let Some(engine) = self.beside_the_generator() else {
            self.explore();
            return;
        };
        if self.dig_if_shorter(Bot::steps_to_the_engine) {
            return;
        }
        self.go(engine);
        while self.playing() && self.mine().prompt() == Some(Action::Pour.prompt()) {
            self.use_it();
        }
        if self.playing() && !self.mine().lamps_powered() && self.generator().fuel > 0 {
            self.use_it();
        }
    }

    fn ride(&mut self) {
        self.by_the_chalk = true;
        self.wait_for_the_cage();
        self.by_the_chalk = false;
    }

    fn wait_for_the_cage(&mut self) {
        let to = landing(self);
        if self.can_dash() {
            self.dash();
            return;
        }
        self.go(to);
        while self.playing() && (self.mine().lamps_powered() || self.cage_is_here()) {
            if self.nerve != Nerve::Careless && self.coming() {
                self.hide();
                return;
            }
            if self.tile() != to {
                return;
            }
            if self.mine().cage_is_here() {
                self.step_to(cage(self));
                continue;
            }
            if !self.mine().hoist().called {
                self.use_it();
            }
            if self.nerve != Nerve::Careful {
                self.tend_lamp();
            }
            self.wait(10);
        }
    }

    pub(super) fn leads_on(&self, tile: Tile) -> bool {
        self.senses.is_some()
            && tile
                .neighbours()
                .into_iter()
                .any(|next| !self.grid().blocks_walking(next) && !self.knows(next))
    }

    fn frontier(&self) -> Option<Tile> {
        self.senses.as_ref()?;
        let grid = self.grid();
        let here = self.tile();
        let from_here = grid.walking_distances_through(here, |tile| self.knows(tile));
        let heard = self
            .senses
            .as_ref()
            .is_some_and(|senses| senses.engine_found());
        let goal = (heard && self.player().cans > 0).then(|| engine(grid));
        grid.tiles()
            .filter(|tile| self.leads_on(*tile))
            .filter_map(|tile| {
                let steps = grid.distance_in(&from_here, tile)?;
                let beyond = goal.map_or(0, |goal| {
                    2 * (goal.row.abs_diff(tile.row) + goal.column.abs_diff(tile.column))
                });
                Some((steps + beyond + self.whim(tile), tile))
            })
            .min()
            .map(|(_, tile)| tile)
    }

    fn whim(&self, tile: Tile) -> u32 {
        let place = (i64::from(tile.row) * 1_000 + i64::from(tile.column)) as u64;
        Rng::new(self.seed, WHIM_STREAM + place).below(WHIM_TILES)
    }

    fn explore(&mut self) {
        match self.frontier() {
            Some(tile) if tile != self.tile() => {
                self.tend_lamp();
                self.advance_one(tile);
            }
            Some(_) => {
                self.tend_lamp();
                self.stand_by();
            }
            None => self.linger(),
        }
    }

    fn linger(&mut self) {
        self.by_the_chalk = true;
        let lift = landing(self);
        if self.coming() {
            self.flee();
        } else if self.tile() == lift {
            self.halt();
            self.wait(WATCH_TICKS);
        } else {
            self.tend_lamp();
            self.advance_one(lift);
        }
        self.by_the_chalk = false;
    }

    fn may_crank(&self) -> bool {
        !self.forbidden.contains(&Tool::Crank)
    }

    fn crank(&mut self) {
        if self.tile() != landing(self) {
            self.linger();
            return;
        }
        self.halt();
        if self.nerve == Nerve::Careful {
            self.lamp(false);
        }
        self.press(Command::Hold(true));
        while self.playing()
            && self.mine().at_the_crank()
            && (self.nerve == Nerve::Careless || !self.too_near_to_crank())
        {
            self.wait(CRANK_LOOK_TICKS);
        }
        self.press(Command::Hold(false));
        if self.playing() && !self.cage_is_here() {
            self.hide();
        }
    }

    fn fuel_wanted(&self) -> u32 {
        let (done, needed) = self.mine().cage_fraction();
        let ringing = if self.mine().hoist().called {
            0
        } else {
            BELL_TICKS
        };
        let walk = self
            .grid()
            .path(self.tile(), landing(self))
            .map_or(0, |path| path.len() as u32);
        let pace = if self.nerve == Nerve::Careful {
            WALK_TICKS_PER_TILE
        } else {
            RUN_TICKS_PER_TILE
        };
        needed - done + ringing + (walk + 1) * pace
    }

    pub fn waste_the_fuel(&mut self) {
        self.waste_what_is_in_reach();
        self.break_every_wall();
        self.waste_what_is_in_reach();
    }

    fn waste_what_is_in_reach(&mut self) {
        while self.playing() && !self.out_of_fuel() {
            self.decide(Bot::waste_some_fuel);
        }
    }

    fn out_of_fuel(&self) -> bool {
        self.generator().fuel == 0 && self.player().cans == 0 && self.nearest_can().is_none()
    }

    fn waste_some_fuel(&mut self) {
        if self.player().cans > 0 {
            self.feed();
        } else if self.generator().fuel <= power::START_FUEL && self.nearest_can().is_some() {
            self.fetch(1);
        } else {
            self.keep_away();
        }
    }

    fn decide(&mut self, choice: impl Fn(&mut Bot)) {
        let before = self.tick();
        choice(self);
        if self.tick() == before {
            self.stand_by();
        }
    }

    fn keep_away(&mut self) {
        if self.coming() {
            self.flee();
        } else {
            self.stand_by();
        }
    }

    pub fn escape(&mut self) {
        while self.playing() {
            self.decide(Bot::work_towards_the_cage);
        }
        self.halt();
    }

    fn note_the_chances(&mut self) {
        let chances: [(&'static str, fn(&Bot) -> bool); 3] = [
            ("could dig", Bot::can_dig),
            ("could prop a roof", Bot::can_shore),
            ("could take coal", Bot::knows_a_pile),
        ];
        for (name, has) in chances {
            if !self.tally.has(name) && has(self) {
                self.tally.mark(name);
            }
        }
    }

    fn work_towards_the_cage(&mut self) {
        if self.cage_is_here() {
            self.ride();
            return;
        }
        self.note_the_chances();
        if self.dig_on_trial() || self.shore_on_trial() {
            return;
        }
        if self.take_coal_close_by() || self.pick_up_what_is_close() || self.prop_a_roof_close_by()
        {
            return;
        }
        let wanted = self.fuel_wanted();
        let tank = self.fuel_in_the_tank();
        let cans = self.player().cans;
        let held = tank + cans * power::CAN_FUEL;
        if held < wanted {
            if self.dig_if_shorter(Bot::steps_for_fuel) {
                return;
            }
            if self.nearest_can().is_some() {
                let short = (wanted - held).div_ceil(power::CAN_FUEL);
                self.fetch(cans + short.min(2));
                return;
            }
            if self.frontier().is_some() && !self.forbidden.contains(&Tool::Cans) {
                self.explore();
                return;
            }
        }
        let powered = self.mine().lamps_powered();
        if !powered && self.generator().fuel == 0 && cans == 0 {
            if self.may_crank() {
                self.crank();
            } else {
                self.linger();
            }
        } else if cans > 0 && tank <= power::MAX_FUEL - power::CAN_FUEL || !powered {
            self.feed();
        } else {
            self.ride();
        }
    }
}
