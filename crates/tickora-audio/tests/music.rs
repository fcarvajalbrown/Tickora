use std::sync::Arc;

use tickora_audio::{
    AudioFormat, ChangeOn, Layer, MixGraph, Mixer, Mood, MusicCue, Score, ScoreDef, SoundBank,
    SubmixDef, Surroundings,
};
use tickora_core::ecs::World;
use tickora_core::fx::Fx;

const BLOCK: usize = 800;
const BEAT: usize = 24_000;
const SECONDS: usize = 8;
const LEVEL: i32 = 1_000_000;

fn layer(sides: [i32; 2], volumes: [i32; 3]) -> Layer {
    let [left, right] = sides.map(|level| vec![level; SECONDS * 48_000].into());
    Layer {
        left,
        right,
        rate: 48_000,
        volumes: volumes.map(Fx::from_int),
    }
}

fn score(change_on: ChangeOn) -> Arc<Score> {
    let def = ScoreDef {
        change_on,
        rise_ms: 500,
        fall_ms: 2_000,
        layers: vec![layer([LEVEL, 0], [1, 1, 1]), layer([0, LEVEL], [0, 0, 1])],
        ..ScoreDef::default()
    };
    Arc::new(Score::new(def).unwrap())
}

fn play(
    mixer: &mut Mixer,
    ticks: usize,
    cue: impl Fn(usize) -> Option<(Arc<Score>, Mood)>,
) -> Vec<[i32; 2]> {
    let world = World::new();
    let mut heard = Vec::new();
    for tick in 0..ticks {
        let cue = cue(tick);
        let music = cue.as_ref().map(|(score, mood)| MusicCue {
            score,
            mood: *mood,
        });
        let around = Surroundings {
            music,
            ..Surroundings::default()
        };
        heard.extend(mixer.render_in(&world, &around).frames);
    }
    heard
}

fn mixer() -> Mixer {
    let bank = Arc::new(SoundBank::new());
    Mixer::new(AudioFormat::DEFAULT, bank, MixGraph::default()).unwrap()
}

fn hunted_between(change_on: ChangeOn, from: usize, to: usize, ticks: usize) -> Vec<[i32; 2]> {
    let score = score(change_on);
    play(&mut mixer(), ticks, |tick| {
        let is_hunted = (from..to).contains(&tick);
        let mood = if is_hunted { Mood::Hunted } else { Mood::Calm };
        Some((score.clone(), mood))
    })
}

fn first_heard(frames: &[[i32; 2]]) -> Option<usize> {
    frames.iter().position(|frame| frame[1] != 0)
}

fn largest_jump(frames: &[[i32; 2]]) -> i32 {
    let jumps = frames
        .windows(2)
        .flat_map(|pair| [0, 1].map(|side| (pair[1][side] - pair[0][side]).abs()));
    jumps.max().unwrap_or(0)
}

#[test]
fn a_hunt_brings_its_layer_in_on_the_very_sample_of_the_next_beat() {
    let heard = hunted_between(ChangeOn::Beat, 10, usize::MAX, 90);
    assert_eq!(first_heard(&heard), Some(BEAT));
    assert_eq!(heard[2 * BEAT][1], LEVEL);
    let rising = &heard[BEAT..2 * BEAT - 1];
    assert!(rising.iter().all(|frame| frame[1] < LEVEL));
}

#[test]
fn it_can_wait_for_the_bar_or_for_a_point_the_file_names() {
    let bar = hunted_between(ChangeOn::Bar, 10, usize::MAX, 150);
    assert_eq!(first_heard(&bar), Some(4 * BEAT));
    let points = vec![Fx::from_ratio(1, 10), Fx::from_ratio(7, 5)];
    let point = hunted_between(ChangeOn::Points(points), 10, usize::MAX, 150);
    let first = first_heard(&point).unwrap();
    assert!((67_200..=67_201).contains(&first), "{first}");
}

#[test]
fn the_music_calms_down_after_the_hunt_on_a_beat_and_without_a_click() {
    let heard = hunted_between(ChangeOn::Beat, 10, 120, 420);
    let loud = |sample: usize| heard[sample][1];
    let calms_at = 7 * BEAT;
    assert_eq!(loud(calms_at - 1), LEVEL);
    assert!(loud(calms_at) < LEVEL);
    assert!((loud(calms_at + 48_000) - LEVEL / 2).abs() < 100);
    assert_eq!(loud(calms_at + 96_000), 0);
    assert!(heard[calms_at..].iter().all(|frame| frame[0] == LEVEL));
    assert!(largest_jump(&heard) <= LEVEL / BEAT as i32 + 2);
}

#[test]
fn a_hunt_that_ends_before_the_beat_changes_nothing() {
    let heard = hunted_between(ChangeOn::Bar, 10, 40, 240);
    assert_eq!(first_heard(&heard), None);
}

#[test]
fn a_layer_that_was_silent_comes_in_where_the_others_are() {
    let ramp = |up: bool| -> Arc<[i32]> {
        let samples = 0..SECONDS as i32 * 48_000;
        samples.map(|at| if up { at } else { 0 }).collect()
    };
    let layer = |left: bool, volumes: [i32; 3]| Layer {
        left: ramp(left),
        right: ramp(!left),
        rate: 48_000,
        volumes: volumes.map(Fx::from_int),
    };
    let score = Arc::new(
        Score::new(ScoreDef {
            rise_ms: 100,
            layers: vec![layer(true, [1; 3]), layer(false, [0, 0, 1])],
            ..ScoreDef::default()
        })
        .unwrap(),
    );
    let heard = play(&mut mixer(), 540, |tick| {
        let mood = if tick < 30 { Mood::Calm } else { Mood::Hunted };
        Some((score.clone(), mood))
    });
    let later = &heard[120 * BLOCK..];
    assert!(later.iter().all(|[left, right]| left == right));
    let start = SECONDS * 48_000;
    assert_eq!(heard[start - 1], [start as i32 - 1; 2]);
    assert_eq!(heard[start], [0; 2]);
}

#[test]
fn other_music_waits_until_the_first_has_faded_and_silence_ends_it() {
    let scores = [score(ChangeOn::Beat), score(ChangeOn::Bar)];
    let mut mixer = mixer();
    let heard = play(&mut mixer, 420, |tick| match tick {
        0..60 => Some((scores[0].clone(), Mood::Calm)),
        60..240 => Some((scores[1].clone(), Mood::Calm)),
        _ => None,
    });
    let left = |tick: usize| heard[tick * BLOCK][0];
    assert_eq!(left(59), LEVEL);
    assert!(left(180) < LEVEL / 1_000);
    assert_eq!(left(239), LEVEL);
    assert!(heard[360 * BLOCK..].iter().all(|frame| *frame == [0; 2]));
    assert!(largest_jump(&heard) <= LEVEL / BEAT as i32 + 2);
}

#[test]
fn music_goes_through_its_own_submix() {
    let quiet = SubmixDef {
        name: "music".to_string(),
        parent: "master".to_string(),
        gain: Fx::from_ratio(1, 4),
    };
    let graph = MixGraph::new(Fx::ONE, &[quiet]).unwrap();
    let bank = Arc::new(SoundBank::new());
    let mut mixer = Mixer::new(AudioFormat::DEFAULT, bank, graph).unwrap();
    let score = score(ChangeOn::Beat);
    let heard = play(&mut mixer, 60, |_| Some((score.clone(), Mood::Calm)));
    assert_eq!(heard[59 * BLOCK], [LEVEL / 4, 0]);
}
