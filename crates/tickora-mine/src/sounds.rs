use std::sync::{Arc, OnceLock};

use tickora_audio::{
    Attenuation, AudioFormat, Envelope, MixGraph, Mixer, SoundBank, SoundDef, Source, SubmixDef,
    Variation,
};
use tickora_core::fx::Fx;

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
        for (index, name) in LOOPS.into_iter().chain(ONE_SHOTS).enumerate() {
            let looping = LOOPS.contains(&name);
            let hz = Fx::from_int(55 + 30 * index as i32);
            let def = SoundDef {
                source: Source::Sine { hz },
                envelope: if looping {
                    Envelope::default()
                } else {
                    Envelope {
                        attack: 48,
                        release: 2_400,
                        duration: 4_800,
                    }
                },
                variation: Variation {
                    gain: (Fx::from_ratio(1, 8), Fx::from_ratio(1, 8)),
                    ..Variation::default()
                },
                attenuation: Attenuation::Linear {
                    inner_radius: Fx::from_int(200),
                    falloff_distance: Fx::from_int(3_000),
                },
                submix,
            };
            bank.add(name, def).expect("placeholder sounds are valid");
        }
        Arc::new(bank)
    })
}

pub fn mixer() -> Mixer {
    Mixer::new(AudioFormat::DEFAULT, sound_bank().clone(), mix_graph())
        .expect("the mine bank feeds the mine graph")
}
