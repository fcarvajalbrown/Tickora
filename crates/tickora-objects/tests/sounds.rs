mod support;

use support::{Closures, Game, at, level_with};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_objects::{Hands, SoundState};
use tickora_project::Hundredths;

fn sound(file: &str, set: &str) -> String {
    format!(
        r#"{{"id": "sound-a", "kind": "sound", "name": "Song", "at": [500, 0, 100], "set": {{"sound": "{file}"{set}}}}}"#
    )
}

fn here() -> Location {
    at(0, 0, 0)
}

fn play(file: &str, set: &str, actions: &'static [&'static str]) -> Game<Closures> {
    let functions = Closures::default()
        .with("begin", move |room, _, _| {
            let song = room.object("Song")?;
            actions.iter().try_for_each(|it| room.act(&song, it))
        })
        .with("stop", |room, _, _| {
            let song = room.object("Song")?;
            room.act(&song, "stop")
        });
    let started = r#", "on": [{"when": "started", "run": "begin"}]"#;
    Game::new(level_with(started, &[&sound(file, set)]), functions)
}

fn told(game: &Game<Closures>) -> Vec<(u64, String)> {
    let happened = game.happened().into_iter();
    happened.map(|(tick, _, event)| (tick, event)).collect()
}

fn event(tick: u64, event: &str) -> (u64, String) {
    (tick, event.to_string())
}

#[test]
fn a_sound_finishes_after_its_length_and_a_missing_one_after_a_second() {
    for (file, last) in [("90_ticks.wav", 90), ("missing.wav", 60)] {
        let mut game = play(file, "", &["play"]);
        game.stay(here(), 200);
        let wanted = [event(0, "started"), event(last, "finished")];
        assert_eq!(told(&game), wanted, "{file}");
        assert_eq!(game.objects.playing(&game.world).count(), 0);
        assert_eq!(game.mistakes(), [""; 0]);
    }
}

#[test]
fn a_sound_is_listed_for_as_many_ticks_as_it_lasts() {
    for (file, ticks) in [("1_ticks.wav", 1), ("90_ticks.wav", 90)] {
        let mut game = play(file, "", &["play"]);
        let listed = (0..200).filter(|_| {
            game.step(here(), None);
            game.objects.playing(&game.world).count() == 1
        });
        assert_eq!(listed.count(), ticks, "{file}");
    }
}

