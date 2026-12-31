mod support;

use std::collections::BTreeMap;

use support::{Closures, Game, at, four_rooms, read};
use tickora_core::fx::Fx;
use tickora_core::noise::{Location, Noise};
use tickora_objects::{Hands, Kept, Machine, Posed};
use tickora_project::graph::GraphFile;
use tickora_project::{Kinds, Level, Saving, WhileReading};

const STILL: &str = "90_ticks";
const WALK: &str = "60_ticks";
const RUN: &str = "30_ticks";
const TICKS_OF_THE_BLEND: usize = 12;
const LEGS: &str = r#"{
  "format": "tickora-graph 0",
  "functions": {
    "legs": {
      "boxes": {
        "play-still": {"play": "90_ticks"},
        "play-walk": {"play": "60_ticks", "by_steps": true},
        "play-run": {"play": "30_ticks", "by_steps": true},
        "ask-goes": {"ask": "speed", "object": "me", "is": "at_least", "to": 20},
        "ask-stands": {"ask": "speed", "object": "me", "is": "less", "to": 10},
        "ask-fast": {"ask": "speed", "object": "me", "is": "at_least", "to": 320},
        "ask-slow": {"ask": "speed", "object": "me", "is": "less", "to": 280},
        "blend-up": {"blend": 0.2}
      },
      "wires": {
        "start": "play-still",
        "play-still": "ask-goes",
        "ask-goes.yes": "play-walk",
        "play-walk": "ask-stands",
        "ask-stands.yes": "play-still",
        "ask-stands.no": "ask-fast",
        "ask-fast.yes": "blend-up",
        "blend-up": "play-run",
        "play-run": "ask-slow",
        "ask-slow.yes": "play-walk"
      }
    },
    "chest": {
      "boxes": {
        "play-opens": {"play": "20_ticks", "loop": false},
        "play-shines": {"play": "40_ticks", "speed": 50},
        "play-shuts": {"play": "10_ticks", "loop": false},
        "ask-ended": {"ask": "animation_ended", "object": "me"},
        "check-alarm": {"check": "alarm", "is": "equal", "to": true, "missing": false}
      },
      "wires": {
        "start": "play-opens",
        "play-opens": "ask-ended",
        "ask-ended.yes": "play-shines",
        "play-shines": "check-alarm",
        "check-alarm.yes": "play-shuts"
      }
    },
    "wrong": {
      "boxes": {
        "play-a": {"play": "nowhere"},
        "ask-b": {"ask": "is_open", "object": "door-gone"}
      },
      "wires": {"start": "play-a", "play-a": "ask-b"}
    }
  }
}"#;

fn machines() -> BTreeMap<String, Machine> {
    let (file, warnings) = GraphFile::read(LEGS).unwrap();
    assert_eq!(warnings, Vec::<String>::new());
    let names = file.functions.keys();
    names
        .map(|name| (name.clone(), Machine::read(&file, name).unwrap()))
        .collect()
}

fn acting(level: Level, functions: Closures) -> Game<Closures> {
    let rules = (WhileReading::default(), Saving::default());
    Game::acting(level, Kinds::engine(), rules, machines(), functions)
}

fn beast(machine: &str) -> Level {
    let object = format!(
        r#"{{"id": "creature-a", "kind": "creature", "at": [-300, 0, 0], "set": {{"model": "beast.glb", "still_animation": "90_ticks", "state_machine": "{machine}"}}}}"#
    );
    read(&[object.as_str()])
}

fn chest(machine: &str) -> Level {
    let object = format!(
        r#"{{"id": "animated_mesh-a", "kind": "animated_mesh", "at": [0, 0, 0], "on": [{{"when": "finished", "run": "alarm"}}], "set": {{"mesh": "chest.glb", "animation": "100_ticks", "loop": false, "state_machine": "{machine}"}}}}"#
    );
    read(&[object.as_str()])
}

fn alarm() -> Closures {
    Closures::default().with("alarm", |room, _, _| room.set("alarm", Kept::Flag(true)))
}

fn poses(game: &Game<Closures>) -> Vec<Posed> {
    let mut drawn = game.objects.drawn(&game.world);
    drawn.next().unwrap().poses
}

fn now(game: &Game<Closures>) -> String {
    poses(game).pop().unwrap().animation
}

fn hunt(game: &mut Game<Closures>, tick: u32) {
    let player: Location = if tick < 900 {
        at(20_000, 0, 0)
    } else {
        at(300, 0, 0)
    };
    game.is_lit = true;
    if tick >= 900 && tick.is_multiple_of(60) {
        game.noises.push(Noise::new(player, Fx::ONE));
    }
    game.step(player, None);
}

