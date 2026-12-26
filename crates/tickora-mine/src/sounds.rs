use std::sync::{Arc, OnceLock};

use tickora_audio::wav::{Recording, read_recording};
use tickora_audio::{
    Attenuation, AudioFormat, Block, Envelope, MixGraph, Mixer, Pick, SoundBank, SoundDef, Source,
    SubmixDef, Variation,
};
use tickora_core::fx::Fx;
use tickora_play::GridOccluder;

use crate::occlusion::{self, Rock};
use crate::sim::Mine;

pub const STEP_WALK: &str = "step_walk";
pub const STEP_RUN: &str = "step_run";
pub const LAMP_CLICK: &str = "lamp_click";
pub const LAMP_LOOP: &str = "lamp_loop";
pub const GENERATOR_START: &str = "generator_start";
pub const GENERATOR_STOP: &str = "generator_stop";
pub const GENERATOR_LOOP: &str = "generator_loop";
pub const CAN_PICKUP: &str = "can_pickup";
pub const CAN_POUR: &str = "can_pour";
pub const MONSTER_STEP: &str = "monster_step";
pub const MONSTER_LOOP: &str = "monster_loop";
pub const MONSTER_ALERT: &str = "monster_alert";
pub const CAUGHT: &str = "caught";
pub const ESCAPED: &str = "escaped";
pub const MINE_LOOP: &str = "mine_loop";
pub const MONSTER_HUNT_LOOP: &str = "monster_hunt_loop";
pub const FUEL_TONE: &str = "fuel_tone";
pub const CREAK: &str = "creak";
pub const PEBBLES: &str = "pebbles";
pub const DRIP: &str = "drip";
pub const FAR_THUD: &str = "far_thud";
pub const ROCK_SCRAPE: &str = "rock_scrape";
pub const HEARTBEAT: &str = "heartbeat";
pub const BREATH: &str = "breath";
pub const MONSTER_GROWL: &str = "monster_growl";
pub const MONSTER_EXHALE: &str = "monster_exhale";
pub const MONSTER_LISTEN: &str = "monster_listen";
pub const HIDE_TAP: &str = "hide_tap";
pub const HIDE_FLAP: &str = "hide_flap";
pub const HIDE_SCREAM: &str = "hide_scream";
pub const SPUTTER: &str = "generator_sputter";
pub const DRY_CLICK: &str = "dry_click";
pub const WINCH_LOOP: &str = "winch_loop";
pub const WIND_RATCHET: &str = "wind_ratchet";
pub const ROOF_GROAN: &str = "roof_groan";
pub const ROOF_CRACK: &str = "roof_crack";
pub const ROOF_FALL: &str = "roof_fall";
pub const BELL: &str = "bell";
pub const SHIFT_BELL: &str = "shift_bell";
pub const ENTRANCE_CRACK: &str = "entrance_crack";
pub const CAGE_LANDS: &str = "cage_lands";
pub const CRANK: &str = "crank";
pub const PROP_TAKE: &str = "prop_take";
pub const PROP_SET: &str = "prop_set";
pub const PROP_KNOCK: &str = "prop_knock";
pub const PROP_DROP: &str = "prop_drop";
pub const WIND_LOOP: &str = "wind_loop";
pub const STOVE_LOOP: &str = "stove_loop";
pub const DRAUGHT_LOOP: &str = "draught_loop";

pub const SEA_LOOP: &str = "sea_loop";
pub const MARE_STEP: &str = "mare_step";
pub const MARE_BREATH_LOOP: &str = "mare_breath_loop";
pub const MARE_SNORT: &str = "mare_snort";
pub const MARE_SCREAM: &str = "mare_scream";
pub const MARE_FALLS: &str = "mare_falls";
pub const LAMP_SHUTTER: &str = "lamp_shutter";
pub const MONSTER_KNOCK: &str = "monster_knock";
pub const MONSTER_REAR: &str = "monster_rear";
pub const MONSTER_KNOCK_NEAR: &str = "monster_knock_near";
pub const MONSTER_KNOCK_TOUCH: &str = "monster_knock_touch";
pub const STEP_WATER: &str = "step_water";
pub const GANGWAY_GROAN: &str = "gangway_groan";
pub const GANGWAY_FALL: &str = "gangway_fall";
pub const GATE_LOCKS: &str = "gate_locks";

