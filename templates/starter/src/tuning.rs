use tickora_audio::mixer::UNITY;
use tickora_core::fx::Fx;
use tickora_play::{MoverTuning, OcclusionTuning, StalkerTuning, Temper};

pub const TICKS_PER_SECOND: u32 = 60;
pub const TILE_CM: i32 = 200;

pub const WALKER: MoverTuning = MoverTuning {
    walk_cm_per_tick: Fx::from_int(4),
    run_cm_per_tick: Fx::from_int(8),
    half_width_cm: 30,
    max_pitch: 8_000,
    walk_stride_cm: 85,
    run_stride_cm: 150,
};

pub const START_YAW: i32 = 15_000;
pub const LAMP_SECONDS: u32 = 60;
pub const LAMP_STARTS_WITH_SECONDS: u32 = 40;
pub const LAMP_DIMS_BELOW_SECONDS: u32 = 12;
pub const BULB_REACH_CM: i32 = 420;

pub const CREATURE_HEARS_CM: i32 = 1_800;
pub const WALK_LOUDNESS: Fx = percent(14);
pub const RUN_LOUDNESS: Fx = percent(100);
pub const LAMP_LOUDNESS: Fx = percent(10);
pub const FLASK_LOUDNESS: Fx = percent(15);
pub const DOOR_LOUDNESS: Fx = percent(80);

pub const CREATURE: StalkerTuning = StalkerTuning {
    shy: CREATURE_TEMPER,
    bold: CREATURE_TEMPER,
    investigate_cm_per_tick: percent(400),
    hunt_cm_per_tick: percent(650),
    stride_cm: 105,
    catch_cm: 95,
    sight_lit_cm: 1_400,
    sight_dark_cm: 220,
    sight_cosine_squared: (1, 4),
    loud: percent(60),
    turn_ticks: 50,
    prowl_picks: 2,
    drone_picks: 0,
};
const CREATURE_TEMPER: Temper = Temper {
    patrol_cm_per_tick: percent(220),
    wait_ticks: 90,
    search_ticks: 240,
};

pub const DOOR_SWING_TICKS: u32 = 40;
pub const DOOR_REACH_CM: i32 = 130;
pub const FLASK_REACH_CM: i32 = 130;
pub const EXIT_REACH_CM: i32 = 20;

pub const WALLS_MUFFLE: OcclusionTuning = OcclusionTuning {
    blocked_at_least: UNITY * 2 / 5,
    detour_for_full_cm: 1_800,
};

const fn percent(value: i64) -> Fx {
    Fx::from_raw(Fx::ONE.raw() / 100 * value)
}
