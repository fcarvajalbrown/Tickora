use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use super::Mine;
use crate::component::{Hoist, Outcome, Player, Timeline};
use crate::grid::LANDED_CAGE;
use crate::power::{self, HOIST_TUNING};
use crate::sounds;

pub const BELL_LOUDNESS: Fx = Fx::from_raw(3 << 31);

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
        self.hoist().called && !self.cage_is_here()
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
            self.refresh_hunting_ground();
            let shaft = self.lift_tile();
            self.move_monster_off(shaft);
        }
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
            let tile = self.lift_tile();
            self.grid
                .set_cell(tile, LANDED_CAGE)
                .expect("the legend has a landed cage");
            self.refresh_hunting_ground();
            self.play(sounds::CAGE_LANDS, shaft);
        }
    }

    pub(super) fn ride_the_lift(&mut self) {
        let at: Location = self.location(self.player);
        let aboard = self.grid.tile_at(at.x, at.y) == self.lift_tile();
        if aboard && self.cage_is_here() && self.lamps_powered() {
            self.edit::<Player>(self.player).outcome = Outcome::Escaped;
            self.play(sounds::ESCAPED, at);
        }
    }
}
