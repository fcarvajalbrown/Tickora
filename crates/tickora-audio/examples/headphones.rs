use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use tickora_audio::component;
use tickora_audio::mixer::MAX_VOICES;
use tickora_audio::{
    Attenuation, AudioFormat, Envelope, Levels, Listener, MixGraph, Mixer, SoundBank, SoundDef,
    SoundEmitter, SoundId, Source, SubmixId, Variation, wav,
};
use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

type Frames = Vec<[i32; 2]>;

const RATE: u32 = 48_000;
const TICKS_PER_SECOND: usize = 60;
const LONGEST_TICK_MS: f64 = 33.0;
const AWAY_CM: f64 = 200.0;
const ON: Levels = Levels {
    headphones: true,
    ..Levels::FULL
};

struct Stage {
    mixer: Mixer,
    world: World,
    ears: Entity,
    sounds: Vec<Entity>,
}

impl Stage {
    fn new(sound: &Path, voices: usize, levels: Levels) -> Result<Stage, Box<dyn Error>> {
        let recording = wav::read_recording(&fs::read(sound)?)?;
        let sound = SoundDef {
            source: Source::Pcm {
                samples: recording.samples,
                rate: recording.rate,
            },
            envelope: Envelope::default(),
            variation: Variation::default(),
            attenuation: Attenuation::Linear {
                inner_radius: Fx::from_int(200),
                falloff_distance: Fx::from_int(3_000),
            },
            submix: SubmixId::MASTER,
        };
        let mut bank = SoundBank::new();
        bank.add("sound", sound)?;
        let mut mixer = Mixer::new(AudioFormat::DEFAULT, Arc::new(bank), MixGraph::default())?;
        mixer.set_levels(levels);
        let mut world = World::new();
        world.register::<Location>();
        component::register(&mut world);
        let ears = world.spawn();
        world.insert(ears, Listener::default())?;
        let mut sounds = Vec::new();
        for voice in 0..voices {
            let entity = world.spawn();
            world.insert(entity, at(voice as f64 * 0.7, voice as f64 * 0.3))?;
            let emitter = SoundEmitter {
                sound: SoundId(0),
                gain: Fx::from_ratio(1, voices as i64),
                pitch: Fx::ONE,
                seed: voice as u64,
            };
            world.insert(entity, emitter)?;
            sounds.push(entity);
        }
        Ok(Stage {
            mixer: mixer.ramped(),
            world,
            ears,
            sounds,
        })
    }

    fn turn(&mut self, yaw: i32) {
        if let Some(listener) = self.world.get_mut::<Listener>(self.ears) {
            listener.yaw = Fx::from_int(yaw);
        }
    }

    fn put(&mut self, place: Location) {
        for sound in &self.sounds {
            if let Some(location) = self.world.get_mut::<Location>(*sound) {
                *location = place;
            }
        }
    }
}

fn at(around: f64, height: f64) -> Location {
    let part = |value: f64| Fx::from_int((value * AWAY_CM).round() as i32);
    let level = height.cos();
    Location::new(
        part(level * around.cos()),
        part(level * around.sin()),
        part(height.sin()),
    )
}

fn led(
    sound: &Path,
    seconds: usize,
    way: impl Fn(f64) -> Location,
) -> Result<Frames, Box<dyn Error>> {
    let mut stage = Stage::new(sound, 1, ON)?;
    let ticks = seconds * TICKS_PER_SECOND;
    let mut heard = Frames::new();
    for tick in 0..ticks {
        stage.put(way(tick as f64 / ticks as f64));
        heard.extend(stage.mixer.render(&stage.world).frames);
    }
    Ok(heard)
}

fn save(folder: &Path, name: &str, frames: &[[i32; 2]]) -> Result<(), Box<dyn Error>> {
    fs::write(folder.join(name), wav::encode(RATE, frames)?)?;
    println!("{name}: {:.1} s", frames.len() as f64 / f64::from(RATE));
    Ok(())
}

fn milliseconds_a_tick(sound: &Path, levels: Levels, turns: bool) -> Result<f64, Box<dyn Error>> {
    let mut stage = Stage::new(sound, MAX_VOICES, levels)?;
    let ticks = 20 * TICKS_PER_SECOND;
    let begins = Instant::now();
    for tick in 0..ticks {
        if turns {
            stage.turn((tick * 5 % 360) as i32);
        }
        let block = stage.mixer.render(&stage.world);
        assert_eq!(block.summary.voices as usize, MAX_VOICES);
    }
    Ok(begins.elapsed().as_secs_f64() * 1000.0 / ticks as f64)
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut paths = std::env::args_os().skip(1).map(PathBuf::from);
    let (Some(sound), Some(folder)) = (paths.next(), paths.next()) else {
        return Err("give a WAV that loops and the folder to write to".into());
    };
    fs::create_dir_all(&folder)?;
    let turn = core::f64::consts::TAU;
    let round = led(&sound, 16, |share| at(share * turn * 2.0, 0.0))?;
    save(&folder, "1-twice-round-the-head-from-the-front.wav", &round)?;
    let ahead_and_behind = led(&sound, 12, |share| {
        let is_behind = (share * 6.0) as i32 % 2 == 1;
        at(if is_behind { turn / 2.0 } else { 0.0 }, 0.0)
    })?;
    save(&folder, "2-front-back-by-turns.wav", &ahead_and_behind)?;
    let over = led(&sound, 12, |share| at(0.0, (share - 0.5) * turn / 2.0))?;
    save(&folder, "3-from-below-past-the-front-to-above.wav", &over)?;
    let without = milliseconds_a_tick(&sound, Levels::FULL, true)?;
    println!("{MAX_VOICES} voices, speakers: {without:.3} ms a tick");
    for (name, turns) in [("the head still", false), ("the head turning", true)] {
        let cost = milliseconds_a_tick(&sound, ON, turns)?;
        let share = (cost - without) / LONGEST_TICK_MS * 100.0;
        println!(
            "{MAX_VOICES} voices, headphones, {name}: {cost:.3} ms a tick, {share:.2} % of {LONGEST_TICK_MS} ms more"
        );
    }
    Ok(())
}