#[test]
fn a_placed_creature_goes_from_walk_to_run_by_a_graph_and_no_hash_changes() {
    let mut with = acting(beast("legs"), Closures::default()).among(four_rooms());
    let mut without = acting(beast(""), Closures::default()).among(four_rooms());
    assert_eq!(now(&with), STILL);
    let mut seen = vec![now(&with)];
    let mut blended = 0;
    let mut runs_while_it_hunts = false;
    for tick in 0..3_000 {
        hunt(&mut with, tick);
        hunt(&mut without, tick);
        assert_eq!(with.hash(), without.hash(), "tick {tick}");
        let poses = poses(&with);
        let whole: f64 = poses.iter().map(|pose| pose.share.to_f64()).sum();
        assert!((whole - 1.0).abs() < 1e-6, "tick {tick}: {poses:?}");
        let animation = now(&with);
        blended += usize::from(poses.len() == 2);
        runs_while_it_hunts |= animation == RUN && with.creature().is_hunting;
        if seen.last() != Some(&animation) {
            seen.push(animation);
        }
        if with.objects.has_ended() {
            break;
        }
    }
    let walks_then_runs = seen.windows(2).any(|two| two == [WALK, RUN]);
    assert!(walks_then_runs && runs_while_it_hunts, "{seen:?}");
    let begun = seen.windows(2).filter(|two| two[1] == RUN).count();
    assert!(
        blended > 0 && blended <= begun * TICKS_OF_THE_BLEND,
        "{blended} {begun}"
    );
    assert_eq!(with.mistakes(), Vec::<String>::new());
}

#[test]
fn a_loaded_game_goes_on_with_the_same_hash_and_finds_its_state_again() {
    let mut whole = acting(beast("legs"), Closures::default()).among(four_rooms());
    let mut loaded = acting(beast("legs"), Closures::default()).among(four_rooms());
    let mut found_again = 0;
    for tick in 0..2_000 {
        hunt(&mut whole, tick);
        hunt(&mut loaded, tick);
        assert_eq!(whole.hash(), loaded.hash(), "tick {tick}");
        if whole.objects.has_ended() {
            break;
        }
        if tick % 50 == 20 && now(&whole) == RUN {
            assert_eq!(now(&loaded), RUN, "tick {tick}");
            found_again += 1;
        }
        if tick % 50 == 0 {
            loaded.load(loaded.save()).unwrap();
        }
    }
    assert!(found_again > 0);
}

#[test]
fn a_state_is_left_when_its_animation_ends_or_a_value_of_the_level_changes() {
    let mut game = acting(chest("chest"), alarm());
    let mut plain = acting(chest(""), alarm());
    let mut seen = vec![(0, now(&game))];
    for tick in 1..=200 {
        game.step(at(0, 0, 0), None);
        plain.step(at(0, 0, 0), None);
        assert_eq!(game.hash(), plain.hash(), "tick {tick}");
        if seen.last().unwrap().1 != now(&game) {
            seen.push((tick, now(&game)));
        }
    }
    let animations: Vec<&str> = seen.iter().map(|(_, it)| it.as_str()).collect();
    assert_eq!(animations, ["20_ticks", "40_ticks", "10_ticks"], "{seen:?}");
    assert!((20..=24).contains(&seen[1].0), "{seen:?}");
    assert!((100..=104).contains(&seen[2].0), "{seen:?}");
    let [last] = poses(&game).try_into().unwrap();
    assert_eq!(last.ticks, Fx::from_int(10));
    assert_eq!(now(&plain), "100_ticks");
}

#[test]
fn the_state_that_plays_is_told_on_every_tick_and_the_way_to_it_once() {
    let mut game = acting(chest("chest"), alarm());
    let mut told: BTreeMap<String, usize> = BTreeMap::new();
    for _ in 0..90 {
        game.step(at(0, 0, 0), None);
        let ran = game.objects.take_boxes_run();
        assert_eq!(
            ran.iter().filter(|(_, id)| id.starts_with("play")).count(),
            1
        );
        for (function, id) in ran {
            assert_eq!(function, "chest");
            *told.entry(id).or_default() += 1;
        }
    }
    assert_eq!(told["ask-ended"], 1);
    assert_eq!(told["play-opens"] + told["play-shines"], 90);
    assert!(!told.contains_key("check-alarm"));
}

#[test]
fn a_mistake_in_a_machine_is_told_once_and_a_machine_that_is_not_there_changes_nothing() {
    let mut game = acting(chest("wrong"), alarm());
    for _ in 0..30 {
        game.step(at(0, 0, 0), None);
    }
    let mistakes = game.mistakes();
    assert_eq!(mistakes.len(), 2, "{mistakes:?}");
    assert!(
        mistakes
            .iter()
            .any(|it| it.contains("no animation \"nowhere\""))
    );
    assert!(
        mistakes.iter().any(|it| it.contains("box ask-b")),
        "{mistakes:?}"
    );
    let mut missing = acting(chest("nobody"), alarm());
    let mut plain = acting(chest(""), alarm());
    for _ in 0..30 {
        missing.step(at(0, 0, 0), None);
        plain.step(at(0, 0, 0), None);
        assert_eq!(poses(&missing), poses(&plain));
    }
}