pub const LOOPS: [&str; 12] = [
    LAMP_LOOP,
    GENERATOR_LOOP,
    MONSTER_LOOP,
    MINE_LOOP,
    MONSTER_HUNT_LOOP,
    FUEL_TONE,
    WINCH_LOOP,
    WIND_LOOP,
    STOVE_LOOP,
    DRAUGHT_LOOP,
    SEA_LOOP,
    MARE_BREATH_LOOP,
];
pub const ONE_SHOTS: [&str; 52] = [
    STEP_WALK,
    STEP_RUN,
    LAMP_CLICK,
    GENERATOR_START,
    GENERATOR_STOP,
    CAN_PICKUP,
    CAN_POUR,
    MONSTER_STEP,
    MONSTER_ALERT,
    CAUGHT,
    ESCAPED,
    CREAK,
    PEBBLES,
    DRIP,
    FAR_THUD,
    ROCK_SCRAPE,
    HEARTBEAT,
    BREATH,
    MONSTER_GROWL,
    MONSTER_EXHALE,
    MONSTER_LISTEN,
    SPUTTER,
    DRY_CLICK,
    WIND_RATCHET,
    ROOF_GROAN,
    ROOF_CRACK,
    ROOF_FALL,
    BELL,
    CAGE_LANDS,
    SHIFT_BELL,
    ENTRANCE_CRACK,
    CRANK,
    PROP_TAKE,
    PROP_SET,
    PROP_KNOCK,
    PROP_DROP,
    HIDE_TAP,
    HIDE_FLAP,
    HIDE_SCREAM,
    STEP_WATER,
    GANGWAY_GROAN,
    GANGWAY_FALL,
    GATE_LOCKS,
    MARE_STEP,
    MARE_SNORT,
    MARE_SCREAM,
    MARE_FALLS,
    LAMP_SHUTTER,
    MONSTER_KNOCK,
    MONSTER_REAR,
    MONSTER_KNOCK_NEAR,
    MONSTER_KNOCK_TOUCH,
];
const ADDED_LATER: [&str; 11] = [
    SEA_LOOP,
    MARE_STEP,
    MARE_BREATH_LOOP,
    MARE_SNORT,
    MARE_SCREAM,
    MARE_FALLS,
    LAMP_SHUTTER,
    MONSTER_KNOCK,
    MONSTER_REAR,
    MONSTER_KNOCK_NEAR,
    MONSTER_KNOCK_TOUCH,
];

