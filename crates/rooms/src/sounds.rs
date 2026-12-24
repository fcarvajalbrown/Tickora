use std::sync::{Arc, LazyLock};

use tickora_audio::{
    Attenuation, AudioFormat, Envelope, MixGraph, Mixer, Pick, SoundBank, SoundDef, SubmixId,
    Variation,
};
use tickora_core::fx::Fx;

use crate::assets::ASSETS;

const NAMES: [&str; 3] = ["step_walk", "step_run", "lamp"];

pub static BANK: LazyLock<Arc<SoundBank>> = LazyLock::new(|| {
    let mut bank = SoundBank::new();
    for name in NAMES {
        let sound = SoundDef {
            source: ASSETS.sound_or_silence(name, Pick::NoRepeats(1)),
            envelope: Envelope::default(),
            variation: Variation {
                gain: (Fx::from_ratio(4, 5), Fx::ONE),
                pitch: (Fx::from_ratio(19, 20), Fx::from_ratio(21, 20)),
            },
            attenuation: Attenuation::None,
            submix: SubmixId::MASTER,
        };
        bank.add(name, sound)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
    }
    Arc::new(bank)
});

pub fn mixer() -> Mixer {
    Mixer::new(AudioFormat::DEFAULT, BANK.clone(), MixGraph::default())
        .expect("every sound feeds the master")
        .ramped()
}
