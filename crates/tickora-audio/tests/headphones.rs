use std::sync::Arc;

use tickora_audio::component::{clear, register};
use tickora_audio::{
    Attenuation, AudioFormat, Capture, Envelope, Levels, Listener, MixGraph, Mixer, PlaySound,
    SoundBank, SoundDef, SoundEmitter, SoundId, Source, SubmixId, Surroundings, Variation,
};
use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

type Frames = Vec<[i32; 2]>;

const RATE: f64 = 48_000.0;
const SEGMENT: usize = 2_048;
const VOICES: usize = 64;

const RUSTLE: SoundId = SoundId(0);
const TONE: SoundId = SoundId(1);
const EVERYWHERE: SoundId = SoundId(2);
const KNOCK: SoundId = SoundId(3);
const KNOCK_SAMPLES: usize = 1_000;

const AHEAD: [i32; 3] = [500, 0, 0];
const BEHIND: [i32; 3] = [-500, 0, 0];
const LEFT: [i32; 3] = [0, -500, 0];
const RIGHT: [i32; 3] = [0, 500, 0];
const ABOVE: [i32; 3] = [0, 0, 500];
const BELOW: [i32; 3] = [0, 0, -500];

const ON: Levels = Levels {
    headphones: true,
    ..Levels::FULL
};

const HASH_ON_EVERY_SYSTEM: u64 = 2_563_359_256_146_206_968;

fn sound(source: Source, duration: u32, attenuation: Attenuation) -> SoundDef {
    SoundDef {
        source,
        envelope: Envelope {
            attack: 0,
            release: 0,
            duration,
        },
        variation: Variation::default(),
        attenuation,
        submix: SubmixId::MASTER,
    }
}

fn mixer() -> Mixer {
    let near = Attenuation::Linear {
        inner_radius: Fx::from_int(10_000),
        falloff_distance: Fx::from_int(100),
    };
    let hz = Fx::from_int(440);
    let mut bank = SoundBank::new();
    let sounds = [
        ("rustle", sound(Source::Noise, 0, near)),
        ("tone", sound(Source::Sine { hz }, 0, near)),
        ("everywhere", sound(Source::Noise, 0, Attenuation::None)),
        ("knock", sound(Source::Noise, KNOCK_SAMPLES as u32, near)),
    ];
    for (name, sound) in sounds {
        bank.add(name, sound).unwrap();
    }
    Mixer::new(AudioFormat::DEFAULT, Arc::new(bank), MixGraph::default())
        .unwrap()
        .ramped()
}

fn place([x, y, z]: [i32; 3]) -> Location {
    let [x, y, z] = [x, y, z].map(Fx::from_int);
    Location::new(x, y, z)
}

struct Room {
    world: World,
    ears: Entity,
    mixer: Mixer,
    head_pitch: i32,
}

impl Room {
    fn new(levels: Levels) -> Room {
        let mut world = World::new();
        world.register::<Location>();
        register(&mut world);
        let ears = world.spawn();
        world.insert(ears, Listener::default()).unwrap();
        let mut mixer = mixer();
        mixer.set_levels(levels);
        Room {
            world,
            ears,
            mixer,
            head_pitch: 0,
        }
    }

    fn sounding(sound: SoundId, at: [i32; 3], levels: Levels) -> Room {
        let mut room = Room::new(levels);
        room.add(sound, at, Fx::from_ratio(1, 4));
        room
    }

    fn add(&mut self, sound: SoundId, at: [i32; 3], gain: Fx) {
        let entity = self.world.spawn();
        self.world.insert(entity, place(at)).unwrap();
        let emitter = SoundEmitter {
            sound,
            gain,
            pitch: Fx::ONE,
            seed: 7,
        };
        self.world.insert(entity, emitter).unwrap();
    }

    fn turn(&mut self, yaw: i32) {
        self.world.get_mut::<Listener>(self.ears).unwrap().yaw = Fx::from_int(yaw);
    }

    fn hear(&mut self, ticks: usize) -> Frames {
        let around = Surroundings {
            head_pitch: Fx::from_int(self.head_pitch),
            ..Surroundings::default()
        };
        (0..ticks)
            .flat_map(|_| self.mixer.render_in(&self.world, &around).frames)
            .collect()
    }
}

fn heard(at: [i32; 3], levels: Levels) -> Frames {
    let frames = Room::sounding(RUSTLE, at, levels).hear(61);
    frames[800..].to_vec()
}

fn side(frames: &[[i32; 2]], ear: usize) -> Vec<f64> {
    frames.iter().map(|frame| f64::from(frame[ear])).collect()
}

