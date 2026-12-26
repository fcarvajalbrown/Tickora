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
    pub tune: Tune,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tune {
    pub touches_searching_cm: i32,
    pub touches_prowling_cm: i32,
    pub rears_again_after: u32,
    pub lamp_hiss: u32,
    pub winding: u32,
    pub listens_better: u32,
    pub hears_to_cm: i32,
    pub feels_lit_cm: i32,
    pub give_up_ticks: u32,
    pub listen_ticks: u32,
    pub spread_every: u32,
    pub draws_among: u32,
    pub knocks_on_its_rounds: u32,
    pub holds_its_breath: u32,
}

impl Tune {
    pub const AS_FIRST_BUILT: Tune = Tune {
        touches_searching_cm: monster::SIGHT_DARK_CM,
        touches_prowling_cm: monster::SIGHT_DARK_CM,
        rears_again_after: u32::MAX,
        lamp_hiss: 35,
        winding: 80,
        listens_better: 400,
        hears_to_cm: monster::HEARING_CM,
        feels_lit_cm: monster::SIGHT_LIT_CM,
        give_up_ticks: GIVE_UP_TICKS,
        listen_ticks: LISTEN_TICKS,
        spread_every: 30,
        draws_among: 4,
        knocks_on_its_rounds: 1,
        holds_its_breath: 0,
    };

    pub const NAMES: [&str; 14] = [
        "touches_searching_cm",
        "touches_prowling_cm",
        "rears_again_after",
        "lamp_hiss",
        "winding",
        "listens_better",
        "hears_to_cm",
        "feels_lit_cm",
        "give_up_ticks",
        "listen_ticks",
        "spread_every",
        "draws_among",
        "knocks_on_its_rounds",
        "holds_its_breath",
    ];

    pub fn set(&mut self, name: &str, value: u32) -> bool {
        let length = i32::try_from(value).unwrap_or(i32::MAX);
        match name {
            "touches_searching_cm" => self.touches_searching_cm = length,
            "touches_prowling_cm" => self.touches_prowling_cm = length,
            "rears_again_after" => self.rears_again_after = value,
            "lamp_hiss" => self.lamp_hiss = value,
            "winding" => self.winding = value,
            "listens_better" => self.listens_better = value,
            "hears_to_cm" => self.hears_to_cm = length,
            "feels_lit_cm" => self.feels_lit_cm = length,
            "give_up_ticks" => self.give_up_ticks = value,
            "listen_ticks" => self.listen_ticks = value,
            "spread_every" => self.spread_every = value,
            "draws_among" => self.draws_among = value,
            "knocks_on_its_rounds" => self.knocks_on_its_rounds = value,
            "holds_its_breath" => self.holds_its_breath = value,
            _ => return false,
        }
        true
    }

    pub fn read(text: &str) -> Result<Tune, String> {
        let mut tune = Tune::AS_FIRST_BUILT;
        for part in text.split(',').filter(|part| !part.is_empty()) {
            let set = part
                .split_once('=')
                .and_then(|(name, value)| Some((name, value.parse::<u32>().ok()?)))
                .is_some_and(|(name, value)| tune.set(name, value));
            if !set {
                return Err(format!(
                    "{part}: a tuning is name=number, of {}",
                    Tune::NAMES.join(", ")
                ));
            }
        }
        Ok(tune)
    }
}

pub fn tune() -> Tune {
    chosen().map_or(Tune::AS_FIRST_BUILT, |trial| trial.tune)
}

pub fn holds_its_breath() -> bool {
    knocks() && tune().holds_its_breath != 0
}

pub fn loudness(percent: u32) -> Fx {
    Fx::from_raw(Fx::ONE.raw() * i64::from(percent) / 100)
}

pub fn senses(searching: bool) -> SensesTuning {
    let tune = tune();
    SensesTuning {
        hears_to_cm: tune.hears_to_cm,
        listens_better: tune.listens_better,
        feels_lit_cm: tune.feels_lit_cm,
        feels_dark_cm: if searching {
            tune.touches_searching_cm
        } else {
            tune.touches_prowling_cm
        },
        ..SENSES
    }
}

pub fn seeker() -> SeekerTuning {
    let tune = tune();
    SeekerTuning {
        senses: senses(false),
        rears_again_after: tune.rears_again_after,
        give_up_ticks: tune.give_up_ticks,
        listen_ticks: tune.listen_ticks,
        spread_every: tune.spread_every,
        draws_among: tune.draws_among as usize,
        knocks_on_its_rounds: tune.knocks_on_its_rounds != 0,
        ..SEEKER
    }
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
    rears_again_after: u32::MAX,
    knocks_on_its_rounds: true,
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
