use std::sync::{Arc, OnceLock};

use tickora_audio::wav::read_mono16;
use tickora_audio::{
    Attenuation, AudioFormat, Block, Envelope, MixGraph, Mixer, Pick, SoundBank, SoundDef, Source,
    SubmixDef, Variation,
};
use tickora_core::fx::Fx;

use crate::occlusion::Rock;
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

pub const LOOPS: [&str; 4] = [LAMP_LOOP, GENERATOR_LOOP, MONSTER_LOOP, MINE_LOOP];
pub const ONE_SHOTS: [&str; 11] = [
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
const LOOP_ATTACK: u32 = 4_800;
const LOOP_RELEASE: u32 = 9_600;

fn recordings(name: &str) -> &'static [&'static [u8]] {
    match name {
        STEP_WALK => STEP_WALK_WAVS,
        STEP_RUN => STEP_RUN_WAVS,
        LAMP_CLICK => LAMP_CLICK_WAVS,
        LAMP_LOOP => LAMP_LOOP_WAVS,
        GENERATOR_START => GENERATOR_START_WAVS,
        GENERATOR_STOP => GENERATOR_STOP_WAVS,
        GENERATOR_LOOP => GENERATOR_LOOP_WAVS,
        CAN_PICKUP => CAN_PICKUP_WAVS,
        CAN_POUR => CAN_POUR_WAVS,
        MONSTER_STEP => MONSTER_STEP_WAVS,
        MONSTER_LOOP => MONSTER_LOOP_WAVS,
        MONSTER_ALERT => MONSTER_ALERT_WAVS,
        CAUGHT => CAUGHT_WAVS,
        ESCAPED => ESCAPED_WAVS,
        MINE_LOOP => MINE_LOOP_WAVS,
        _ => &[],
    }
}

fn source(name: &str) -> Source {
    let takes: Vec<Arc<[i32]>> = recordings(name)
        .iter()
        .map(|bytes| {
            read_mono16(bytes)
                .unwrap_or_else(|e| panic!("embedded sound {name}: {e}"))
                .into()
        })
        .collect();
    let rate = AudioFormat::DEFAULT.sample_rate();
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
        GENERATOR_LOOP | GENERATOR_START | GENERATOR_STOP => (300, 3_000),
        MONSTER_STEP => (200, 2_000),
        MONSTER_LOOP => (150, 1_500),
        MONSTER_ALERT => (300, 4_000),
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
        STEP_WALK | STEP_RUN => Variation {
            gain: (percent(80), percent(100)),
            pitch: (percent(93), percent(107)),
        },
        MONSTER_STEP => Variation {
            gain: (percent(85), percent(100)),
            pitch: (percent(90), percent(108)),
        },
        CAN_PICKUP | LAMP_CLICK => Variation {
            gain: (percent(90), percent(100)),
            pitch: (percent(96), percent(104)),
        },
        _ => Variation::default(),
    }
}

pub fn mix_graph() -> MixGraph {
    MixGraph::new(
        Fx::ONE,
        &[SubmixDef {
            name: "sfx".to_string(),
            parent: "master".to_string(),
            gain: Fx::from_ratio(1, 2),
        }],
    )
    .expect("the mine mix graph is valid")
}

pub fn sound_bank() -> &'static Arc<SoundBank> {
    static BANK: OnceLock<Arc<SoundBank>> = OnceLock::new();
    BANK.get_or_init(|| {
        let submix = mix_graph().id("sfx").expect("the mine graph has sfx");
        let mut bank = SoundBank::new();
        for name in LOOPS.into_iter().chain(ONE_SHOTS) {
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
                submix,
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
    mixer.render_occluded(mine.world(), &Rock::new(mine.grid()))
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
