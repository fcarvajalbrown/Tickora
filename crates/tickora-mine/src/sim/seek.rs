use tickora_audio::component::SoundEmitter;
use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::{Location, Noise};
use tickora_core::rng::Rng;
use tickora_play::mover::pass_beside;
use tickora_play::seeker::{Act, Seeker};
use tickora_play::{Body, Director, Hoist, Mode, Order, Scene, Sound, senses};

use super::{Mine, put};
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
        hush: 0,
        away_for: trial::tune().stays_away_at_first,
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

    pub(super) fn hushes(&self) -> bool {
        const HEARD_WITHIN_CM: i32 = 1_500;
        trial::holds_its_breath()
            && self
                .knocking()
                .is_some_and(|knocking| matches!(knocking.seeker.act, Act::Knock | Act::Listen))
            && movement::distance(self.location(self.player), self.location(self.monster))
                <= Fx::from_int(HEARD_WITHIN_CM)
    }

    pub(super) fn hush_the_rest(&mut self) {
        const FALLS_BY: u32 = 5;
        const RISES_BY: u32 = 2;
        const DEEPEST: u32 = 100;
        const KEPT_PERCENT: i64 = 12;
        let hushes = self.hushes();
        let Some(knocking) = self.world.get_mut::<Knocking>(self.monster) else {
            return;
        };
        let before = knocking.hush;
        knocking.hush = if hushes {
            (before + FALLS_BY).min(DEEPEST)
        } else {
            before.saturating_sub(RISES_BY)
        };
        let hush = knocking.hush;
        if hush == 0 && before == 0 {
            return;
        }
        let gain = Fx::ONE - Fx::from_ratio(i64::from(hush) * (100 - KEPT_PERCENT), 10_000);
        let emitters: Vec<(Entity, SoundEmitter)> = self
            .world
            .query::<SoundEmitter>()
            .into_iter()
            .filter(|(entity, _)| *entity != self.monster)
            .map(|(entity, emitter)| (entity, SoundEmitter { gain, ..*emitter }))
            .collect();
        for (entity, emitter) in emitters {
            put(&mut self.world, entity, emitter);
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
        let felt = senses::feel(
            &trial::senses(seeker),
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
        if self.get::<Player>(self.player).standing() {
            knocking.away_for = knocking.away_for.saturating_sub(1);
        } else {
            knocking.away_for = 0;
        }
        let order = if knocking.away_for > 0 {
            farthest_from(ground, quarry).map(Order::Withdraw)
        } else {
            order
        };
        let stood = matches!(seeker.act, Act::Knock | Act::Listen);
        let mut did = seeker.step(&trial::seeker(), ground, from, felt, order);
        if trial::walks_round(seeker) && !body.lit {
            const HE_MOVES_CM: i32 = 6;
            let touch = trial::touch_cm(seeker) + HE_MOVES_CM;
            did.to = pass_beside(ground, from, did.to, quarry, touch);
        }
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
            if trial::knocks_by_distance() {
                self.play(sounds::MONSTER_KNOCK_NEAR, did.to);
                self.play(sounds::MONSTER_KNOCK_TOUCH, did.to);
            }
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

fn farthest_from(ground: &tickora_play::Grid, him: Location) -> Option<Tile> {
    let ways = ground.walking_distances(ground.tile_at(him.x, him.y));
    ground
        .tiles()
        .filter_map(|tile| Some((ground.distance_in(&ways, tile)?, tile)))
        .max()
        .map(|(_, tile)| tile)
}

fn percent(loudness: Fx) -> u32 {
    let one = Fx::ONE.raw();
    let scaled = (loudness.raw().saturating_mul(PERCENT) + one / 2) / one;
    u32::try_from(scaled.max(0)).unwrap_or(u32::MAX)
}
