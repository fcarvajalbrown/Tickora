use tickora_audio::TakeHistory;
use tickora_audio::component::{self as audio, PlaySound, SoundEmitter};
use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;

use super::{Mine, SETTLE_WARNING_TICKS, grounded, place, put};
use crate::component::{Generator, Mode, Monster, Outcome, Player};
use crate::grid::{DRAUGHTS, Grid, SURFACE_CM, Tile, WET_TILES};
use crate::occlusion::Rock;
use crate::power::MAX_FUEL;
use crate::{movement, sounds};

const STREAM: u64 = 0x0073_6361_7065;
const BED_STREAM: u64 = 0x0064_7269_7073;
const DRIP_MIN_TICKS: u32 = 70;
const DRIP_SPREAD_TICKS: u32 = 170;
const DRIP_REACH_CM: i32 = 1_000;
const DRIP_HEIGHT_CM: i32 = 60;
const DRAUGHT_HEIGHT_CM: i32 = 200;
const STOVE_HEIGHT_CM: i32 = 60;
const STOVE_OUT_TICKS: i64 = 900;

pub const AMBIENT_MIN_TICKS: u32 = 480;
pub const AMBIENT_MAX_TICKS: u32 = 1_500;
pub const AMBIENT_NEAR_CM: i32 = 500;
pub const AMBIENT_FAR_CM: i32 = 1_500;
pub const SPUTTER_FUEL_TICKS: u32 = 900;
pub const GROWL_COOLDOWN_TICKS: u32 = 480;
const HUNTED_TILES: u32 = 10;
const FEAR_MOST: u32 = 600;
const FEAR_HEARD: u32 = 100;
const UNAWARE_TILES: u32 = 4;
const WINDED_AFTER: u32 = 240;
const STRAIN_MOST: u32 = 900;
const HELD_BREATH_TICKS: u32 = 180;
const FADE_KEEPS: i64 = 61;
const FADE_OF: i64 = 64;

const AMBIENT: [(&str, i32); 5] = [
    (sounds::CREAK, 230),
    (sounds::PEBBLES, 30),
    (sounds::DRIP, 200),
    (sounds::FAR_THUD, 100),
    (sounds::ROCK_SCRAPE, 120),
];

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct Soundscape {
    on: bool,
    rng: Rng,
    takes: TakeHistory,
    tone: Entity,
    wind: Option<Entity>,
    depths: Option<Entity>,
    stove: Option<Entity>,
    bed_rng: Rng,
    drip_in: u32,
    ambient_in: u32,
    growl_in: u32,
    sputter_in: u32,
    fear: u32,
    heart_in: u32,
    strain: u32,
    breath_in: u32,
}

impl Soundscape {
    pub(super) fn new(world: &mut World, audio_rng: &Rng) -> Self {
        let mut rng = Rng::new(audio_rng.raw_parts().0, STREAM);
        let ambient_in = ambient_gap(&mut rng);
        Soundscape {
            on: true,
            rng,
            takes: TakeHistory::new(),
            tone: world.spawn(),
            wind: None,
            depths: None,
            stove: None,
            bed_rng: Rng::new(audio_rng.raw_parts().0, BED_STREAM),
            drip_in: DRIP_MIN_TICKS,
            ambient_in,
            growl_in: 0,
            sputter_in: 0,
            fear: 0,
            heart_in: 0,
            strain: 0,
            breath_in: 0,
        }
    }

    pub(super) fn is_on(&self) -> bool {
        self.on
    }

    pub(super) fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.on);
        let (state, increment) = self.rng.raw_parts();
        hasher.write_u64(state);
        hasher.write_u64(increment);
        self.takes.hash_into(hasher);
        hasher.write_u64(self.bed_rng.raw_parts().0);
        hasher.write_u32(self.drip_in);
        for count in [
            self.ambient_in,
            self.growl_in,
            self.sputter_in,
            self.fear,
            self.heart_in,
            self.strain,
            self.breath_in,
        ] {
            hasher.write_u32(count);
        }
    }
}

fn ambient_gap(rng: &mut Rng) -> u32 {
    AMBIENT_MIN_TICKS - 1 + rng.below(AMBIENT_MAX_TICKS - AMBIENT_MIN_TICKS + 1)
}

