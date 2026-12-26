use std::sync::{Arc, OnceLock};

use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_play::seeker::Seeker;
use tickora_play::{MoverTuning, SeekerTuning, SensesTuning};
use tickora_render::{Image, Scene3};

use crate::monster;
use crate::movement;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trial {
    pub layout: &'static str,
    pub knocks: bool,
    pub grey: bool,
    pub hide: bool,
}

static TRIAL: OnceLock<Trial> = OnceLock::new();

pub fn open(trial: Trial) -> bool {
    TRIAL.set(trial).is_ok()
}

pub fn chosen() -> Option<&'static Trial> {
    TRIAL.get()
}

pub fn knocks() -> bool {
    chosen().is_some_and(|trial| trial.knocks)
}

pub fn grey() -> bool {
    chosen().is_some_and(|trial| trial.grey)
}

pub fn without_the_hide() -> bool {
    chosen().is_some_and(|trial| !trial.hide)
}

const GREY: [u8; 4] = [128, 128, 128, 255];
const KEEPS_ITS_COLOUR: [&str; 2] = ["stooper", "flesh"];

pub fn grey_boxes(scene: &mut Scene3) {
    let grey = Arc::new(Image::new(1, 1, GREY.to_vec()).expect("one pixel has four bytes"));
    for (name, texture) in &mut scene.textures {
        if !KEEPS_ITS_COLOUR.iter().any(|kept| name.contains(kept)) {
            *texture = grey.clone();
        }
    }
}

pub const CREEP_CM_PER_TICK: i32 = 2;
pub const CREEP_STRIDE_CM: i32 = 120;
pub const CREEP_LOUDNESS: Fx = Fx::from_raw(343_597_384);
pub const WALK_LOUDNESS: Fx = Fx::from_raw(1 << 30);
pub const RUN_LOUDNESS: Fx = Fx::from_raw(3_006_477_107);
pub const REAR_TICKS: u32 = 45;
pub const KNOCK_TICKS: u32 = 60;
pub const LISTEN_TICKS: u32 = 90;
pub const GIVE_UP_TICKS: u32 = 2_400;

pub const CREEPING: MoverTuning = MoverTuning {
    walk_cm_per_tick: Fx::from_int(CREEP_CM_PER_TICK),
    run_cm_per_tick: Fx::from_int(CREEP_CM_PER_TICK),
    walk_stride_cm: CREEP_STRIDE_CM,
    run_stride_cm: CREEP_STRIDE_CM,
    ..movement::TUNING
};

pub const SENSES: SensesTuning = SensesTuning {
    hears_to_cm: monster::HEARING_CM,
    acts_above: 10,
    exact_above: 60,
    listens_better: 400,
    runs_duller: 50,
    misplaced_by_one_in: 8,
    feels_lit_cm: monster::SIGHT_LIT_CM,
    feels_dark_cm: monster::SIGHT_DARK_CM,
    sure_within_cm: 500,
};

pub const SEEKER: SeekerTuning = SeekerTuning {
    senses: SENSES,
    prowl_cm_per_tick: Fx::from_int(monster::PROWL_CM_PER_TICK),
    search_cm_per_tick: Fx::from_int(monster::INVESTIGATE_CM_PER_TICK),
    hunt_cm_per_tick: Fx::from_int(monster::HUNT_CM_PER_TICK),
    stride_cm: monster::STRIDE_CM,
    catch_cm: monster::CATCH_CM,
    notice_full: monster::NOTICE_TICKS,
    notice_fades: 2,
    stands_for_a_glimpse_every: 600,
    rear_ticks: REAR_TICKS,
    knock_ticks: KNOCK_TICKS,
    knocks: 3,
    listen_ticks: LISTEN_TICKS,
    give_up_ticks: GIVE_UP_TICKS,
    spread_every: 30,
    draws_among: 4,
    sweep_spots: 2,
    stay_tiles: 3,
    stay_ticks: monster::STAY_TICKS,
    leave_tiles: 8,
};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Knocking {
    pub seeker: Seeker,
    pub creeping: bool,
}

impl Component for Knocking {
    const NAME: &'static str = "knocking";

    fn hash_into(&self, hasher: &mut StateHasher) {
        self.seeker.hash_into(hasher);
        hasher.write_bool(self.creeping);
    }

    fn fields(&self) -> Fields {
        vec![
            ("act", FieldValue::Text(self.seeker.act.name().to_string())),
            ("ticks", FieldValue::Int(i64::from(self.seeker.ticks))),
            ("sure", FieldValue::Bool(self.seeker.sure)),
            ("reared", FieldValue::Bool(self.seeker.reared)),
            (
                "search_left",
                FieldValue::Int(i64::from(self.seeker.search_left)),
            ),
            ("creeping", FieldValue::Bool(self.creeping)),
        ]
    }
}
