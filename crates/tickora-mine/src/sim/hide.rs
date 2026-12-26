use std::collections::BTreeSet;

use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;

use super::{Mine, place, put};
use crate::component::{Hide, Lamp, Mode, Monster, Player};
use crate::grid::{Grid, Tile};
use crate::hands::LAMP_EASE_TICKS;
use crate::hide::{CALM_TICKS, Cue, Felt, draw_places, perch};
use crate::monster::Calm;
use crate::sounds;

pub const SCREAM_LOUDNESS: Fx = Fx::from_raw(11 << 29);
const STREAM: u64 = 0x6869_6465;

pub(super) fn stand_by(
    world: &mut World,
    grid: &Grid,
    lamplight: &BTreeSet<Tile>,
    audio_rng: &Rng,
) -> Entity {
    let mut rng = Rng::new(audio_rng.raw_parts().0, STREAM);
    let hide = place(world, Location::default());
    let places = draw_places(grid, lamplight, &mut rng);
    put(world, hide, Hide::with_places(places));
    hide
}

impl Mine {
    pub fn hide(&self) -> &Hide {
        self.get(self.hide)
    }

    pub fn hide_entity(&self) -> Entity {
        self.hide
    }

    pub fn hide_location(&self) -> Location {
        self.location(self.hide)
    }

    pub fn with_the_hide_at(mut self, tile: Tile) -> Self {
        *self.edit::<Location>(self.hide) = perch(&self.grid, tile);
        *self.edit::<Hide>(self.hide) = Hide::hanging_at(tile);
        self
    }

    pub fn with_the_can_taken(mut self) -> Self {
        self.edit::<Hide>(self.hide).the_can_is_taken();
        self
    }

    pub fn without_the_hide(mut self) -> Self {
        *self.edit::<Hide>(self.hide) = Hide::with_places(Vec::new());
        self
    }

    pub(super) fn calm(&self) -> Calm {
        match self.hide().calm {
            0 => Calm::No,
            CALM_TICKS => Calm::Begins,
            _ => Calm::Lasts,
        }
    }

    pub(super) fn startle(&mut self) {
        let player: &Player = self.get(self.player);
        let felt = Felt {
            player: self.location(self.player),
            yaw: player.yaw,
            lantern: player.standing().then(|| self.lantern()),
            below: player.descended && !self.on_surface(),
            hunter: self.location(self.monster),
            hunting: self.get::<Monster>(self.monster).mode == Mode::Hunt,
        };
        let mut hide = self.hide().clone();
        let mut at = self.hide_location();
        let cue = hide.step(&self.hunting_ground, &mut at, felt);
        *self.edit(self.hide) = hide;
        *self.edit(self.hide) = at;
        match cue {
            Some(Cue::Taps | Cue::Shies) => self.quiet_cue(sounds::HIDE_TAP, at),
            Some(Cue::LetsGo | Cue::Flaps) => self.quiet_cue(sounds::HIDE_FLAP, at),
            Some(Cue::Screams) => {
                self.play(sounds::HIDE_SCREAM, at);
                self.make_noise(at, SCREAM_LOUDNESS);
            }
            Some(Cue::PutsTheLightOut) => {
                self.quiet_cue(sounds::HIDE_FLAP, at);
                self.put_the_lantern_out();
            }
            None => {}
        }
    }

    fn put_the_lantern_out(&mut self) {
        let shining = self.lamp_shining();
        let lamp: &mut Lamp = self.edit(self.player);
        if !lamp.on {
            return;
        }
        lamp.on = false;
        lamp.ticks_on = 0;
        lamp.easing = LAMP_EASE_TICKS - lamp.easing;
        if shining {
            self.stop_loop(self.player);
        }
        self.play(sounds::LAMP_CLICK, self.location(self.player));
    }
}