fn ambient_spots(grid: &Grid, from: Location, in_rock: bool) -> Vec<Tile> {
    let near = Fx::from_int(AMBIENT_NEAR_CM);
    let far = Fx::from_int(AMBIENT_FAR_CM);
    grid.tiles()
        .filter(|tile| {
            let distance = movement::distance(from, grid.centre(*tile));
            distance >= near && distance <= far
        })
        .filter(|tile| {
            if in_rock {
                grid.is_rock(*tile)
                    && tile
                        .neighbours()
                        .into_iter()
                        .any(|next| !grid.blocks_walking(next))
            } else {
                !grid.blocks_walking(*tile)
            }
        })
        .collect()
}

impl Mine {
    pub fn silence_soundscape(&mut self) {
        self.scape.on = false;
        self.stop_loop(self.scape.tone);
    }

    pub(super) fn soundscape(&mut self) {
        if !self.scape.on {
            return;
        }
        if self.outcome() != Outcome::Playing {
            self.fade_loops();
            return;
        }
        self.beds();
        self.drips();
        self.fuel_tone();
        self.sputter();
        self.ambience();
        self.body();
    }

    pub(super) fn dry_click(&mut self, at: Location) {
        if self.scape.on {
            self.cue(sounds::DRY_CLICK, at, Fx::ONE);
        }
    }

    pub(super) fn quiet_cue(&mut self, sound: &str, at: Location) {
        if self.scape.on {
            self.cue(sound, at, Fx::ONE);
        }
    }

    pub(super) fn monster_voice(&mut self, from: Mode, to: Mode) {
        if !self.scape.on {
            return;
        }
        self.scape.growl_in = self.scape.growl_in.saturating_sub(1);
        let mut at = self.location(self.monster);
        at.z = Fx::from_int(150);
        let drawn = to == Mode::Investigate && !matches!(from, Mode::Investigate | Mode::Hunt);
        if drawn && self.scape.growl_in == 0 {
            self.cue(sounds::MONSTER_GROWL, at, Fx::ONE);
            self.scape.growl_in = GROWL_COOLDOWN_TICKS;
        }
        if from == Mode::Search && to == Mode::Patrol {
            self.cue(sounds::MONSTER_EXHALE, at, Fx::ONE);
        }
        if (from == Mode::Hunt) != (to == Mode::Hunt) {
            let breathing = if to == Mode::Hunt {
                sounds::MONSTER_HUNT_LOOP
            } else {
                sounds::MONSTER_LOOP
            };
            let emitter = self.loop_of(breathing);
            put(&mut self.world, self.monster, emitter);
        }
    }

    pub(super) fn monster_is_pinned(&mut self, from: Mode) {
        self.monster_voice(from, Mode::Search);
        self.monster_says(sounds::MONSTER_EXHALE);
    }

    pub(super) fn monster_wakes(&mut self, was: Monster) {
        let now: Monster = *self.get(self.monster);
        if now.stirs() && !was.stirs() {
            self.monster_says(sounds::MONSTER_GROWL);
            self.monster_says(sounds::ROOF_GROAN);
            self.scape.growl_in = GROWL_COOLDOWN_TICKS;
        }
        if was.is_pinned() && !now.is_pinned() {
            self.monster_says(sounds::ROCK_SCRAPE);
        }
    }

    fn monster_says(&mut self, sound: &str) {
        let mut at = self.location(self.monster);
        at.z = Fx::from_int(150);
        self.quiet_cue(sound, at);
    }

    pub(super) fn monster_taps(&mut self) {
        let monster: &Monster = self.get(self.monster);
        if self.scape.on && monster.mode == Mode::Search && monster.listens() {
            let at = self.location(self.monster);
            self.cue(sounds::MONSTER_LISTEN, at, Fx::ONE);
        }
    }

    fn loop_of(&mut self, sound: &str) -> SoundEmitter {
        let bank = sounds::sound_bank();
        let sound = bank.id(sound).expect("the mine bank has its sounds");
        audio::emitter(bank, &mut self.scape.rng, sound).expect("the mine loops are single sources")
    }

    fn bed_of(&mut self, sound: &str) -> SoundEmitter {
        let bank = sounds::sound_bank();
        let sound = bank.id(sound).expect("the mine bank has its sounds");
        audio::emitter(bank, &mut self.scape.bed_rng, sound)
            .expect("the mine loops are single sources")
    }

    fn cue(&mut self, sound: &str, at: Location, gain: Fx) {
        let bank = sounds::sound_bank();
        let sound = bank.id(sound).expect("the mine bank has its sounds");
        let entity = audio::play(
            &mut self.world,
            bank,
            &mut self.scape.rng,
            &mut self.scape.takes,
            sound,
            at,
        )
        .expect("audio::register was called on this world");
        let play = self
            .world
            .get_mut::<PlaySound>(entity)
            .expect("play inserted it");
        play.gain *= gain;
    }