fn band_db(samples: &[f64], hz: f64) -> f64 {
    let mut power = 0.0;
    for segment in samples.chunks_exact(SEGMENT) {
        for step in -4..=4 {
            let turn = core::f64::consts::TAU * hz * (1.0 + 0.02 * f64::from(step)) / RATE;
            let [mut real, mut imaginary] = [0.0; 2];
            for (index, sample) in segment.iter().enumerate() {
                let (sine, cosine) = (turn * index as f64).sin_cos();
                real += sample * cosine;
                imaginary += sample * sine;
            }
            power += real * real + imaginary * imaginary;
        }
    }
    10.0 * power.log10()
}

fn louder_by(one: &[[i32; 2]], other: &[[i32; 2]], hz: f64) -> f64 {
    band_db(&side(one, 0), hz) - band_db(&side(other, 0), hz)
}

fn later_by(near: &[f64], far: &[f64]) -> usize {
    let likeness = |lag: usize| -> f64 { near.iter().zip(&far[lag..]).map(|(a, b)| a * b).sum() };
    let lags = 0..60;
    lags.max_by(|a, b| likeness(*a).total_cmp(&likeness(*b)))
        .unwrap()
}

fn largest_step(frames: &[[i32; 2]]) -> i32 {
    let steps = frames
        .windows(2)
        .flat_map(|pair| [0, 1].map(|ear| (pair[1][ear] - pair[0][ear]).abs()));
    steps.max().unwrap()
}

#[test]
fn a_sound_behind_differs_from_the_same_sound_in_front_only_with_headphones_on() {
    assert_eq!(heard(AHEAD, Levels::FULL), heard(BEHIND, Levels::FULL));
    let (ahead, behind) = (heard(AHEAD, ON), heard(BEHIND, ON));
    assert_ne!(ahead, behind);
    let brighter = louder_by(&ahead, &behind, 14_000.0);
    assert!(brighter > 4.0, "{brighter}");
    let low = louder_by(&ahead, &behind, 300.0);
    assert!(low.abs() < 1.0, "{low}");
}

#[test]
fn a_sound_above_differs_from_the_same_sound_below() {
    assert_eq!(heard(ABOVE, Levels::FULL), heard(BELOW, Levels::FULL));
    let (above, below) = (heard(ABOVE, ON), heard(BELOW, ON));
    let brighter = louder_by(&above, &below, 6_500.0);
    assert!(brighter > 4.0, "{brighter}");
    let ahead = heard(AHEAD, ON);
    let notch = louder_by(&above, &ahead, 8_000.0);
    assert!(notch > 4.0, "{notch}");
}

#[test]
fn a_sound_on_one_side_is_sooner_louder_and_brighter_in_that_ear() {
    let (left, right) = (heard(LEFT, ON), heard(RIGHT, ON));
    let swapped: Frames = left.iter().map(|[a, b]| [*b, *a]).collect();
    assert_eq!(swapped, right);
    let (near, far) = (side(&right, 1), side(&right, 0));
    let late = later_by(&near, &far);
    assert!((28..=36).contains(&late), "{late}");
    let shadow = |hz: f64| band_db(&near, hz) - band_db(&far, hz);
    let (low, high) = (shadow(300.0), shadow(6_000.0));
    assert!(low < 5.0 && high > 14.0, "{low} {high}");
}

#[test]
fn turning_round_is_the_same_as_the_sound_going_behind() {
    let mut turned = Room::sounding(RUSTLE, AHEAD, ON);
    turned.turn(180);
    assert_eq!(turned.hear(10), Room::sounding(RUSTLE, BEHIND, ON).hear(10));
    let mut looking_up = Room::sounding(RUSTLE, ABOVE, ON);
    looking_up.head_pitch = 90;
    let ahead = Room::sounding(RUSTLE, AHEAD, ON).hear(10);
    assert_eq!(looking_up.hear(10), ahead);
}

#[test]
fn a_fast_turn_and_the_switch_itself_make_no_click() {
    let steady = |at: [i32; 3], levels: Levels| {
        largest_step(&Room::sounding(TONE, at, levels).hear(6)[800..])
    };
    let places = [AHEAD, BEHIND, LEFT, RIGHT];
    let still = places.map(|at| steady(at, ON).max(steady(at, Levels::FULL)));
    let still = still.into_iter().max().unwrap();

    let mut room = Room::sounding(TONE, RIGHT, ON);
    let mut frames = room.hear(1)[400..].to_vec();
    for yaw in [180, 0, 90, 270, 0, 180, 45, 200] {
        room.turn(yaw);
        frames.extend(room.hear(1));
    }
    let turning = largest_step(&frames);
    assert!(turning * 5 < still * 6, "{turning} {still}");

    let mut frames = room.hear(1);
    for levels in [Levels::FULL, ON, ON, Levels::FULL, Levels::FULL, ON] {
        room.mixer.set_levels(levels);
        frames.extend(room.hear(1));
    }
    let switching = largest_step(&frames);
    assert!(switching * 5 < still * 6, "{switching} {still}");
}

