use tickora_core::ecs::{Entity, World};
use tickora_core::noise::Location;
use tickora_core::rng::Rng;

use super::{Mine, place, put};
use crate::component::{Mode, Monster, Player};
use crate::passing::{Passing, Seen};
use crate::{power, sounds};

const STREAM: u64 = 0x6d61_7265;

pub(super) fn stand_by(world: &mut World, audio_rng: &Rng) -> Entity {
    let passing = place(world, Location::default());
    let rng = Rng::new(audio_rng.raw_parts().0, STREAM);
    put(world, passing, Passing::new(rng));
    passing
}

impl Mine {
    pub fn passing(&self) -> &Passing {
        self.get(self.passing)
    }

    pub fn passing_location(&self) -> Location {
        self.location(self.passing)
    }

    pub fn with_the_mare_due(mut self) -> Self {
        let due = self.passing().clone().due();
        *self.edit(self.passing) = due;
        self
    }

    pub(super) fn let_the_mare_pass(&mut self) {
        let player: &Player = self.get(self.player);
        let seen = Seen {
            player: self.location(self.player),
            yaw: player.yaw,
            below: player.descended && !self.on_surface(),
            lantern: self.lamp_shining(),
            lamps: self.lamps_powered(),
            hunter: self.location(self.monster),
            hunting: self.get::<Monster>(self.monster).mode == Mode::Hunt,
        };
        let mut passing = self.passing().clone();
        let mut at = self.passing_location();
        let grid = &self.hunting_ground;
        let lit = |at: Location| power::is_lit(grid, &at);
        let hooves = passing.step(grid, &mut at, self.hide(), seen, lit);
        *self.edit(self.passing) = passing;
        *self.edit(self.passing) = at;
        for _ in 0..hooves {
            self.quiet_cue(sounds::MARE_STEP, at);
        }
    }
}
