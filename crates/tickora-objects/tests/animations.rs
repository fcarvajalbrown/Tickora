mod support;

use support::{Closures, Game, at, level_with, read};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_objects::{Drawn, Hands, Kept};

const STILL: &str = r#", "starts_playing": false, "loop": false"#;

fn puppet(id: &str, set: &str) -> String {
    format!(
        r#"{{"id": "{id}", "kind": "animated_mesh", "name": "Puppet", "at": [500, 0, 0], "turn": [0, 90, 0], "set": {{"mesh": "puppet.glb"{set}}}}}"#
    )
}

fn here() -> Location {
    at(0, 0, 0)
}

fn play(set: &str, actions: &'static [&'static str]) -> Game<Closures> {
    let functions = Closures::default().with("begin", move |room, _, _| {
        let puppet = room.object("Puppet")?;
        actions.iter().try_for_each(|it| room.act(&puppet, it))
    });
    let started = r#", "on": [{"when": "started", "run": "begin"}]"#;
    Game::new(
        level_with(started, &[&puppet("animated_mesh-a", set)]),
        functions,
    )
}

fn told(game: &Game<Closures>) -> Vec<(u64, String)> {
    let happened = game.happened().into_iter();
    happened.map(|(tick, _, event)| (tick, event)).collect()
}

fn event(tick: u64, event: &str) -> (u64, String) {
    (tick, event.to_string())
}

fn drawn(game: &Game<Closures>) -> Vec<Drawn> {
    game.objects.drawn(&game.world).collect()
}

fn shares(game: &Game<Closures>) -> Vec<(String, Fx)> {
    let [puppet] = drawn(game).try_into().unwrap();
    let poses = puppet.poses.into_iter();
    poses.map(|pose| (pose.animation, pose.share)).collect()
}

#[test]
fn it_moves_from_the_start_and_two_of_the_same_are_not_in_step() {
    let level = read(&[
        &puppet(
            "animated_mesh-a",
            r#", "animation": "90_ticks", "scale": 2.5"#,
        ),
        &puppet("animated_mesh-b", r#", "animation": "90_ticks""#),
        &puppet(
            "animated_mesh-c",
            r#", "animation": "90_ticks", "starts_anywhere": false, "starts_at": 0.5"#,
        ),
    ]);
    let mut game = Game::new(level, Closures::default());
    let before = drawn(&game);
    let ticks: Vec<Fx> = before.iter().map(|it| it.poses[0].ticks).collect();
    assert_ne!(ticks[0], ticks[1]);
    assert_eq!(ticks[2], Fx::from_int(30));
    assert_eq!(before[0].file, "puppet.glb");
    assert_eq!(before[0].scale, Fx::from_int(5) / Fx::from_int(2));
    assert_eq!(before[0].at, at(500, 0, 0));
    assert_eq!(before[0].turn[1], Fx::from_int(90));
    game.stay(here(), 20);
    let after = drawn(&game);
    assert_eq!(after[2].poses[0].ticks, Fx::from_int(50));
    game.stay(here(), 70);
    assert_eq!(drawn(&game), before);
    assert_eq!(told(&game), []);
    assert_eq!(game.mistakes(), [""; 0]);
}

#[test]
fn an_animation_tells_its_marked_moment_and_its_end_and_keeps_its_last_pose() {
    for (speed, mark, end) in [(100, 29, 89), (200, 14, 44), (50, 59, 179)] {
        let set = format!(r#"{STILL}, "animation": "90_ticks", "mark": 0.5, "speed": {speed}"#);
        let mut game = play(&set, &["play"]);
        assert_eq!(drawn(&game)[0].poses[0].ticks, Fx::ZERO);
        game.stay(here(), 300);
        let wanted = [event(mark, "marked"), event(end, "finished")];
        assert_eq!(told(&game), wanted, "{speed}");
        assert_eq!(drawn(&game)[0].poses[0].ticks, Fx::from_int(90));
    }
}

#[test]
fn one_animation_goes_over_into_the_next_and_never_jumps() {
    let set = r#", "animation": "90_ticks", "animation_2": "40_ticks", "fade": 0.1"#;
    let mut game = play(set, &["play_2"]);
    let name = |name: &str| name.to_string();
    let part = |parts: i32| Fx::from_ratio(1, 6) * Fx::from_int(parts);
    game.step(here(), None);
    let found = shares(&game);
    assert_eq!(found[0], (name("90_ticks"), Fx::ONE - part(1)));
    assert_eq!(found[1], (name("40_ticks"), part(1)));
    game.stay(here(), 2);
    let found = shares(&game);
    assert_eq!(found[1], (name("40_ticks"), part(3)));
    game.stay(here(), 4);
    assert_eq!(shares(&game), [(name("40_ticks"), Fx::ONE)]);
    game.stay(here(), 40);
    assert_eq!(told(&game), [event(39, "finished_2")]);

    let mut at_once = play(r#", "animation_2": "40_ticks", "fade": 0"#, &["play_2"]);
    at_once.step(here(), None);
    assert_eq!(shares(&at_once), [(name("40_ticks"), Fx::ONE)]);
}

#[test]
fn it_can_be_stopped_asked_and_told_to_play_what_it_does_not_have() {
    let set = r#", "animation": "90_ticks", "animation_2": "40_ticks", "loop_2": true"#;
    let mut game = play(set, &["play", "play_2", "stop"]);
    game.functions = std::mem::take(&mut game.functions).with("begin", |room, _, _| {
        let puppet = room.object("Puppet")?;
        for (action, wanted) in [
            ("play", [true, false]),
            ("play_2", [false, true]),
            ("play_3", [false, true]),
            ("stop", [false, false]),
        ] {
            room.act(&puppet, action)?;
            for (reading, wanted) in ["is_playing", "is_playing_2"].into_iter().zip(wanted) {
                let answer = room.read(&puppet, reading)?;
                assert_eq!(answer, Kept::Flag(wanted), "{action} {reading}");
            }
        }
        Ok(())
    });
    game.stay(here(), 60);
    let stopped = drawn(&game);
    game.stay(here(), 30);
    assert_eq!(drawn(&game), stopped);
    assert_eq!(told(&game), []);
    let notes: Vec<&str> = game.objects.trace().map(|it| it.what.as_str()).collect();
    let wanted = r#"play_3: nothing happens, its "animation_3" is empty"#;
    assert!(notes.contains(&wanted), "{notes:?}");
}

#[test]
fn a_game_saved_in_the_middle_of_an_animation_goes_on_the_same() {
    let set = r#", "animation": "90_ticks", "animation_2": "40_ticks", "mark_2": 0.4, "speed": 70"#;
    let begin = || play(set, &["play_2"]);
    let mut game = begin();
    let mut saves = Vec::new();
    let mut hashes = Vec::new();
    for _ in 0..60 {
        saves.push(game.save());
        game.step(here(), None);
        hashes.push(game.hash());
    }
    for (after, save) in saves.into_iter().enumerate() {
        let mut loaded = begin();
        loaded.load(save).unwrap();
        for (tick, hash) in hashes.iter().enumerate().skip(after) {
            loaded.tick = tick as u64;
            loaded.step(here(), None);
            assert_eq!(loaded.hash(), *hash, "saved after {after}, at {tick}");
        }
    }
}