const STEP_WALK_WAVS: &[&[u8]] = &[
    include_bytes!("../../../assets/gen/mine/audio/step_walk_1.wav"),
    include_bytes!("../../../assets/gen/mine/audio/step_walk_2.wav"),
    include_bytes!("../../../assets/gen/mine/audio/step_walk_3.wav"),
    include_bytes!("../../../assets/gen/mine/audio/step_walk_4.wav"),
];
const STEP_RUN_WAVS: &[&[u8]] = &[
    include_bytes!("../../../assets/gen/mine/audio/step_run_1.wav"),
    include_bytes!("../../../assets/gen/mine/audio/step_run_2.wav"),
    include_bytes!("../../../assets/gen/mine/audio/step_run_3.wav"),
    include_bytes!("../../../assets/gen/mine/audio/step_run_4.wav"),
];
const MONSTER_STEP_WAVS: &[&[u8]] = &[
    include_bytes!("../../../assets/gen/mine/audio/monster_step_1.wav"),
    include_bytes!("../../../assets/gen/mine/audio/monster_step_2.wav"),
    include_bytes!("../../../assets/gen/mine/audio/monster_step_3.wav"),
    include_bytes!("../../../assets/gen/mine/audio/monster_step_4.wav"),
];
const LAMP_CLICK_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/lamp_click.wav"
)];
const LAMP_LOOP_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/lamp_loop.wav"
)];
const GENERATOR_START_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/generator_start.wav"
)];
const GENERATOR_STOP_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/generator_stop.wav"
)];
const GENERATOR_LOOP_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/generator_loop.wav"
)];
const CAN_PICKUP_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/can_pickup.wav"
)];
const CAN_POUR_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/can_pour.wav"
)];
const MONSTER_LOOP_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/monster_loop.wav"
)];
const MONSTER_ALERT_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/monster_alert.wav"
)];
const CAUGHT_WAVS: &[&[u8]] = &[include_bytes!("../../../assets/gen/mine/audio/caught.wav")];
const ESCAPED_WAVS: &[&[u8]] = &[include_bytes!("../../../assets/gen/mine/audio/escaped.wav")];
const MINE_LOOP_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/mine_loop.wav"
)];
const MONSTER_HUNT_LOOP_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/monster_hunt_loop.wav"
)];
const FUEL_TONE_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/fuel_tone.wav"
)];
const CREAK_WAVS: &[&[u8]] = &[
    include_bytes!("../../../assets/gen/mine/audio/creak_1.wav"),
    include_bytes!("../../../assets/gen/mine/audio/creak_2.wav"),
];
const PEBBLES_WAVS: &[&[u8]] = &[
    include_bytes!("../../../assets/gen/mine/audio/pebbles_1.wav"),
    include_bytes!("../../../assets/gen/mine/audio/pebbles_2.wav"),
];
const DRIP_WAVS: &[&[u8]] = &[
    include_bytes!("../../../assets/gen/mine/audio/drip_1.wav"),
    include_bytes!("../../../assets/gen/mine/audio/drip_2.wav"),
];
const FAR_THUD_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/far_thud.wav"
)];
const ROCK_SCRAPE_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/rock_scrape.wav"
)];
const HEARTBEAT_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/heartbeat.wav"
)];
const BREATH_WAVS: &[&[u8]] = &[
    include_bytes!("../../../assets/gen/mine/audio/breath_1.wav"),
    include_bytes!("../../../assets/gen/mine/audio/breath_2.wav"),
    include_bytes!("../../../assets/gen/mine/audio/breath_3.wav"),
];
const MONSTER_GROWL_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/monster_growl.wav"
)];
const MONSTER_EXHALE_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/monster_exhale.wav"
)];
const MONSTER_LISTEN_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/monster_listen.wav"
)];
const SPUTTER_WAVS: &[&[u8]] = &[
    include_bytes!("../../../assets/gen/mine/audio/generator_sputter_1.wav"),
    include_bytes!("../../../assets/gen/mine/audio/generator_sputter_2.wav"),
];
const DRY_CLICK_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/dry_click.wav"
)];
const ROOF_CRACK_WAVS: &[&[u8]] = &[
    include_bytes!("../../../assets/gen/mine/audio/roof_crack_1.wav"),
    include_bytes!("../../../assets/gen/mine/audio/roof_crack_2.wav"),
];
const ROOF_FALL_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/roof_fall.wav"
)];
const BELL_WAVS: &[&[u8]] = &[include_bytes!("../../../assets/gen/mine/audio/bell.wav")];
const CAGE_LANDS_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/cage_lands.wav"
)];
const WIND_LOOP_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/wind_loop.wav"
)];
const STOVE_LOOP_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/stove_loop.wav"
)];
const DRAUGHT_LOOP_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/draught_loop.wav"
)];
const CRANK_WAVS: &[&[u8]] = &[include_bytes!("../../../assets/gen/mine/audio/crank.wav")];
const PROP_TAKE_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/prop_take.wav"
)];
const PROP_SET_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/prop_set.wav"
)];
const PROP_KNOCK_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/prop_knock.wav"
)];
const PROP_DROP_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/prop_drop.wav"
)];
const HIDE_TAP_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/hide_tap.wav"
)];
const STEP_WATER_WAVS: &[&[u8]] = &[
    include_bytes!("../../../assets/gen/mine/audio/step_water_1.wav"),
    include_bytes!("../../../assets/gen/mine/audio/step_water_2.wav"),
    include_bytes!("../../../assets/gen/mine/audio/step_water_3.wav"),
];
const MARE_STEP_WAVS: &[&[u8]] = &[
    include_bytes!("../../../assets/gen/mine/audio/mare_step_1.wav"),
    include_bytes!("../../../assets/gen/mine/audio/mare_step_2.wav"),
    include_bytes!("../../../assets/gen/mine/audio/mare_step_3.wav"),
    include_bytes!("../../../assets/gen/mine/audio/mare_step_4.wav"),
];
const MARE_BREATH_LOOP_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/mare_breath_loop.wav"
)];
const MARE_SNORT_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/mare_snort.wav"
)];
const MARE_SCREAM_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/mare_scream.wav"
)];
const LAMP_SHUTTER_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/lamp_shutter.wav"
)];
const MARE_FALLS_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/mare_falls.wav"
)];
const SEA_LOOP_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/sea_loop.wav"
)];
const GANGWAY_GROAN_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/gangway_groan.wav"
)];
const GANGWAY_FALL_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/gangway_fall.wav"
)];
const GATE_LOCKS_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/gate_locks.wav"
)];
const HIDE_FLAP_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/hide_flap.wav"
)];
const HIDE_SCREAM_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/hide_scream.wav"
)];
const MONSTER_KNOCK_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/monster_knock.wav"
)];
const MONSTER_REAR_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/monster_rear.wav"
)];
const MONSTER_KNOCK_NEAR_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/monster_knock_near.wav"
)];
const MONSTER_KNOCK_TOUCH_WAVS: &[&[u8]] = &[include_bytes!(
    "../../../assets/gen/mine/audio/monster_knock_touch.wav"
)];
const LOOP_ATTACK: u32 = 4_800;
const LOOP_RELEASE: u32 = 9_600;

