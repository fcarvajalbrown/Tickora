use tickora_core::fx::Fx;
use tickora_core::noise::{Location, Noise};
use tickora_core::rng::Rng;
use tickora_play::seeker::{Act, Seeker};
use tickora_play::{Body, Director, Hoist, Mode, Scene, Sound, senses};

use super::Mine;
use crate::component::{Monster, Outcome, Player};
use crate::grid::Tile;
use crate::trial::{self, Knocking};
use crate::{monster, movement, sounds};

const STREAM: u64 = 0x6b6e_6f63_6b73;
const PERCENT: i64 = 100;

pub(super) fn mind_at(tile: Tile, audio_rng: &Rng) -> Knocking {
    Knocking {
        seeker: Seeker::at(tile, Rng::new(audio_rng.raw_parts().0, STREAM)),
        creeping: false,
    }
}

impl Mine {
    pub fn knocking(&self) -> Option<&Knocking> {
        self.world.get::<Knocking>(self.monster)
    }

    pub fn creeps(&self) -> bool {
        self.knocking().is_some_and(|knocking| knocking.creeping)
    }

    pub(super) fn creep(&mut self, on: bool) {
        if let Some(knocking) = self.world.get_mut::<Knocking>(self.monster) {
            knocking.creeping = on;
        }
    }

    pub(super) fn step_loudness(&self, player: &Player) -> Fx {
        match (self.knocking(), player.sprinting()) {
            (Some(knocking), _) if knocking.creeping => trial::CREEP_LOUDNESS,
            (Some(_), true) => trial::RUN_LOUDNESS,
            (Some(_), false) => trial::WALK_LOUDNESS,
            (None, true) => super::RUN_LOUDNESS,
            (None, false) => super::WALK_LOUDNESS,
        }
    }

    pub(super) fn seek(&mut self, rng: &mut Rng) {
        let from = self.location(self.monster);
        let quarry = self.location(self.player);
        let body = Body {
            at: quarry,
            lit: self.player_lit() || self.lantern_is_on_the_monster(),
        };
        let sounds: Vec<Sound> = self
            .world
            .query::<Noise>()
            .into_iter()
            .map(|(_, noise)| Sound {
                at: noise.location,
                loudness: percent(noise.loudness),
            })
            .collect();
        let mut knocking = self
            .knocking()
            .expect("a mine with the knocking hunter has its mind")
            .clone();
        let seeker = &mut knocking.seeker;
        let ground: &tickora_play::Grid = &self.hunting_ground;
        let searching = seeker.searches() && seeker.mode() != Mode::Hunt;
        let felt = senses::feel(
            &trial::senses(searching),
            ground,
            from,
            seeker.ear(),
            body,
            &sounds,
            &mut seeker.dice,
        );
        let shaft = [self.lift_tile()];
        let in_view = self.shows_the_monster();
        let milestone = self.get::<Hoist>(self.lift).called || self.crank().turning;
        let ground: &tickora_play::Grid = &self.hunting_ground;
        let scene = Scene {
            hunter: ground.tile_at(from.x, from.y),
            quarry: ground.tile_at(quarry.x, quarry.y),
            hunting: seeker.mode() == Mode::Hunt,
            in_view,
            shy: false,
            milestone,
            clear: &shaft,
        };
        let order = self
            .world
            .get_mut::<Director>(self.monster)
            .expect("the monster has its director")
            .direct(&monster::DIRECTOR, &self.hunting_ground, scene, rng);
        let stood = matches!(seeker.act, Act::Knock | Act::Listen);
        let did = seeker.step(&trial::seeker(), ground, from, felt, order);
        let caught = seeker.catches(&trial::seeker(), ground, did.to, quarry);
        let shown = Monster {
            mode: seeker.mode(),
            target: seeker.target,
            facing: seeker.facing,
            timer: if seeker.listens() { seeker.ticks } else { 0 },
            stride: seeker.stride,
            sees_player: seeker.sure,
            drawn: false,
            hunter: self.get::<Monster>(self.monster).hunter,
        };
        self.edit::<Director>(self.monster)
            .learn(&monster::DIRECTOR, did.lesson);
        *self.edit::<Monster>(self.monster) = shown;
        *self.edit::<Knocking>(self.monster) = knocking;
        *self.edit::<Location>(self.monster) = did.to;
        if did.footfall {
            self.play(sounds::MONSTER_STEP, did.to);
        }
        if did.knocked {
            self.play(sounds::MONSTER_KNOCK, did.to);
        }
        if did.reared {
            self.play(sounds::MONSTER_REAR, did.to);
        }
        self.monster_voice(did.before, did.after);
        let stands = self
            .knocking()
            .is_some_and(|knocking| matches!(knocking.seeker.act, Act::Knock | Act::Listen));
        if trial::holds_its_breath() && self.scape.on && stood != stands {
            let breathes = self.is_looping(self.monster);
            if stands && breathes {
                self.stop_loop(self.monster);
            } else if !stands && !breathes {
                let breathing = match did.after {
                    Mode::Hunt => sounds::MONSTER_HUNT_LOOP,
                    _ => sounds::MONSTER_LOOP,
                };
                self.start_loop(self.monster, breathing);
            }
        }
        if caught {
            self.edit::<Player>(self.player).outcome = Outcome::Caught;
            self.play(sounds::CAUGHT, quarry);
        }
    }

    pub(super) fn walk_creeping(
        &self,
        player: &mut Player,
        from: Location,
    ) -> tickora_play::Stride {
        movement::walk_with(&trial::CREEPING, player, &self.grid, from)
    }
}

fn percent(loudness: Fx) -> u32 {
    let one = Fx::ONE.raw();
    let scaled = (loudness.raw().saturating_mul(PERCENT) + one / 2) / one;
    u32::try_from(scaled.max(0)).unwrap_or(u32::MAX)
}
