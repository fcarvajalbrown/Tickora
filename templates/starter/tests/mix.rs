use std::sync::Arc;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::level::Plan;
use tickora_audio::component::audio_rng;
use tickora_audio::{Levels, Mixer, VoiceEvent, wav};
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mcp::host::write_wav_at;
use tickora_mcp::{GameHost, Host, Playable};

const SEED: u64 = 1;
const TICKS: usize = 60;

const SPOKEN: &str = r#""speech": true, "subtitle": "Stay there.""#;
const NOT_SPOKEN: &str = r#""speech": false, "subtitle": "Paper moves.""#;
const WITHOUT_WORDS: &str = r#""speech": true"#;

fn room_with_a_sound(said: &str, height: i32) -> Cellar {
    let floor = r#"{"id": "mesh-a", "kind": "mesh", "at": [100, 100, 0], "set": {"mesh": "meshes/floor.glb"}}"#;
    let start = r#"{"id": "start-a", "kind": "start", "at": [100, 100, 0]}"#;
    let sound = format!(
        r#"{{"id": "sound-a", "kind": "sound", "at": [100, 100, {height}], "set": {{"sound": "audio/paper.wav", "starts_playing": true, "loop": true, {said}}}}}"#
    );
    let text = format!(r#"{{"format": "tickora-level 0", "objects": [{floor},{start},{sound}]}}"#);
    let plan = Plan::read(text.as_bytes()).unwrap_or_else(|error| panic!("{error}"));
    Cellar::new(Arc::new(plan), audio_rng(SEED))
}

fn hear(said: &str, levels: Levels) -> (Vec<[i32; 2]>, Vec<String>) {
    hear_in(room_with_a_sound(said, 150), &InputLog::new(), levels)
}

fn hear_in(room: Cellar, log: &InputLog<Command>, levels: Levels) -> (Vec<[i32; 2]>, Vec<String>) {
    let mut runner = Runner::new(room, SEED);
    let mut mixer: Mixer = Cellar::mixer();
    mixer.set_levels(levels);
    let (mut frames, mut groups) = (Vec::new(), Vec::new());
    for _ in 0..TICKS {
        runner.step(log);
        let block = Cellar::sound(&mut mixer, runner.sim());
        for event in &block.events {
            if let VoiceEvent::Start(start) = event {
                groups.push(mixer.graph().name(start.submix).unwrap().to_string());
            }
        }
        frames.extend(block.frames);
    }
    (frames, groups)
}

fn is_silent(frames: &[[i32; 2]]) -> bool {
    frames.iter().all(|frame| *frame == [0, 0])
}

#[test]
fn a_sound_with_spoken_words_is_a_voice_and_every_other_sound_is_an_effect() {
    assert!(Cellar::mixer().graph().id("music").is_some());
    for said in [NOT_SPOKEN, WITHOUT_WORDS] {
        let (_, groups) = hear(said, Levels::FULL);
        assert!(!groups.is_empty() && groups.iter().all(|group| group == "sfx"));
    }
    let (_, groups) = hear(SPOKEN, Levels::FULL);
    assert!(groups.iter().any(|group| group == "voices"), "{groups:?}");
}

#[test]
fn the_host_of_an_agent_replays_the_starter_with_the_sliders_given() {
    let mut host = GameHost::<Cellar>::new(SEED);
    for _ in 0..TICKS {
        host.step(&[]).unwrap();
    }
    let replayed = |levels: Levels| {
        let mut bytes = Vec::new();
        write_wav_at(&host, levels, 0, host.tick(), &mut bytes).unwrap();
        bytes.split_off(wav::HEADER_BYTES)
    };
    let no_effects = Levels {
        effects: 0,
        ..Levels::FULL
    };
    assert!(replayed(Levels::FULL).iter().any(|byte| *byte != 0));
    assert!(replayed(no_effects).iter().all(|byte| *byte == 0));
}

#[test]
fn the_sliders_change_their_own_sounds_and_no_others() {
    let no_effects = Levels {
        effects: 0,
        ..Levels::FULL
    };
    let no_voices = Levels {
        voices: 0,
        ..Levels::FULL
    };
    let no_music = Levels {
        music: 0,
        ..Levels::FULL
    };
    let (plain, _) = hear(NOT_SPOKEN, Levels::FULL);
    assert!(!is_silent(&plain));
    assert_eq!(hear(NOT_SPOKEN, no_voices).0, plain);
    assert_eq!(hear(NOT_SPOKEN, no_music).0, plain);
    assert!(is_silent(&hear(NOT_SPOKEN, no_effects).0));
    let (spoken, _) = hear(SPOKEN, Levels::FULL);
    assert!(!is_silent(&hear(SPOKEN, no_effects).0));
    assert_ne!(hear(SPOKEN, no_voices).0, spoken);
}

#[test]
fn with_headphones_on_a_sound_overhead_changes_as_the_player_looks_up() {
    let said = format!(r#"{NOT_SPOKEN}, "reach": 1200"#);
    let looking = |pitch: i32, headphones: bool| {
        let mut log = InputLog::new();
        log.push(0, Command::Look { yaw: 0, pitch });
        let levels = Levels {
            headphones,
            ..Levels::FULL
        };
        hear_in(room_with_a_sound(&said, 600), &log, levels).0
    };
    assert!(!is_silent(&looking(0, false)));
    assert_eq!(looking(0, false), looking(6_000, false));
    assert_ne!(looking(0, true), looking(0, false));
    assert_ne!(looking(0, true), looking(6_000, true));
}