fn recordings(name: &str) -> &'static [&'static [u8]] {
    match name {
        STEP_WALK => STEP_WALK_WAVS,
        STEP_RUN => STEP_RUN_WAVS,
        LAMP_CLICK | WIND_RATCHET => LAMP_CLICK_WAVS,
        LAMP_LOOP => LAMP_LOOP_WAVS,
        GENERATOR_START => GENERATOR_START_WAVS,
        GENERATOR_STOP => GENERATOR_STOP_WAVS,
        GENERATOR_LOOP | WINCH_LOOP => GENERATOR_LOOP_WAVS,
        CAN_PICKUP => CAN_PICKUP_WAVS,
        CAN_POUR => CAN_POUR_WAVS,
        MONSTER_STEP => MONSTER_STEP_WAVS,
        MONSTER_LOOP => MONSTER_LOOP_WAVS,
        MONSTER_ALERT => MONSTER_ALERT_WAVS,
        CAUGHT => CAUGHT_WAVS,
        ESCAPED => ESCAPED_WAVS,
        MINE_LOOP => MINE_LOOP_WAVS,
        MONSTER_HUNT_LOOP => MONSTER_HUNT_LOOP_WAVS,
        FUEL_TONE => FUEL_TONE_WAVS,
        CREAK | ROOF_GROAN => CREAK_WAVS,
        ROOF_CRACK | ENTRANCE_CRACK => ROOF_CRACK_WAVS,
        ROOF_FALL => ROOF_FALL_WAVS,
        BELL | SHIFT_BELL => BELL_WAVS,
        CAGE_LANDS => CAGE_LANDS_WAVS,
        CRANK => CRANK_WAVS,
        PROP_TAKE => PROP_TAKE_WAVS,
        PROP_SET => PROP_SET_WAVS,
        PROP_KNOCK => PROP_KNOCK_WAVS,
        PROP_DROP => PROP_DROP_WAVS,
        WIND_LOOP => WIND_LOOP_WAVS,
        STOVE_LOOP => STOVE_LOOP_WAVS,
        DRAUGHT_LOOP => DRAUGHT_LOOP_WAVS,
        PEBBLES => PEBBLES_WAVS,
        DRIP => DRIP_WAVS,
        FAR_THUD => FAR_THUD_WAVS,
        ROCK_SCRAPE => ROCK_SCRAPE_WAVS,
        HEARTBEAT => HEARTBEAT_WAVS,
        BREATH => BREATH_WAVS,
        MONSTER_GROWL => MONSTER_GROWL_WAVS,
        MONSTER_EXHALE => MONSTER_EXHALE_WAVS,
        MONSTER_LISTEN => MONSTER_LISTEN_WAVS,
        HIDE_TAP => HIDE_TAP_WAVS,
        HIDE_FLAP => HIDE_FLAP_WAVS,
        SEA_LOOP => SEA_LOOP_WAVS,
        MARE_STEP => MARE_STEP_WAVS,
        MARE_BREATH_LOOP => MARE_BREATH_LOOP_WAVS,
        MARE_SNORT => MARE_SNORT_WAVS,
        MARE_SCREAM => MARE_SCREAM_WAVS,
        MARE_FALLS => MARE_FALLS_WAVS,
        LAMP_SHUTTER => LAMP_SHUTTER_WAVS,
        MONSTER_KNOCK => MONSTER_KNOCK_WAVS,
        MONSTER_REAR => MONSTER_REAR_WAVS,
        MONSTER_KNOCK_NEAR => MONSTER_KNOCK_NEAR_WAVS,
        MONSTER_KNOCK_TOUCH => MONSTER_KNOCK_TOUCH_WAVS,
        STEP_WATER => STEP_WATER_WAVS,
        GANGWAY_GROAN => GANGWAY_GROAN_WAVS,
        GANGWAY_FALL => GANGWAY_FALL_WAVS,
        GATE_LOCKS => GATE_LOCKS_WAVS,
        HIDE_SCREAM => HIDE_SCREAM_WAVS,
        SPUTTER => SPUTTER_WAVS,
        DRY_CLICK => DRY_CLICK_WAVS,
        _ => &[],
    }
}

