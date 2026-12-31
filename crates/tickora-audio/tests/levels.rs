use std::sync::Arc;

use tickora_audio::component::register;
use tickora_audio::graph::{EFFECTS, MASTER, VOICES};
use tickora_audio::music::MUSIC;
use tickora_audio::{
    Attenuation, AudioFormat, Echo, Envelope, Layer, Levels, Listener, MixGraph, Mixer, Mood,
    MusicCue, PlaySound, Score, ScoreDef, SoundBank, SoundDef, SoundId, Source, SubmixDef,
    SubmixId, Surroundings, Variation,
};
use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

const TICKS: usize = 60;

fn graph() -> MixGraph {
    let groups = [MUSIC, EFFECTS, VOICES].map(|name| SubmixDef {
        name: name.to_string(),
        parent: MASTER.to_string(),
        gain: Fx::ONE,
    });
    MixGraph::new(Fx::ONE, &groups).unwrap()
}

fn tone(hz: i32, submix: SubmixId) -> SoundDef {
    SoundDef {
        source: Source::Sine {
            hz: Fx::from_int(hz),
        },
        envelope: Envelope {
            attack: 24,
            release: 240,
            duration: 960_000,
        },
        variation: Variation::default(),
        attenuation: Attenuation::Linear {
            inner_radius: Fx::from_int(200),
            falloff_distance: Fx::from_int(2_000),
        },
        submix,
    }
}

fn score() -> Arc<Score> {
    let side: Arc<[i32]> = vec![500_000; 96_000].into();
    let layer = Layer {
        left: side.clone(),
        right: side,
        rate: 48_000,
        volumes: [Fx::ONE; 3],
    };
    let def = ScoreDef {
        layers: vec![layer],
        ..ScoreDef::default()
    };
    Arc::new(Score::new(def).unwrap())
}

#[derive(Clone, Copy)]
struct Heard {
    effect: bool,
    voice: bool,
    music: bool,
}

const EVERYTHING: Heard = Heard {
    effect: true,
    voice: true,
    music: true,
};

fn hear(graph: MixGraph, levels: Option<Levels>, wanted: Heard) -> Vec<[i32; 2]> {
    let submix = |name: &str| graph.id(name).unwrap_or(SubmixId::MASTER);
    let mut bank = SoundBank::new();
    bank.add("effect", tone(220, submix(EFFECTS))).unwrap();
    bank.add("voice", tone(330, submix(VOICES))).unwrap();
    let mut world = World::new();
    world.register::<Location>();
    register(&mut world);
    let ears = world.spawn();
    world.insert(ears, Listener::default()).unwrap();
    let plays = [(SoundId(0), wanted.effect), (SoundId(1), wanted.voice)];
    for (sound, _) in plays.into_iter().filter(|(_, is_wanted)| *is_wanted) {
        let play = world.spawn();
        let sound = PlaySound {
            location: Location::new(Fx::from_int(300), Fx::ZERO, Fx::ZERO),
            sound,
            gain: Fx::from_ratio(1, 4),
            pitch: Fx::ONE,
            seed: 7,
            take: 0,
        };
        world.insert(play, sound).unwrap();
    }
    let mut mixer = Mixer::new(AudioFormat::DEFAULT, Arc::new(bank), graph).unwrap();
    if let Some(levels) = levels {
        mixer.set_levels(levels);
    }
    let score = score();
    let around = Surroundings {
        echo: Some(Echo::default()),
        music: wanted.music.then_some(MusicCue {
            score: &score,
            mood: Mood::Calm,
        }),
        ..Surroundings::default()
    };
    (0..TICKS)
        .flat_map(|_| mixer.render_in(&world, &around).frames)
        .collect()
}

fn with(levels: Levels) -> Vec<[i32; 2]> {
    hear(graph(), Some(levels), EVERYTHING)
}

#[test]
fn full_volume_is_bit_for_bit_the_sound_without_groups() {
    let ungrouped = hear(MixGraph::default(), None, EVERYTHING);
    assert!(ungrouped.iter().any(|frame| *frame != [0, 0]));
    assert_eq!(hear(graph(), None, EVERYTHING), ungrouped);
    assert_eq!(with(Levels::FULL), ungrouped);
}

#[test]
fn each_slider_at_zero_silences_its_own_group_and_leaves_the_others() {
    let without = |effect, voice, music| {
        let wanted = Heard {
            effect,
            voice,
            music,
        };
        hear(graph(), None, wanted)
    };
    let effects = Levels {
        effects: 0,
        ..Levels::FULL
    };
    assert_eq!(with(effects), without(false, true, true));
    let voices = Levels {
        voices: 0,
        ..Levels::FULL
    };
    assert_eq!(with(voices), without(true, false, true));
    let music = Levels {
        music: 0,
        ..Levels::FULL
    };
    assert_eq!(with(music), without(true, true, false));
}

#[test]
fn half_a_slider_is_a_quarter_of_the_loudness() {
    let only_music = Heard {
        effect: false,
        voice: false,
        music: true,
    };
    let half = Levels {
        music: 5,
        ..Levels::FULL
    };
    let full = hear(graph(), None, only_music);
    let quiet = hear(graph(), Some(half), only_music);
    let loudest = |frames: &[[i32; 2]]| frames.iter().map(|frame| frame[0].abs()).max().unwrap();
    assert!(loudest(&full) > 0);
    assert!((loudest(&quiet) - loudest(&full) / 4).abs() <= 1);
}
