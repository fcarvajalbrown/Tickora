use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use tickora_audio::component::{self, audio_rng};
use tickora_audio::format::FULL_SCALE;
use tickora_audio::listen::decay::ring_seconds;
use tickora_audio::{
    Attenuation, AudioFormat, ChangeOn, Echo, Envelope, Layer, Listener, MixGraph, Mixer, Mood,
    MusicCue, Score, ScoreDef, SoundBank, SoundDef, SoundId, Source, SubmixId, Surroundings,
    TakeHistory, Variation, wav,
};
use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

type Frames = Vec<[i32; 2]>;

const RATE: u32 = 48_000;
const TICKS_PER_SECOND: usize = 60;
const BEAT: usize = 32_000;
const BEATS: usize = 32;
const LONGEST_TICK_MS: f64 = 33.0;

const SMALL_ROOM: Echo = room(400, 60, 40, 0);
const HALL: Echo = room(1_800, 30, 45, 20);
const CAVE: Echo = room(4_500, 15, 60, 45);

const fn room(ring_ms: u32, dullness: i64, amount: i64, delay_ms: u32) -> Echo {
    Echo {
        ring_ms,
        dullness: Fx::from_raw((dullness << 32) / 100),
        amount: Fx::from_raw((amount << 32) / 100),
        delay_ms,
        fade_ms: 1_000,
    }
}

struct Stage {
    bank: Arc<SoundBank>,
    mixer: Mixer,
    world: World,
    takes: TakeHistory,
}

impl Stage {
    fn new(sounds: &Path, names: &[&str]) -> Result<Stage, Box<dyn Error>> {
        let mut bank = SoundBank::new();
        for name in names {
            let recording = wav::read_recording(&fs::read(sounds.join(format!("{name}.wav")))?)?;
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
            bank.add(name, sound)?;
        }
        let bank = Arc::new(bank);
        let mixer = Mixer::new(AudioFormat::DEFAULT, bank.clone(), MixGraph::default())?;
        let mut world = World::new();
        world.register::<Location>();
        component::register(&mut world);
        let ears = world.spawn();
        world.insert(ears, Listener::default())?;
        Ok(Stage {
            bank,
            mixer: mixer.ramped(),
            world,
            takes: TakeHistory::new(),
        })
    }

    fn tick(
        &mut self,
        play: Option<(u32, i32)>,
        around: &Surroundings,
    ) -> Result<Frames, Box<dyn Error>> {
        component::clear(&mut self.world);
        if let Some((sound, away_cm)) = play {
            let at = Location::new(Fx::from_int(away_cm), Fx::ZERO, Fx::ZERO);
            let (world, rng) = (&mut self.world, &mut audio_rng(1));
            component::play(world, &self.bank, rng, &mut self.takes, SoundId(sound), at)?;
        }
        Ok(self.mixer.render_in(&self.world, around).frames)
    }
}

fn save(folder: &Path, name: &str, frames: &[[i32; 2]]) -> Result<(), Box<dyn Error>> {
    fs::write(folder.join(name), wav::encode(RATE, frames)?)?;
    println!("{name}: {:.1} s", frames.len() as f64 / f64::from(RATE));
    Ok(())
}

fn steps_through_three_rooms(sounds: &Path) -> Result<Frames, Box<dyn Error>> {
    let mut stage = Stage::new(sounds, &["step_walk_1", "step_walk_2", "step_walk_3"])?;
    let mut heard = Frames::new();
    for tick in 0..24 * TICKS_PER_SECOND {
        let echo = match tick / TICKS_PER_SECOND {
            0..5 => None,
            5..10 => Some(SMALL_ROOM),
            10..15 => Some(HALL),
            15..20 => Some(CAVE),
            _ => None,
        };
        let walks = tick % 32 == 0 && tick < 22 * TICKS_PER_SECOND;
        let play = walks.then_some(((tick / 32 % 3) as u32, 150));
        let around = Surroundings {
            echo,
            ..Surroundings::default()
        };
        heard.extend(stage.tick(play, &around)?);
    }
    Ok(heard)
}

fn a_creature_near_and_far(sounds: &Path, echo: Option<Echo>) -> Result<Frames, Box<dyn Error>> {
    let mut stage = Stage::new(sounds, &["creature_alert"])?;
    let mut heard = Frames::new();
    for tick in 0..14 * TICKS_PER_SECOND {
        let play = match tick {
            0 => Some((0, 200)),
            420 => Some((0, 2_400)),
            _ => None,
        };
        let around = Surroundings {
            echo,
            ..Surroundings::default()
        };
        heard.extend(stage.tick(play, &around)?);
    }
    Ok(heard)
}

fn layer(volumes: [i64; 3], sound: impl Fn(usize) -> f64) -> Layer {
    let samples = (0..BEAT * BEATS).map(|at| (sound(at) * f64::from(FULL_SCALE)) as i32);
    let samples: Arc<[i32]> = samples.collect();
    Layer {
        left: samples.clone(),
        right: samples,
        rate: RATE,
        volumes: volumes.map(|percent| Fx::from_ratio(percent, 100)),
    }
}