fn source(name: &str) -> Source {
    let read: Vec<Recording> = recordings(name)
        .iter()
        .map(|bytes| read_recording(bytes).unwrap_or_else(|e| panic!("embedded sound {name}: {e}")))
        .collect();
    let rate = read[0].rate;
    assert!(
        read.iter().all(|take| take.rate == rate),
        "{name} has one rate"
    );
    let takes: Vec<Arc<[i32]>> = read.into_iter().map(|take| take.samples).collect();
    match <[Arc<[i32]>; 1]>::try_from(takes) {
        Ok([samples]) => Source::Pcm { samples, rate },
        Err(takes) => Source::Takes {
            weights: vec![1; takes.len()].into(),
            takes: takes.into(),
            rate,
            pick: Pick::NoRepeats(2),
        },
    }
}

fn attenuation(name: &str) -> Attenuation {
    let (inner, reach) = match name {
        GENERATOR_LOOP | GENERATOR_START | GENERATOR_STOP | WINCH_LOOP => (300, 3_000),
        MONSTER_STEP => (200, 2_000),
        MONSTER_LOOP => (150, 1_500),
        MONSTER_ALERT => (300, 4_000),
        MONSTER_HUNT_LOOP => (150, 1_800),
        MONSTER_GROWL => (300, 3_000),
        HIDE_TAP => (100, 1_100),
        HIDE_FLAP => (150, 1_500),
        SEA_LOOP => (1_800, 7_500),
        MARE_STEP => (300, 3_600),
        MARE_BREATH_LOOP => (200, 1_800),
        MARE_SNORT => (300, 2_600),
        MARE_SCREAM | MARE_FALLS => (600, 9_000),
        GANGWAY_FALL => (800, 9_000),
        GATE_LOCKS => (400, 6_000),
        GANGWAY_GROAN => (200, 2_200),
        HIDE_SCREAM => (300, 6_000),
        MONSTER_EXHALE => (200, 1_800),
        MONSTER_KNOCK => (100, 4_000),
        MONSTER_KNOCK_NEAR => (80, 750),
        MONSTER_KNOCK_TOUCH => (60, 300),
        MONSTER_REAR => (300, 3_000),
        MONSTER_LISTEN => (200, 1_800),
        SPUTTER => (300, 3_000),
        ROOF_CRACK => (300, 2_500),
        ROOF_FALL => (1_000, 9_000),
        SHIFT_BELL | ENTRANCE_CRACK => (2_500, 12_000),
        BELL => (400, 5_000),
        CAGE_LANDS | CRANK | PROP_SET | PROP_KNOCK | PROP_DROP => (300, 3_000),
        STOVE_LOOP => (150, 1_100),
        DRAUGHT_LOOP => (150, 1_000),
        DRY_CLICK => (300, 1_000),
        CREAK | PEBBLES | DRIP | FAR_THUD | ROCK_SCRAPE | ROOF_GROAN => (200, 2_200),
        _ => return Attenuation::None,
    };
    Attenuation::Linear {
        inner_radius: Fx::from_int(inner),
        falloff_distance: Fx::from_int(reach - inner),
    }
}

