use std::collections::BTreeSet;

use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::noise::{self, Location, Noise};
use tickora_core::rng::Rng;
pub use tickora_play::stalker::advance;
use tickora_play::{
    Brief, Burden, Director, DirectorTuning, Heard, Hunter, HunterTuning, Mode, Pace, Report,
    Scene, Senses, StalkerTuning, Temper, stalker,
};

use crate::component::{Act, Monster};
use crate::grid::{Grid, Tile};

pub const PATROL_CM_PER_TICK: i32 = 3;
pub const PROWL_CM_PER_TICK: i32 = 4;
pub const INVESTIGATE_CM_PER_TICK: i32 = 5;
pub const HUNT_CM_PER_TICK: i32 = 5;
pub const STRIDE_CM: i32 = 160;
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
pub const NOTICE_TICKS: u32 = 30;
pub const STAY_TICKS: u32 = 1_800;
pub const CLEAR_TILES: u32 = 3;
pub const PINNED_TICKS: u32 = 360;
pub const STIRS_TICKS: u32 = 90;
pub const PINNED_REACH_CM: i32 = 60;
pub const BACKS_CM_PER_TICK: i32 = 4;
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

pub const HUNTER: HunterTuning = HunterTuning {
    body: TUNING,
    notice_full: NOTICE_TICKS,
    notice_near_cm: 500,
    notice_fades: 2,
    ear_hunts_cm: 0,
    search_spots: 3,
    comb_tiles: 6,
    listen_ticks: 90,
    sweep_spots: 2,
    lurk_ticks: 600,
    stay_tiles: 3,
    stay_ticks: STAY_TICKS,
    leave_tiles: 8,
    clear_tiles: CLEAR_TILES,
    burden: Burden {
        pinned_ticks: PINNED_TICKS,
        reach_cm: PINNED_REACH_CM,
        backs_cm_per_tick: Fx::from_int(BACKS_CM_PER_TICK),
    },
};

pub const CALM: HunterTuning = HunterTuning {
    body: StalkerTuning {
        sight_lit_cm: 0,
        sight_dark_cm: 0,
        ..TUNING
    },
    ..HUNTER
};

pub const DIRECTOR: DirectorTuning = DirectorTuning {
    menace_most: 2_000,
    hunted_per_tick: 3,
    felt_per_tick: 1,
    eased_per_tick: 1,
    felt_tiles: 5,
    relax_ticks: 1_800,
    away_tiles: 14,
    shy: Pace {
        quiet_ticks: 1_500,
        again_ticks: 900,
    },
    bold: Pace {
        quiet_ticks: 600,
        again_ticks: 450,
    },
    ring_tiles: (4, 9),
    area_tiles: 3,
    clear_tiles: CLEAR_TILES,
    shakes_to_comb: 1,
    shakes_to_turn_back: 2,
    turn_back_ticks: 600,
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

impl Monster {
    pub fn listens(&self) -> bool {
        let searches = matches!(self.mode, Mode::Search | Mode::Patrol);
        searches && self.timer > 0 && !self.hunter.is_burdened()
    }

    pub fn is_pinned(&self) -> bool {
        self.hunter.act == Act::Pinned
    }

    pub fn stirs(&self) -> bool {
        self.is_pinned() && self.timer <= STIRS_TICKS
    }
}

impl From<Hunter> for Monster {
    fn from(hunter: Hunter) -> Monster {
        Monster {
            mode: hunter.mode(),
            target: hunter.target,
            facing: hunter.facing,
            timer: hunter.timer,
            stride: hunter.stride,
            sees_player: hunter.sees_quarry,
            drawn: hunter.drawn,
            hunter,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Power<'a> {
    pub lamplight: &'a BTreeSet<Tile>,
    pub hum: Noise,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Calm {
    No,
    Begins,
    Lasts,
}

#[derive(Clone, Copy, Debug)]
pub struct Told<'a> {
    pub quarry: Quarry,
    pub power: Option<Power<'a>>,
    pub in_view: bool,
    pub milestone: bool,
    pub clear: &'a [Tile],
    pub calm: Calm,
}

pub fn step(
    world: &mut World,
    grid: &Grid,
    tick: u64,
    rng: &mut Rng,
    entity: Entity,
    told: Told,
) -> Report {
    let Told { quarry, power, .. } = told;
    noise::hear(world, tick);
    let senses = Senses {
        quarry: quarry.sensed(),
        heard: Heard::this_tick(world, entity, tick, quarry.entity)
            .filter(|_| told.calm == Calm::No),
        shunned_light: power.map(|power| power.lamplight),
        drone: power.and_then(|power| stalker::hears_drone(world, entity, power.hum)),
    };
    let from = *world
        .get::<Location>(entity)
        .expect("the monster stands somewhere");
    let mut hunter = world
        .get::<Monster>(entity)
        .expect("the monster entity has its component")
        .hunter;
    let director = world
        .get_mut::<Director>(entity)
        .expect("the monster has its director");
    let scene = Scene {
        hunter: grid.tile_at(from.x, from.y),
        quarry: grid.tile_at(quarry.at.x, quarry.at.y),
        hunting: hunter.mode() == Mode::Hunt,
        in_view: told.in_view,
        shy: power.is_some(),
        milestone: told.milestone,
        clear: told.clear,
    };
    if told.calm == Calm::Begins {
        director.call_off(&DIRECTOR, grid, scene, rng);
        hunter.target = scene.hunter;
        hunter.leaving = false;
        hunter.stayed = 0;
    }
    let tuning = if told.calm == Calm::No {
        &HUNTER
    } else {
        &CALM
    };
    let brief = Brief {
        order: director.direct(&DIRECTOR, grid, scene, rng),
        tricks: director.tricks,
        clear: told.clear,
    };
    let (report, lesson) = hunter.step(tuning, &**grid, from, senses, brief, rng);
    director.learn(&DIRECTOR, lesson);
    *world
        .get_mut::<Monster>(entity)
        .expect("the monster entity has its component") = hunter.into();
    *world
        .get_mut::<Location>(entity)
        .expect("the monster stands somewhere") = report.to;
    report
}

pub fn pin(world: &mut World, entity: Entity, under: Tile) {
    let mut hunter = world
        .get::<Monster>(entity)
        .expect("the monster entity has its component")
        .hunter;
    let lesson = hunter.pin(&HUNTER, under);
    world
        .get_mut::<Director>(entity)
        .expect("the monster has its director")
        .learn(&DIRECTOR, lesson);
    *world
        .get_mut::<Monster>(entity)
        .expect("the monster entity has its component") = hunter.into();
}

pub fn sees(grid: &Grid, monster: &Monster, from: Location, quarry: Quarry) -> bool {
    stalker::sees(&**grid, &TUNING, monster.facing, from, quarry.sensed())
}