#[test]
fn a_sound_that_goes_through_the_head_makes_no_click() {
    let mut room = Room::sounding(TONE, [40, 3, 0], ON);
    let mut frames = room.hear(1)[400..].to_vec();
    let still = largest_step(&Room::sounding(TONE, RIGHT, ON).hear(6)[800..]);
    let (emitter, _) = room.world.query::<SoundEmitter>()[0];
    for x in [20, 5, 0, -5, -20, -40] {
        *room.world.get_mut::<Location>(emitter).unwrap() = place([x, 0, 0]);
        frames.extend(room.hear(1));
    }
    let passing = largest_step(&frames);
    assert!(passing * 5 < still * 6, "{passing} {still}");
}

#[test]
fn silence_stays_silence_and_comes_back_after_a_sound() {
    assert!(Room::new(ON).hear(3).iter().all(|frame| *frame == [0; 2]));
    let mut room = Room::new(ON);
    let knock = room.world.spawn();
    let play = PlaySound {
        location: place(LEFT),
        sound: KNOCK,
        gain: Fx::ONE,
        pitch: Fx::ONE,
        seed: 3,
        take: 0,
    };
    room.world.insert(knock, play).unwrap();
    let mut frames = room.hear(1);
    clear(&mut room.world);
    frames.extend(room.hear(5));
    let last_of_the_far_ear = &frames[KNOCK_SAMPLES..KNOCK_SAMPLES + 30];
    assert!(last_of_the_far_ear.iter().all(|frame| frame[1] != 0));
    let after = &frames[KNOCK_SAMPLES + 200..];
    assert!(after.iter().all(|frame| *frame == [0; 2]));
    assert_eq!(room.mixer.voices(), 0);
}

#[test]
fn a_sound_that_ends_with_the_block_rings_on_in_the_next() {
    let mut room = Room::sounding(RUSTLE, LEFT, ON);
    room.hear(2);
    let (emitter, _) = room.world.query::<SoundEmitter>()[0];
    room.world.despawn(emitter);
    let after = room.hear(2);
    assert!(after[..30].iter().all(|frame| frame[1] != 0));
    assert!(after[200..].iter().all(|frame| *frame == [0; 2]));
    assert_eq!(room.mixer.voices(), 0);
}

#[test]
fn the_most_voices_at_full_loudness_do_not_clip() {
    let clipped = |levels: Levels| {
        let mut room = Room::new(levels);
        for index in 0..VOICES as i32 {
            let ring = [[500, 0], [0, 500], [-500, 0], [0, -500]][index as usize % 4];
            room.add(RUSTLE, [ring[0], ring[1], index * 20 - 600], Fx::ONE);
        }
        let mut capture = Capture::new(AudioFormat::DEFAULT);
        for _ in 0..10 {
            capture.push(room.mixer.render(&room.world).summary);
        }
        let meters = capture.meters(0, 10).unwrap();
        assert_eq!(meters.voices, VOICES as u32);
        meters.clipped
    };
    assert!(clipped(Levels::FULL) > 0);
    assert_eq!(clipped(ON), 0);
}

#[test]
fn a_sound_without_a_place_stays_as_it_is() {
    let of = |levels: Levels| Room::sounding(EVERYWHERE, BEHIND, levels).hear(5);
    assert_eq!(of(ON), of(Levels::FULL));
}

#[test]
fn off_again_is_the_very_sound_of_a_mixer_that_never_had_them_on() {
    let mut never = Room::sounding(RUSTLE, [300, 200, 50], Levels::FULL);
    let mut once = Room::sounding(RUSTLE, [300, 200, 50], ON);
    assert_ne!(never.hear(3), once.hear(3));
    once.mixer.set_levels(Levels::FULL);
    assert_ne!(never.hear(1), once.hear(1));
    assert_eq!(never.hear(5), once.hear(5));
}

#[test]
fn headphones_give_one_hash_on_every_system() {
    let hash = || {
        let mut room = Room::sounding(RUSTLE, [300, 200, 50], ON);
        room.add(TONE, [-200, 100, -80], Fx::from_ratio(1, 3));
        let mut capture = Capture::new(AudioFormat::DEFAULT);
        for tick in 0..60 {
            room.turn(tick * 7);
            capture.push(room.mixer.render(&room.world).summary);
        }
        capture.hash(0, 60).unwrap()
    };
    assert_eq!(hash(), hash());
    assert_eq!(hash(), HASH_ON_EVERY_SYSTEM);
}
