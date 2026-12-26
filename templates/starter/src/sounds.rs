use std::path::Path;
use std::sync::{Arc, LazyLock};

use tickora_audio::{
    Attenuation, AudioFormat, Envelope, MixGraph, Mixer, Pick, SoundBank, SoundDef, SubmixId,
    Variation,
};
use tickora_core::fx::Fx;
use tickora_objects::ticks_of_samples;

use crate::assets::ASSETS;

const EVERYWHERE: i32 = 0;

const ONCE: [(&str, i32); 9] = [
    ("step_walk", EVERYWHERE),
    ("step_run", EVERYWHERE),
    ("lamp", EVERYWHERE),
    ("door_open", 2_400),
    ("door_close", 2_400),
    ("creature_step", 1_800),
    ("creature_alert", 3_000),
    ("caught", EVERYWHERE),
    ("escaped", EVERYWHERE),
];
const LOOPS: [(&str, i32); 2] = [("cellar", EVERYWHERE), ("creature_breath", 1_400)];

pub static BANK: LazyLock<Arc<SoundBank>> = LazyLock::new(|| {
    let once = ONCE.map(|(name, reach)| (name, reach, Envelope::default()));
    let fades = Envelope {
        attack: 4_800,
        release: 9_600,
        duration: 0,
    };
    let loops = LOOPS.map(|(name, reach)| (name, reach, fades));
    let mut bank = SoundBank::new();
    for (name, reach, envelope) in once.into_iter().chain(loops) {
        add(&mut bank, name, reach, envelope).unwrap_or_else(|error| panic!("{name}: {error}"));
    }
    Arc::new(bank)
});

fn add(bank: &mut SoundBank, name: &str, reach: i32, envelope: Envelope) -> Result<(), String> {
    let source = ASSETS.sound_or_silence(name, Pick::NoRepeats(1));
    let steps = name.contains("step");
    let variation = Variation {
        gain: if steps {
            (Fx::from_ratio(4, 5), Fx::ONE)
        } else {
            (Fx::ONE, Fx::ONE)
        },
        pitch: if steps {
            (Fx::from_ratio(19, 20), Fx::from_ratio(21, 20))
        } else {
            (Fx::ONE, Fx::ONE)
        },
    };
    let attenuation = if reach == EVERYWHERE {
        Attenuation::None
    } else {
        Attenuation::Linear {
            inner_radius: Fx::from_int(150),
            falloff_distance: Fx::from_int(reach - 150),
        }
    };
    let sound = SoundDef {
        source,
        envelope,
        variation,
        attenuation,
        submix: SubmixId::MASTER,
    };
    bank.add(name, sound).map(|_| ())
}

pub fn ticks_of(file: &str) -> Option<u32> {
    let name = Path::new(file).file_stem()?.to_str()?;
    let recording = ASSETS.recordings(name).ok()?.into_iter().next()?;
    ticks_of_samples(recording.samples.len(), recording.rate)
}

pub fn mixer() -> Mixer {
    Mixer::new(AudioFormat::DEFAULT, BANK.clone(), MixGraph::default())
        .expect("every sound feeds the master")
        .ramped()
}