fn variation(name: &str) -> Variation {
    let percent = |value: i64| Fx::from_ratio(value, 100);
    match name {
        WINCH_LOOP => Variation {
            gain: (percent(100), percent(100)),
            pitch: (percent(170), percent(170)),
        },
        ROOF_GROAN => Variation {
            gain: (percent(300), percent(300)),
            pitch: (percent(65), percent(80)),
        },
        ROOF_CRACK => Variation {
            gain: (percent(90), percent(100)),
            pitch: (percent(92), percent(106)),
        },
        WIND_RATCHET => Variation {
            gain: (percent(60), percent(75)),
            pitch: (percent(150), percent(170)),
        },
        STEP_WALK | STEP_RUN => Variation {
            gain: (percent(80), percent(100)),
            pitch: (percent(93), percent(107)),
        },
        MONSTER_KNOCK => Variation {
            gain: (percent(90), percent(100)),
            pitch: (percent(96), percent(104)),
        },
        MONSTER_STEP | MARE_STEP => Variation {
            gain: (percent(85), percent(100)),
            pitch: (percent(90), percent(108)),
        },
        HIDE_TAP | HIDE_FLAP | STEP_WATER | GANGWAY_GROAN => Variation {
            gain: (percent(80), percent(100)),
            pitch: (percent(90), percent(110)),
        },
        CAN_PICKUP | PROP_TAKE | LAMP_CLICK | LAMP_SHUTTER => Variation {
            gain: (percent(90), percent(100)),
            pitch: (percent(96), percent(104)),
        },
        CREAK | PEBBLES | DRIP | FAR_THUD | ROCK_SCRAPE => Variation {
            gain: (percent(70), percent(100)),
            pitch: (percent(88), percent(112)),
        },
        BREATH => Variation {
            gain: (percent(85), percent(100)),
            pitch: (percent(96), percent(104)),
        },
        CRANK => Variation {
            gain: (percent(85), percent(100)),
            pitch: (percent(94), percent(106)),
        },
        SPUTTER => Variation {
            gain: (percent(80), percent(100)),
            pitch: (percent(90), percent(108)),
        },
        _ => Variation::default(),
    }
}

const CLOSE: &str = "close";

pub fn mix_graph() -> MixGraph {
    MixGraph::new(
        Fx::ONE,
        &[
            SubmixDef {
                name: "sfx".to_string(),
                parent: "master".to_string(),
                gain: Fx::from_ratio(1, 2),
            },
            SubmixDef {
                name: CLOSE.to_string(),
                parent: "master".to_string(),
                gain: Fx::ONE,
            },
        ],
    )
    .expect("the mine mix graph is valid")
}

pub fn sound_bank() -> &'static Arc<SoundBank> {
    static BANK: OnceLock<Arc<SoundBank>> = OnceLock::new();
    BANK.get_or_init(|| {
        let sfx = mix_graph().id("sfx").expect("the mine graph has sfx");
        let close = mix_graph().id(CLOSE).expect("the mine graph has it");
        let mut bank = SoundBank::new();
        let older = LOOPS
            .into_iter()
            .chain(ONE_SHOTS)
            .filter(|name| !ADDED_LATER.contains(name));
        for name in older.chain(ADDED_LATER) {
            let envelope = if LOOPS.contains(&name) {
                Envelope {
                    attack: LOOP_ATTACK,
                    release: LOOP_RELEASE,
                    duration: 0,
                }
            } else {
                Envelope::default()
            };
            let def = SoundDef {
                source: source(name),
                envelope,
                variation: variation(name),
                attenuation: attenuation(name),
                submix: match name {
                    MONSTER_REAR | MONSTER_KNOCK_TOUCH => close,
                    _ => sfx,
                },
            };
            bank.add(name, def).expect("the mine sounds are valid");
        }
        Arc::new(bank)
    })
}

pub fn mixer() -> Mixer {
    Mixer::new(AudioFormat::DEFAULT, sound_bank().clone(), mix_graph())
        .expect("the mine bank feeds the mine graph")
        .ramped()
}

pub fn render(mixer: &mut Mixer, mine: &Mine) -> Block {
    match mine.dream() {
        Some(dream) => mixer.render_occluded(
            dream.world(),
            &GridOccluder::new(dream.grid(), occlusion::TUNING),
        ),
        None => mixer.render_occluded(mine.world(), &Rock::new(mine.grid())),
    }
}

#[cfg(test)]
mod tests {
    use tickora_audio::Listener;
    use tickora_audio::mixer::spatial_gains;
    use tickora_core::noise::Location;

