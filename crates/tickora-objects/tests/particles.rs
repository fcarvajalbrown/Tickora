mod support;

use support::{Closures, Game, at, level_with, read};
use tickora_core::noise::Location;
use tickora_objects::{Emitting, Hands};

fn here() -> Location {
    at(0, 0, 0)
}

fn emitter(set: &str) -> String {
    format!(
        r#"{{"id": "steam-a", "kind": "steam", "name": "Leak", "at": [0, 0, 100], "set": {{{set}}}}}"#
    )
}

fn told(game: &Game<Closures>) -> Emitting {
    game.objects.emitting(&game.world).remove(0)
}

fn acts(action: &'static str) -> Closures {
    Closures::default().with("begin", move |room, _, _| {
        let leak = room.object("Leak")?;
        room.act(&leak, action)
    })
}

fn started(set: &str, action: &'static str) -> Game<Closures> {
    let on = r#", "on": [{"when": "started", "run": "begin"}]"#;
    Game::new(level_with(on, &[&emitter(set)]), acts(action))
}

#[test]
fn one_that_is_on_at_the_start_has_always_given_off_and_one_that_is_off_never() {
    let on = told(&Game::new(read(&[&emitter("")]), Closures::default()));
    assert_eq!(on.runs, [[f64::NEG_INFINITY, f64::INFINITY]]);
    let off = emitter(r#""enabled": false"#);
    let off = told(&Game::new(read(&[&off]), Closures::default()));
    assert!(off.runs.is_empty() && off.bursts.is_empty());
}

#[test]
fn a_function_switches_it_on_and_off_and_makes_it_burst_even_while_it_is_off() {
    let mut game = started(r#""enabled": false"#, "switch_on");
    game.stay(here(), 60);
    let on = told(&game);
    assert_eq!(on.now, 1.0);
    assert_eq!(on.runs.len(), 1);
    assert!(on.runs[0][0] < 0.1 && on.runs[0][1] == f64::INFINITY);

    let mut game = started("", "switch_off");
    game.stay(here(), 60);
    let off = told(&game);
    assert_eq!(off.runs.len(), 1);
    assert!(off.runs[0][0] == f64::NEG_INFINITY && off.runs[0][1] < 0.1);

    let mut game = started(r#""enabled": false"#, "burst");
    game.stay(here(), 60);
    let burst = told(&game);
    assert!(burst.runs.is_empty());
    assert_eq!(burst.bursts.len(), 1);
    assert_eq!(game.mistakes(), [""; 0]);
}

#[test]
fn a_burst_and_the_settings_never_reach_the_hash_and_a_save_keeps_the_air() {
    let mut quiet = started("", "switch_on");
    let mut other = started(r#""amount": 3, "speed": 9, "burst": 100"#, "burst");
    for tick in 0..120 {
        quiet.step(here(), None);
        other.step(here(), None);
        assert_eq!(quiet.hash(), other.hash(), "{tick}");
    }
    let mut game = started("", "burst");
    game.stay(here(), 90);
    let saved = game.save();
    let before = told(&game);
    let mut loaded = started("", "burst");
    loaded.load(saved).unwrap();
    assert_eq!(told(&loaded), before);
    assert_eq!(loaded.hash(), game.hash());
}

#[test]
fn a_level_without_particles_keeps_no_clock_of_the_air() {
    let wall = r#"{"id": "trigger-a", "kind": "trigger", "at": [900, 0, 0]}"#;
    let mut game = Game::new(read(&[wall]), Closures::default());
    game.stay(here(), 10);
    assert!(game.objects.emitting(&game.world).is_empty());
    assert!(!format!("{:?}", game.save()).contains("airborne"));
}