    fn fade_loops(&mut self) {
        let emitters: Vec<(Entity, SoundEmitter)> = self
            .world
            .query::<SoundEmitter>()
            .into_iter()
            .map(|(entity, emitter)| (entity, *emitter))
            .collect();
        for (entity, mut emitter) in emitters {
            emitter.gain = Fx::from_raw(emitter.gain.raw() / FADE_OF * FADE_KEEPS);
            if emitter.gain < Fx::from_ratio(1, 256) {
                self.stop_loop(entity);
            } else {
                put(&mut self.world, entity, emitter);
            }
        }
    }

    pub(super) fn fuel_tone(&mut self) {
        let generator: Generator = *self.get(self.generator);
        let tone = self.scape.tone;
        let descended = self.get::<Player>(self.player).descended;
        if !generator.running || !descended {
            self.stop_loop(tone);
            return;
        }
        let mut emitter = match self.world.get::<SoundEmitter>(tone) {
            Some(emitter) => *emitter,
            None => self.loop_of(sounds::FUEL_TONE),
        };
        emitter.pitch = Fx::from_ratio(3, 4)
            + Fx::from_ratio(i64::from(generator.fuel) * 5, i64::from(MAX_FUEL) * 4);
        put(&mut self.world, tone, emitter);
    }

    pub(super) fn lay_beds(&mut self) {
        let depths = self.world.spawn();
        self.start_loop(depths, sounds::MINE_LOOP);
        self.scape.depths = Some(depths);
        self.scape.wind = Some(self.world.spawn());
        for tile in DRAUGHTS.map(|(row, column)| Tile::new(row, column)) {
            if self.grid.way_down().is_some() && !self.grid.blocks_walking(tile) {
                let at = self.grid.centre(tile);
                self.lay_bed(sounds::DRAUGHT_LOOP, at, DRAUGHT_HEIGHT_CM);
            }
        }
        if let Some(at) = self.grid.stove() {
            self.scape.stove = Some(self.lay_bed(sounds::STOVE_LOOP, at, STOVE_HEIGHT_CM));
        }
        self.beds();
    }

    fn lay_bed(&mut self, sound: &str, spot: Location, height: i32) -> Entity {
        let mut at = grounded(&self.grid, spot);
        at.z += Fx::from_int(height);
        let entity = place(&mut self.world, at);
        let emitter = self.bed_of(sound);
        put(&mut self.world, entity, emitter);
        entity
    }

    fn beds(&mut self) {
        if self.grid.way_down().is_none() {
            return;
        }
        let height = self.location(self.player).z;
        let top = Fx::from_int(SURFACE_CM);
        let outside = (height / top).max(Fx::ZERO).min(Fx::ONE);
        let open = if self.grid.is_sealed() {
            Fx::from_ratio(1, 6)
        } else {
            Fx::ONE
        };
        let depth = Fx::ONE - outside * Fx::from_ratio(4, 5);
        self.blend(self.scape.wind, sounds::WIND_LOOP, outside * open);
        self.blend(self.scape.depths, sounds::MINE_LOOP, depth);
        let out = i64::from(self.waited()) - i64::from(SETTLE_WARNING_TICKS);
        let left = (STOVE_OUT_TICKS - out.max(0)).max(0);
        self.blend(
            self.scape.stove,
            sounds::STOVE_LOOP,
            Fx::from_ratio(left, STOVE_OUT_TICKS),
        );
    }

    fn blend(&mut self, bed: Option<Entity>, sound: &str, gain: Fx) {
        let Some(entity) = bed else {
            return;
        };
        if gain < Fx::from_ratio(1, 256) {
            self.stop_loop(entity);
            return;
        }
        let mut emitter = match self.world.get::<SoundEmitter>(entity) {
            Some(emitter) => *emitter,
            None => self.bed_of(sound),
        };
        emitter.gain = gain;
        put(&mut self.world, entity, emitter);
    }