fn hum(at: usize, hertz: f64) -> f64 {
    let whole = (BEAT * BEATS) as f64;
    let turns = (hertz * whole / f64::from(RATE)).round();
    libm::sin(std::f64::consts::TAU * turns * at as f64 / whole)
}

fn thump(at: usize, every: usize, hertz: f64) -> f64 {
    let since = (at % every) as f64 / f64::from(RATE);
    libm::sin(std::f64::consts::TAU * hertz * since) * libm::exp(-9.0 * since)
}

fn a_hunt_in_the_music(sounds: &Path) -> Result<Frames, Box<dyn Error>> {
    let score = Arc::new(Score::new(ScoreDef {
        beats_per_minute: Fx::from_int(90),
        change_on: ChangeOn::Beat,
        rise_ms: 700,
        layers: vec![
            layer([100, 100, 60], |at| {
                0.06 * (hum(at, 55.0) + hum(at, 82.5) + 0.5 * hum(at, 116.5))
            }),
            layer([0, 100, 100], |at| 0.15 * thump(at, BEAT * 2, 62.0)),
            layer([0, 0, 100], |at| {
                0.18 * thump(at, BEAT / 2, 93.0) + 0.03 * hum(at, 233.0)
            }),
        ],
        ..ScoreDef::default()
    })?);
    let mut stage = Stage::new(sounds, &["creature_alert"])?;
    let mut heard = Frames::new();
    for tick in 0..45 * TICKS_PER_SECOND {
        let mood = match tick / TICKS_PER_SECOND {
            8..14 | 26..31 => Mood::Searched,
            14..26 => Mood::Hunted,
            _ => Mood::Calm,
        };
        let play = (tick == 14 * TICKS_PER_SECOND).then_some((0, 600));
        let around = Surroundings {
            echo: Some(HALL),
            music: Some(MusicCue {
                score: &score,
                mood,
            }),
            ..Surroundings::default()
        };
        heard.extend(stage.tick(play, &around)?);
    }
    Ok(heard)
}

fn measured_ring(sounds: &Path, echo: Echo) -> Result<f64, Box<dyn Error>> {
    let mut wet = Stage::new(sounds, &["step_walk_1"])?;
    let mut dry = Stage::new(sounds, &["step_walk_1"])?;
    let around = Surroundings {
        echo: Some(echo),
        ..Surroundings::default()
    };
    let mut tail = Vec::new();
    for tick in 0..12 * TICKS_PER_SECOND {
        let play = (tick == 0).then_some((0, 150));
        let with = wet.tick(play, &around)?;
        let without = dry.tick(play, &Surroundings::default())?;
        tail.extend(
            with.iter()
                .zip(without)
                .map(|(a, b)| f64::from(a[0] - b[0])),
        );
    }
    Ok(ring_seconds(&tail).unwrap_or(0.0))
}

fn milliseconds_a_tick(
    sounds: &Path,
    echo: impl Fn(usize) -> Option<Echo>,
) -> Result<f64, Box<dyn Error>> {
    let mut stage = Stage::new(sounds, &["step_walk_1"])?;
    let ticks = 60 * TICKS_PER_SECOND;
    let begins = Instant::now();
    for tick in 0..ticks {
        let around = Surroundings {
            echo: echo(tick),
            ..Surroundings::default()
        };
        stage.tick((tick % 32 == 0).then_some((0, 150)), &around)?;
    }
    Ok(begins.elapsed().as_secs_f64() * 1000.0 / ticks as f64)
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut folders = std::env::args_os().skip(1).map(PathBuf::from);
    let (Some(sounds), Some(folder)) = (folders.next(), folders.next()) else {
        return Err("give the folder with the sounds and the folder to write to".into());
    };
    fs::create_dir_all(&folder)?;
    let steps = steps_through_three_rooms(&sounds)?;
    save(&folder, "1-steps-no-echo-room-hall-cave.wav", &steps)?;
    let dry = a_creature_near_and_far(&sounds, None)?;
    save(&folder, "2-creature-near-and-far-no-echo.wav", &dry)?;
    let wet = a_creature_near_and_far(&sounds, Some(HALL))?;
    save(&folder, "3-creature-near-and-far-hall.wav", &wet)?;
    let hunt = a_hunt_in_the_music(&sounds)?;
    save(&folder, "4-music-calm-searched-hunted-calm.wav", &hunt)?;
    for (name, echo) in [("room", SMALL_ROOM), ("hall", HALL), ("cave", CAVE)] {
        let asked = f64::from(echo.ring_ms) / 1000.0;
        let measured = measured_ring(&sounds, echo)?;
        println!("{name}: asked for {asked} s, a footstep rings for {measured:.2} s");
    }
    let none = milliseconds_a_tick(&sounds, |_| None)?;
    let one = milliseconds_a_tick(&sounds, |_| Some(HALL))?;
    let two = milliseconds_a_tick(&sounds, |tick| {
        Some(if tick / 60 % 2 == 0 { HALL } else { CAVE })
    })?;
    for (name, cost) in [("one zone", one - none), ("two while changing", two - none)] {
        let share = cost / LONGEST_TICK_MS * 100.0;
        println!("{name}: {cost:.4} ms a tick, {share:.2} % of {LONGEST_TICK_MS} ms");
    }
    Ok(())
}
