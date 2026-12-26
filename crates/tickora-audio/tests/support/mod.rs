use std::sync::Arc;

use tickora_audio::component::register;
use tickora_audio::format::FULL_SCALE;
use tickora_audio::{
    Attenuation, AudioFormat, Echo, Envelope, Listener, MixGraph, Mixer, PlaySound, SoundBank,
    SoundDef, SoundId, Source, SubmixId, Surroundings, Variation,
};
use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

pub const RATE: usize = 48_000;
pub const CLAP: SoundId = SoundId(0);
pub const TONE: SoundId = SoundId(1);

pub fn percent(value: i64) -> Fx {
    Fx::from_ratio(value, 100)
}

fn placed(source: Source, duration: u32) -> SoundDef {
    SoundDef {
        source,
        envelope: Envelope {
            attack: 24,
            release: 240,
            duration,
        },
        variation: Variation::default(),
        attenuation: Attenuation::Linear {
            inner_radius: Fx::from_int(200),
            falloff_distance: Fx::from_int(2_000),
        },
        submix: SubmixId::MASTER,
    }
}

pub fn mixer() -> Mixer {
    let hz = Fx::from_int(220);
    let mut bank = SoundBank::new();
    bank.add("clap", placed(Source::Noise, 960)).unwrap();
    bank.add("tone", placed(Source::Sine { hz }, 960_000))
        .unwrap();
    Mixer::new(AudioFormat::DEFAULT, Arc::new(bank), MixGraph::default())
        .unwrap()
        .ramped()
}

pub fn heard_from(sound: SoundId, away_cm: i32) -> World {
    let mut world = World::new();
    world.register::<Location>();
    register(&mut world);
    let ears = world.spawn();
    world.insert(ears, Listener::default()).unwrap();
    let play = world.spawn();
    let sound = PlaySound {
        location: Location::new(Fx::from_int(away_cm), Fx::ZERO, Fx::ZERO),
        sound,
        gain: percent(25),
        pitch: Fx::ONE,
        seed: 7,
        take: 0,
    };
    world.insert(play, sound).unwrap();
    world
}

pub fn listen(world: &World, ticks: usize, echo: impl Fn(usize) -> Option<Echo>) -> Vec<[i32; 2]> {
    let mut mixer = mixer();
    let mut heard = Vec::new();
    for tick in 0..ticks {
        let around = Surroundings {
            echo: echo(tick),
            ..Surroundings::default()
        };
        heard.extend(mixer.render_in(world, &around).frames);
    }
    heard
}

pub fn only_the_echo(heard: &[[i32; 2]], dry: &[[i32; 2]]) -> Vec<f64> {
    let full = f64::from(FULL_SCALE);
    let left = heard.iter().zip(dry);
    left.map(|(heard, dry)| f64::from(heard[0] - dry[0]) / full)
        .collect()
}

pub fn loudness_db(samples: &[f64]) -> f64 {
    let power = samples.iter().map(|it| it * it).sum::<f64>() / samples.len() as f64;
    10.0 * power.log10()
}

pub fn left(frames: &[[i32; 2]]) -> Vec<f64> {
    let full = f64::from(FULL_SCALE);
    let side = frames.iter().map(|frame| f64::from(frame[0]) / full);
    side.collect()
}