    fn drips(&mut self) {
        if self.grid.way_down().is_none() {
            return;
        }
        if self.scape.drip_in > 0 {
            self.scape.drip_in -= 1;
            return;
        }
        self.scape.drip_in = DRIP_MIN_TICKS + self.scape.bed_rng.below(DRIP_SPREAD_TICKS);
        let from = self.location(self.player);
        let near: Vec<Location> = WET_TILES
            .map(|(row, column)| Tile::new(row, column))
            .into_iter()
            .filter(|tile| !self.grid.blocks_walking(*tile))
            .map(|tile| self.grid.centre(tile))
            .filter(|at| movement::distance(from, *at) <= Fx::from_int(DRIP_REACH_CM))
            .collect();
        if near.is_empty() {
            return;
        }
        let pick = self.scape.bed_rng.below(near.len() as u32) as usize;
        let mut at = near[pick];
        at.z = self.grid.floor_height(at.x, at.y) + Fx::from_int(DRIP_HEIGHT_CM);
        self.cue(sounds::DRIP, at, Fx::ONE);
    }

    pub(super) fn distant_growl(&mut self, at: Location) {
        if self.scape.on {
            self.cue(sounds::MONSTER_GROWL, at, Fx::ONE);
        }
    }

    fn sputter(&mut self) {
        let generator: Generator = *self.get(self.generator);
        if !generator.running || generator.fuel > SPUTTER_FUEL_TICKS {
            self.scape.sputter_in = 0;
        } else if self.scape.sputter_in == 0 {
            let at = self.location(self.generator);
            self.cue(sounds::SPUTTER, at, Fx::ONE);
            self.scape.sputter_in = 18 + generator.fuel / 20 + self.scape.rng.below(20);
        } else {
            self.scape.sputter_in -= 1;
        }
    }

    fn ambience(&mut self) {
        if self.scape.ambient_in > 0 {
            self.scape.ambient_in -= 1;
            return;
        }
        self.scape.ambient_in = ambient_gap(&mut self.scape.rng);
        let (sound, height) = AMBIENT[self.scape.rng.below(AMBIENT.len() as u32) as usize];
        if self.on_surface() && sound != sounds::CREAK {
            return;
        }
        let around = if self.on_surface() {
            &self.grid
        } else {
            &self.hunting_ground
        };
        let spots = ambient_spots(
            around,
            self.location(self.player),
            sound == sounds::ROCK_SCRAPE,
        );
        if spots.is_empty() {
            return;
        }
        let spot = spots[self.scape.rng.below(spots.len() as u32) as usize];
        let mut at = self.grid.centre(spot);
        at.z = self.grid.floor_height(at.x, at.y) + Fx::from_int(height);
        self.cue(sound, at, Fx::ONE);
    }

    fn body(&mut self) {
        let player: Player = *self.get(self.player);
        let monster: Monster = *self.get(self.monster);
        let at = self.location(self.player);
        let hunted = monster.mode == Mode::Hunt;
        let apart = (hunted || self.scape.breath_in == 0)
            .then(|| Rock::new(&self.grid).walking_tiles(at, self.location(self.monster)))
            .flatten();
        match apart {
            Some(tiles) if hunted && tiles <= HUNTED_TILES => {
                self.scape.fear = self.scape.fear.max(FEAR_MOST - tiles * 40);
            }
            _ => self.scape.fear = self.scape.fear.saturating_sub(1),
        }
        let fear = self.scape.fear;
        if fear >= FEAR_HEARD {
            let interval = 60 - fear * 34 / FEAR_MOST;
            if self.scape.heart_in == 0 {
                let loud = Fx::from_ratio(i64::from(FEAR_MOST + fear), i64::from(2 * FEAR_MOST));
                self.cue(sounds::HEARTBEAT, at, loud);
                self.scape.heart_in = interval;
            }
            self.scape.heart_in = self.scape.heart_in.min(interval);
        }
        self.scape.heart_in = self.scape.heart_in.saturating_sub(1);

        let running = player.sprinting() && (player.forward != 0 || player.right != 0);
        self.scape.strain = if running {
            (self.scape.strain + 2).min(STRAIN_MOST)
        } else {
            self.scape.strain.saturating_sub(1)
        };
        let strain = self.scape.strain;
        let held =
            !hunted && !monster.sees_player && apart.is_some_and(|tiles| tiles <= UNAWARE_TILES);
        if self.scape.breath_in == 0 && (held || hunted || strain >= WINDED_AFTER) {
            let (gain, interval) = if held {
                (Fx::from_ratio(1, 5), HELD_BREATH_TICKS)
            } else {
                let effort = strain.max(fear).min(FEAR_MOST);
                let gain = Fx::from_ratio(i64::from(FEAR_MOST + effort), i64::from(2 * FEAR_MOST));
                (gain, 150 - effort / 8)
            };
            self.cue(sounds::BREATH, at, gain);
            self.scape.breath_in = interval;
        }
        self.scape.breath_in = self.scape.breath_in.saturating_sub(1);
    }
}