#[test]
fn the_creature_hears_a_sound_at_its_start_and_once_a_second() {
    for (loudness, wanted) in [(0, vec![]), (40, vec![0, 60, 120])] {
        let set = format!(r#", "loudness": {loudness}, "starts_playing": true"#);
        let mut game = play("150_ticks.wav", &set, &[]);
        let mut heard = Vec::new();
        for tick in 0..300 {
            game.step(here(), None);
            for noise in game.objects.noises() {
                assert_eq!(noise.location, at(500, 0, 100));
                assert_eq!(noise.loudness, Fx::from_int(loudness) / Fx::from_int(100));
                heard.push(tick);
            }
        }
        assert_eq!(heard, wanted);
    }
}

#[test]
fn a_loop_never_finishes_and_a_stopped_sound_does_not_either() {
    let mut looped = play(
        "10_ticks.wav",
        r#", "loop": true, "starts_playing": true"#,
        &[],
    );
    looped.stay(here(), 500);
    assert_eq!(told(&looped), [event(0, "started")]);
    let shown = looped.objects.playing(&looped.world).next().unwrap();
    assert_eq!((shown.id, shown.file), ("sound-a", "10_ticks.wav"));
    assert_eq!((shown.volume, shown.reach), (Fx::ONE, Fx::from_int(1_000)));
    assert!(shown.is_loop && shown.ticks_played == 500);

    let mut stopped = play("90_ticks.wav", "", &["play"]);
    stopped.functions = std::mem::take(&mut stopped.functions).with("begin", |room, _, _| {
        let song = room.object("Song")?;
        room.act(&song, "play")?;
        room.after(Hundredths::new(50).unwrap(), "stop")
    });
    stopped.stay(here(), 200);
    assert_eq!(told(&stopped), [event(0, "started")]);
    let mut silent = play("90_ticks.wav", "", &["play", "stop"]);
    silent.stay(here(), 200);
    assert_eq!(told(&silent), []);
}

#[test]
fn a_sound_played_again_the_moment_it_is_over_has_finished_each_time() {
    for (file, length) in [("1_ticks.wav", 1), ("90_ticks.wav", 90)] {
        let mut game = play(file, "", &[]);
        game.functions = std::mem::take(&mut game.functions).with("begin", move |room, _, _| {
            let song = room.object("Song")?;
            room.act(&song, "play")?;
            room.after(Hundredths::new(length * 100 / 60).unwrap(), "begin")
        });
        game.stay(here(), 4 * length as u32);
        let length = length as u64;
        let mut wanted = vec![event(0, "started")];
        for tick in [length, 2 * length, 3 * length] {
            wanted.extend([event(tick, "finished"), event(tick, "started")]);
        }
        assert_eq!(told(&game), wanted, "{file}");
    }
}

#[test]
fn a_sound_stopped_once_it_is_over_has_finished_and_one_tick_before_has_not() {
    for (seconds, wanted) in [
        (Hundredths::new(148).unwrap(), vec![event(0, "started")]),
        (
            Hundredths::new(150).unwrap(),
            vec![event(0, "started"), event(90, "finished")],
        ),
    ] {
        let mut game = play("90_ticks.wav", "", &[]);
        game.functions = std::mem::take(&mut game.functions).with("begin", move |room, _, _| {
            let song = room.object("Song")?;
            room.act(&song, "play")?;
            room.after(seconds, "stop")
        });
        game.stay(here(), 200);
        assert_eq!(told(&game), wanted);
    }
}

#[test]
fn a_sound_that_is_switched_off_is_silent_and_goes_on_from_there() {
    let mut game = play("90_ticks.wav", r#", "starts_playing": true"#, &[]);
    game.functions = std::mem::take(&mut game.functions)
        .with("begin", |room, _, _| {
            room.after(Hundredths::new(50).unwrap(), "off")?;
            room.after(Hundredths::whole(2), "on")
        })
        .with("off", |room, _, _| {
            let song = room.object("Song")?;
            room.act(&song, "switch_off")
        })
        .with("on", |room, _, _| {
            let song = room.object("Song")?;
            room.act(&song, "switch_on")
        });
    game.stay(here(), 60);
    assert_eq!(game.objects.playing(&game.world).count(), 0);
    let held = *game.world.query::<SoundState>()[0].1;
    assert!(held.playing && held.ticks_played == 30);
    game.stay(here(), 200);
    assert_eq!(told(&game), [event(0, "started"), event(180, "finished")]);
}

#[test]
fn saving_and_loading_a_sound_on_every_tick_changes_nothing() {
    let play = |with_loads: bool| {
        let mut game = play("90_ticks.wav", r#", "loudness": 10"#, &["play"]);
        let mut hashes = Vec::new();
        for _ in 0..200 {
            game.step(here(), None);
            hashes.push((game.hash(), game.objects.noises().len()));
            if with_loads {
                game.load(game.save()).unwrap();
            }
        }
        hashes
    };
    assert_eq!(play(true), play(false));
}

#[test]
fn the_words_of_a_sound_are_read_while_it_plays_and_where_it_is_heard() {
    let near = at(400, 0, 100);
    let ticks_read = |file: &str, set: &str, ear: Location| {
        let set = format!(r#", "starts_playing": true, "reach": 200{set}"#);
        let mut game = play(file, &set, &[]);
        let read = (0..600).filter(|_| {
            game.step(here(), None);
            let mut playing = game.objects.playing(&game.world);
            playing.any(|it| it.is_read_at(ear))
        });
        read.count()
    };
    let said = r#", "subtitle": "Come here.""#;
    assert_eq!(ticks_read("90_ticks.wav", said, near), 90);
    assert_eq!(ticks_read("90_ticks.wav", said, here()), 0);
    assert_eq!(ticks_read("90_ticks.wav", "", near), 0);
    let around = format!(r#"{said}, "loop": true"#);
    assert_eq!(ticks_read("90_ticks.wav", &around, near), 300);
}
