use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use super::Mine;
use crate::component::{Brace, Crank, Hoist, Outcome, Player, Timeline};
use crate::grid::LANDED_CAGE;
use crate::movement::{self, STATION_TUNING};
use crate::power::{self, Action, CRANK_TUNING, HOIST_TUNING};
use crate::sounds;
use tickora_play::Stance;

pub const BELL_LOUDNESS: Fx = Fx::from_raw(3 << 31);
pub const CRANK_LOUDNESS: Fx = Fx::from_raw(5 << 30);

impl Mine {
    pub fn hoist(&self) -> &Hoist {
        self.get(self.lift)
    }

    pub fn with_cage_after(mut self, travelled: u32) -> Self {
        let last = HOIST_TUNING.strokes.last().map_or(0, |(at, _)| at + 1);
        *self.edit(self.lift) = Hoist {
            called: true,
            signal: Timeline { clock: last },
            travelled,
        };
        if self.cage_is_here() {
            let tile = self.lift_tile();
            self.grid
                .set_cell(tile, LANDED_CAGE)
                .expect("the legend has a landed cage");
        }
        self.refresh_hunting_ground();
        self
    }

    pub fn cage_is_coming(&self) -> bool {
        self.shaft_in_use() && !self.cage_is_here()
    }

    pub(super) fn shaft_in_use(&self) -> bool {
        self.hoist().called || self.hoist().has_moved()
    }

    pub fn crank(&self) -> &Crank {
        self.get(self.lift)
    }

    pub fn at_the_crank(&self) -> bool {
        self.action() == Some(Action::Crank) || self.keeps_to_the_crank()
    }

    fn keeps_to_the_crank(&self) -> bool {
        self.brace().is_engaged()
            && self.outcome() == Outcome::Playing
            && self.by_the_lift()
            && !self.lamps_powered()
            && !self.cage_is_here()
    }

    pub fn cage_is_here(&self) -> bool {
        self.hoist().has_arrived(&HOIST_TUNING)
    }

    pub fn cage_fraction(&self) -> (u32, u32) {
        (self.hoist().travelled, HOIST_TUNING.travel_ticks)
    }

    pub fn by_the_lift(&self) -> bool {
        power::by_lift(&self.grid, self.location(self.player))
    }

    pub(super) fn ring_for_the_cage(&mut self) {
        if self.edit::<Hoist>(self.lift).call() {
            self.keep_the_shaft_clear();
        }
    }

    fn keep_the_shaft_clear(&mut self) {
        self.refresh_hunting_ground();
        let shaft = self.lift_tile();
        self.move_monster_off(shaft);
    }

    pub(super) fn turn_the_crank(&mut self) {
        let turning = self.brace().has_hold(&STATION_TUNING) && self.at_the_crank();
        let report = self.edit::<Crank>(self.lift).step(&CRANK_TUNING, turning);
        if report.clank {
            self.play(sounds::CRANK, self.location(self.lift));
            self.make_noise(self.near_side_of(self.lift_tile()), CRANK_LOUDNESS);
        }
        if report.pull == 0 {
            return;
        }
        let was_still = !self.shaft_in_use();
        let hauled = self
            .edit::<Hoist>(self.lift)
            .haul(&HOIST_TUNING, report.pull);
        if was_still {
            self.keep_the_shaft_clear();
        }
        if hauled.arrived {
            self.land_the_cage();
        }
    }

    pub fn brace(&self) -> &Brace {
        self.get(self.player)
    }

    pub fn crank_station(&self) -> Option<Stance> {
        power::crank_station(&self.grid)
    }

    pub(super) fn take_up_the_crank(&mut self, before: Stance) -> bool {
        if !(self.works_with_both_hands() && self.at_the_crank()) {
            self.edit::<Brace>(self.player).let_go();
            return false;
        }
        self.drop_the_prop();
        let mut player: Player = *self.get(self.player);
        let wanted = movement::stance(&player, before.at);
        let station = self.crank_station().unwrap_or(wanted);
        let mut brace = *self.brace();
        let to = brace.take_up(&STATION_TUNING, &self.grid, before, wanted, station);
        let stride = movement::take_stance(&mut player, before.at, to);
        *self.edit(self.player) = brace;
        self.arrive(player, stride);
        true
    }

    pub(super) fn works_with_both_hands(&self) -> bool {
        let player: &Player = self.get(self.player);
        player.holding && !player.winding && player.standing()
    }

    fn land_the_cage(&mut self) {
        let tile = self.lift_tile();
        self.grid
            .set_cell(tile, LANDED_CAGE)
            .expect("the legend has a landed cage");
        self.refresh_hunting_ground();
        self.play(sounds::CAGE_LANDS, self.location(self.lift));
    }

    pub(super) fn run_hoist(&mut self) {
        let powered = self.lamps_powered();
        let mut hoist = *self.hoist();
        let report = hoist.step(&HOIST_TUNING, powered);
        let moving = powered && hoist.is_travelling(&HOIST_TUNING);
        *self.edit(self.lift) = hoist;
        let shaft = self.location(self.lift);
        if report.stroke {
            self.play(sounds::BELL, shaft);
            self.make_noise(self.near_side_of(self.lift_tile()), BELL_LOUDNESS);
        }
        let running = self.is_looping(self.lift);
        if moving && !running {
            self.start_loop(self.lift, sounds::WINCH_LOOP);
        } else if !moving && running {
            self.stop_loop(self.lift);
        }
        if report.arrived {
            self.land_the_cage();
        }
    }

    pub(super) fn ride_the_lift(&mut self) {
        let at: Location = self.location(self.player);
        let aboard = self.grid.tile_at(at.x, at.y) == self.lift_tile();
        if aboard && self.cage_is_here() {
            self.edit::<Player>(self.player).outcome = Outcome::Escaped;
            self.play(sounds::ESCAPED, at);
        }
    }
}
