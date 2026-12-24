use std::collections::{BTreeSet, VecDeque};

use tickora_audio::component::PlaySound;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_mine::movement::distance;
use tickora_mine::{Grid, Mine, Mode, Monster, Player, Tile, power, sounds};

use super::{engine, ground};

pub const REACTION_TICKS: u64 = 30;
const MEMORY_TICKS: u64 = 480;
const ALARM_TICKS: u64 = 300;
const LOOK_EVERY_TICKS: u64 = 10;
const BREATHING_EVERY_TICKS: u64 = 60;
const LIT_VIEW_CM: i32 = 2_400;
const LAMP_VIEW_CM: i32 = 1_200;
const DARK_VIEW_CM: i32 = 450;
const HUM_CM: i32 = 2_000;
const BREATHING_CM: i32 = 900;
const SENSES_STREAM: u64 = 0x7365_6e73;
const MONSTER_SOUNDS: [(&str, i32, Mode); 4] = [
    (sounds::MONSTER_STEP, 1_200, Mode::Patrol),
    (sounds::MONSTER_GROWL, 2_400, Mode::Investigate),
    (sounds::MONSTER_ALERT, 3_600, Mode::Hunt),
    (sounds::MONSTER_EXHALE, 1_200, Mode::Search),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Threat {
    pub tile: Tile,
    pub mode: Mode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Percept {
    at: u64,
    tile: Tile,
    mode: Mode,
}

pub(super) struct Senses {
    known: BTreeSet<Tile>,
    pending: VecDeque<Percept>,
    last: Option<Percept>,
    alarm: Mode,
    alarmed_until: u64,
    engine_found: bool,
    cage_landed: bool,
    fuel_guess: u32,
    cans_before: u32,
    rng: Rng,
}

impl Senses {
    pub(super) fn new(seed: u64, mine: &Mine) -> Senses {
        let mut senses = Senses {
            known: BTreeSet::new(),
            pending: VecDeque::new(),
            last: None,
            alarm: Mode::Patrol,
            alarmed_until: 0,
            engine_found: false,
            cage_landed: false,
            fuel_guess: power::START_FUEL,
            cans_before: 0,
            rng: Rng::new(seed, SENSES_STREAM),
        };
        senses.look_around(mine);
        senses
    }

    pub(super) fn knows(&self, tile: Tile) -> bool {
        self.known.contains(&tile)
    }

    pub(super) fn engine_found(&self) -> bool {
        self.engine_found
    }

    pub(super) fn cage_landed(&self) -> bool {
        self.cage_landed
    }

    pub(super) fn fuel_guess(&self) -> u32 {
        self.fuel_guess
    }

    pub(super) fn threat(&self, now: u64) -> Option<Threat> {
        let last = self.last?;
        let alarmed = now < self.alarmed_until;
        let recent = now < last.at + MEMORY_TICKS;
        (alarmed || recent).then_some(Threat {
            tile: last.tile,
            mode: if alarmed { self.alarm } else { last.mode },
        })
    }

    pub(super) fn perceive(&mut self, tick: u64, mine: &Mine) {
        self.follow_the_fuel(mine);
        self.listen(tick, mine);
        if tick.is_multiple_of(LOOK_EVERY_TICKS) {
            self.look_around(mine);
            self.watch(tick, mine);
        }
        while let Some(percept) = self.pending.front().copied() {
            if percept.at + REACTION_TICKS > tick {
                return;
            }
            self.pending.pop_front();
            self.take_alarm(tick, percept.mode);
            self.last = Some(percept);
        }
    }

    fn take_alarm(&mut self, tick: u64, sign: Mode) {
        let alarmed = tick < self.alarmed_until;
        let hunted = alarmed && self.alarm == Mode::Hunt;
        match sign {
            Mode::Hunt => self.alarm = Mode::Hunt,
            Mode::Investigate if !hunted => self.alarm = Mode::Investigate,
            Mode::Investigate | Mode::Patrol if alarmed => {}
            _ => {
                self.alarmed_until = 0;
                return;
            }
        }
        self.alarmed_until = tick + ALARM_TICKS;
    }

    fn follow_the_fuel(&mut self, mine: &Mine) {
        let cans = mine.get::<Player>(mine.player()).cans;
        if cans < self.cans_before {
            self.fuel_guess += power::CAN_FUEL;
        }
        self.cans_before = cans;
        self.fuel_guess = if mine.lamps_powered() {
            self.fuel_guess.saturating_sub(1).max(1)
        } else {
            0
        };
    }

    fn listen(&mut self, tick: u64, mine: &Mine) {
        let bank = sounds::sound_bank();
        let ears = mine.location(mine.player());
        for (_, play) in mine.world().query::<PlaySound>() {
            let named = |name: &str| bank.id(name) == Some(play.sound);
            self.cage_landed |= named(sounds::CAGE_LANDS) && near(ears, play.location, 3_000);
            let sound = MONSTER_SOUNDS
                .iter()
                .find(|(name, reach, _)| named(name) && near(ears, play.location, *reach));
            if let Some((_, _, mode)) = sound {
                self.place_by_ear(tick, mine, *mode);
            }
        }
        let monster = mine.location(mine.monster());
        if tick.is_multiple_of(BREATHING_EVERY_TICKS) && near(ears, monster, BREATHING_CM) {
            self.place_by_ear(tick, mine, Mode::Patrol);
        }
        let hum = mine.location(mine.generator());
        self.engine_found |= mine.lamps_powered() && near(ears, hum, HUM_CM);
    }

    fn place_by_ear(&mut self, tick: u64, mine: &Mine, mode: Mode) {
        let grid = ground(mine);
        let at = mine.location(mine.monster());
        let mut tile = grid.tile_at(at.x, at.y);
        if !grid.line_clear(&mine.location(mine.player()), &at) {
            tile.row += self.rng.below(3) as i32 - 1;
            tile.column += self.rng.below(3) as i32 - 1;
        }
        self.pending.push_back(Percept {
            at: tick,
            tile,
            mode,
        });
    }

    fn watch(&mut self, tick: u64, mine: &Mine) {
        let grid = ground(mine);
        let (eye, at) = (mine.location(mine.player()), mine.location(mine.monster()));
        let yaw = mine.get::<Player>(mine.player()).yaw;
        if in_front(yaw, eye, at) && visible(mine, grid, eye, at) && grid.line_clear(&eye, &at) {
            let mode = match mine.get::<Monster>(mine.monster()).mode {
                Mode::Hunt => Mode::Hunt,
                _ => Mode::Patrol,
            };
            self.pending.push_back(Percept {
                at: tick,
                tile: grid.tile_at(at.x, at.y),
                mode,
            });
        }
    }

    fn look_around(&mut self, mine: &Mine) {
        let grid = ground(mine);
        let eye = mine.location(mine.player());
        self.known.insert(grid.tile_at(eye.x, eye.y));
        let sees = |tile: Tile| {
            let at = grid.centre(tile);
            visible(mine, grid, eye, at) && grid.line_clear(&eye, &at)
        };
        let new: Vec<Tile> = grid
            .tiles()
            .filter(|tile| !grid.blocks_walking(*tile) && !self.known.contains(tile))
            .filter(|tile| sees(*tile))
            .collect();
        self.known.extend(new);
        self.engine_found |= sees(engine(grid));
        self.cage_landed |= mine.cage_is_here() && near(eye, mine.location(mine.lift()), 600);
    }
}

fn visible(mine: &Mine, grid: &Grid, eye: Location, at: Location) -> bool {
    near(eye, at, DARK_VIEW_CM)
        || mine.lamp_shining() && near(eye, at, LAMP_VIEW_CM)
        || mine.lamps_powered() && near(eye, at, LIT_VIEW_CM) && power::is_lit(grid, &at)
}

fn near(a: Location, b: Location, reach_cm: i32) -> bool {
    distance(a, b) <= Fx::from_int(reach_cm)
}

fn in_front(yaw: i32, eye: Location, at: Location) -> bool {
    let (ahead, right) = match yaw.rem_euclid(36_000) {
        4_500..13_500 => (at.y - eye.y, at.x - eye.x),
        13_500..22_500 => (eye.x - at.x, at.y - eye.y),
        22_500..31_500 => (eye.y - at.y, at.x - eye.x),
        _ => (at.x - eye.x, at.y - eye.y),
    };
    ahead.raw() >= 0 && right.raw().unsigned_abs() <= ahead.raw().unsigned_abs()
}