    use super::*;

    fn def(name: &str) -> &'static SoundDef {
        let bank = sound_bank();
        bank.get(bank.id(name).unwrap()).unwrap()
    }

    fn loudest_window_dbfs(name: &str) -> f64 {
        (0..def(name).source.take_count())
            .map(|take| {
                let (samples, _) = def(name).source.pcm(take).unwrap();
                samples
                    .chunks(4_800)
                    .map(|window| {
                        let sum: f64 = window.iter().map(|&s| f64::from(s).powi(2)).sum();
                        let rms = (sum / window.len() as f64).sqrt();
                        20.0 * (rms / f64::from(1 << 23)).log10()
                    })
                    .fold(f64::NEG_INFINITY, f64::max)
            })
            .fold(f64::NEG_INFINITY, f64::max)
    }

    fn gain_at(name: &str, metres: i32) -> f64 {
        let listener = Listener::default();
        let at = Location::new(Fx::from_int(metres * 100), Fx::ZERO, Fx::ZERO);
        let [left, right] = spatial_gains(&def(name).attenuation, Some(&listener), Some(at));
        let unity = tickora_audio::mixer::UNITY as f64;
        (left as f64 / unity).hypot(right as f64 / unity)
    }

    #[test]
    fn every_name_has_a_recording_and_steps_have_takes() {
        for name in LOOPS.into_iter().chain(ONE_SHOTS) {
            assert!(def(name).source.pcm(0).is_some(), "{name}");
        }
        for name in [STEP_WALK, STEP_RUN, MONSTER_STEP] {
            assert_eq!(def(name).source.take_count(), 4, "{name}");
        }
        for name in LOOPS {
            assert_eq!(def(name).source.take_count(), 1, "{name}");
        }
    }

    #[test]
    fn the_generator_carries_thirty_metres_and_monster_steps_twenty() {
        for (name, metres) in [(GENERATOR_LOOP, 30), (MONSTER_STEP, 20)] {
            assert!(gain_at(name, metres - 2) > 0.0, "{name}");
            assert_eq!(gain_at(name, metres + 1), 0.0, "{name}");
        }
    }

    fn heard_at(name: &str, metres: i32) -> f64 {
        loudest_window_dbfs(name) + 20.0 * gain_at(name, metres).log10() - 6.02
    }

    #[test]
    fn levels_at_the_listener() {
        for name in LOOPS.into_iter().chain(ONE_SHOTS) {
            let near = loudest_window_dbfs(name) - 6.02;
            match def(name).attenuation {
                Attenuation::None => println!("LEVEL {name} {near:.1}"),
                _ => println!(
                    "LEVEL {name} {near:.1} 5m {:.1} 10m {:.1}",
                    heard_at(name, 5),
                    heard_at(name, 10)
                ),
            }
        }
    }

    #[test]
    fn the_living_mine_stays_under_the_footsteps() {
        let step = loudest_window_dbfs(STEP_WALK) - 6.02;
        for name in [CREAK, PEBBLES, DRIP, FAR_THUD, ROCK_SCRAPE] {
            let nearest = heard_at(name, 5);
            assert!(nearest < step - 3.0, "{name} {nearest:.1}, step {step:.1}");
        }
    }

    #[test]
    fn the_monster_voice_is_heard_over_the_mine_at_ten_metres() {
        let bed = loudest_window_dbfs(MINE_LOOP) - 6.02;
        for name in [
            MONSTER_GROWL,
            MONSTER_HUNT_LOOP,
            MONSTER_EXHALE,
            MONSTER_LISTEN,
        ] {
            let heard = heard_at(name, 10);
            assert!(heard > bed + 3.0, "{name} {heard:.1}, bed {bed:.1}");
        }
    }

    #[test]
    fn the_monster_is_heard_over_the_mine_at_ten_metres() {
        let bed = loudest_window_dbfs(MINE_LOOP);
        for name in [MONSTER_STEP, MONSTER_LOOP] {
            let heard = loudest_window_dbfs(name) + 20.0 * gain_at(name, 10).log10();
            println!("{name} at 10 m {heard:.1} dBFS, mine bed {bed:.1} dBFS");
            assert!(heard > bed + 3.0, "{name}");
        }
    }
}
