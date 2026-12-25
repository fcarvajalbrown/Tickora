use std::collections::BTreeSet;

use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::noise::{self, Location, Noise};
use tickora_core::rng::Rng;
pub use tickora_play::stalker::advance;
use tickora_play::{Heard, Report, Senses, Stalker, StalkerTuning, Temper, stalker};

use crate::component::Monster;
use crate::grid::{Grid, Tile};

pub const PATROL_CM_PER_TICK: i32 = 3;
pub const PROWL_CM_PER_TICK: i32 = 4;
pub const INVESTIGATE_CM_PER_TICK: i32 = 5;
pub const HUNT_CM_PER_TICK: i32 = 5;
pub const STRIDE_CM: i32 = 150;
pub const CATCH_CM: i32 = 110;
pub const SIGHT_LIT_CM: i32 = 1_500;
pub const SIGHT_DARK_CM: i32 = 240;
pub const HEARING_CM: i32 = 2_400;
pub const SEARCH_TICKS: u32 = 180;
pub const TURN_TICKS: u32 = 45;
pub const WAIT_LIT_TICKS: u32 = 120;
pub const WAIT_DARK_TICKS: u32 = 30;
pub const SEARCH_DARK_TICKS: u32 = 90;
pub const PROWL_PICKS: u32 = 2;
pub const HUM_PICKS: u32 = 3;
pub const LOUD: Fx = Fx::from_raw(3_221_225_472);

pub const TUNING: StalkerTuning = StalkerTuning {
    shy: Temper {
        patrol_cm_per_tick: Fx::from_int(PATROL_CM_PER_TICK),
        wait_ticks: WAIT_LIT_TICKS,
        search_ticks: SEARCH_TICKS,
    },
    bold: Temper {
        patrol_cm_per_tick: Fx::from_int(PROWL_CM_PER_TICK),
        wait_ticks: WAIT_DARK_TICKS,
        search_ticks: SEARCH_DARK_TICKS,
    },
    investigate_cm_per_tick: Fx::from_int(INVESTIGATE_CM_PER_TICK),
    hunt_cm_per_tick: Fx::from_int(HUNT_CM_PER_TICK),
    stride_cm: STRIDE_CM,
    catch_cm: CATCH_CM,
    sight_lit_cm: SIGHT_LIT_CM,
    sight_dark_cm: SIGHT_DARK_CM,
    sight_cosine_squared: (1, 4),
    loud: LOUD,
    turn_ticks: TURN_TICKS,
    prowl_picks: PROWL_PICKS,
    drone_picks: HUM_PICKS,
};

#[derive(Clone, Copy, Debug)]
pub struct Quarry {
    pub entity: Entity,
    pub at: Location,
    pub lit: bool,
}

impl Quarry {
    fn sensed(self) -> stalker::Quarry {
        stalker::Quarry {
            at: self.at,
            lit: self.lit,
        }
    }
}

impl From<Stalker> for Monster {
    fn from(stalker: Stalker) -> Monster {
        Monster {
            mode: stalker.mode,
            target: stalker.target,
            facing: stalker.facing,
            timer: stalker.timer,
            stride: stalker.stride,
            sees_player: stalker.sees_quarry,
            drawn: stalker.drawn,
        }
    }
}

impl From<Monster> for Stalker {
    fn from(monster: Monster) -> Stalker {
        Stalker {
            mode: monster.mode,
            target: monster.target,
            facing: monster.facing,
            timer: monster.timer,
            stride: monster.stride,
            sees_quarry: monster.sees_player,
            drawn: monster.drawn,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Power<'a> {
    pub lamplight: &'a BTreeSet<Tile>,
    pub hum: Noise,
}

pub fn step(
    world: &mut World,
    grid: &Grid,
    tick: u64,
    rng: &mut Rng,
    entity: Entity,
    quarry: Quarry,
    power: Option<Power>,
) -> Report {
    noise::hear(world, tick);
    let senses = Senses {
        quarry: quarry.sensed(),
        heard: Heard::this_tick(world, entity, tick, quarry.entity),
        shunned_light: power.map(|power| power.lamplight),
        drone: power.and_then(|power| stalker::hears_drone(world, entity, power.hum)),
    };
    let from = *world
        .get::<Location>(entity)
        .expect("the monster stands somewhere");
    let monster = world
        .get_mut::<Monster>(entity)
        .expect("the monster entity has its component");
    let mut stalker = Stalker::from(*monster);
    let report = stalker.step(&TUNING, grid, from, senses, rng);
    *monster = stalker.into();
    *world
        .get_mut::<Location>(entity)
        .expect("the monster stands somewhere") = report.to;
    report
}

pub fn sees(grid: &Grid, monster: &Monster, from: Location, quarry: Quarry) -> bool {
    stalker::sees(grid, &TUNING, monster.facing, from, quarry.sensed())
}
