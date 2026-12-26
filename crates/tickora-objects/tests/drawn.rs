mod support;

use support::{Closures, Game, at, read};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_objects::Drawn;

const DOOR: &str = r#"{"id": "door-a", "kind": "door", "at": [1000, 0, 0], "set": {"model": "leaf.glb", "frame": "frame.glb", "leaves": "both", "width": 200, "opens_to": 90}}"#;
const KEY: &str = r#"{"id": "key-a", "kind": "key", "at": [80, 0, 170], "turn": [0, 45, 0], "set": {"model": "key.glb"}}"#;
const LAMP: &str = r#"{"id": "point_light-a", "kind": "point_light", "at": [0, 500, 180], "set": {"model": "lamp.glb", "glow": "glow.glb", "lit": false, "by_hand": "both"}}"#;
const TRIGGER: &str = r#"{"id": "trigger-a", "kind": "trigger", "at": [0, 900, 0]}"#;

fn here() -> Location {
    at(0, 0, 0)
}

fn drawn(game: &Game<Closures>, id: &str) -> Vec<Drawn> {
    let all = game.objects.drawn(&game.world);
    all.filter(|part| part.id == id).collect()
}

fn files(parts: &[Drawn]) -> Vec<&str> {
    parts.iter().map(|part| part.file.as_str()).collect()
}

fn is_near(at: Location, [x, y]: [i32; 2]) -> bool {
    let away = |one: Fx, other: i32| (one - Fx::from_int(other)).abs() < Fx::ONE;
    away(at.x, x) && away(at.y, y)
}

#[test]
fn both_leaves_hang_at_their_hinges_and_swing_away_from_the_front() {
    let mut game = Game::new(read(&[DOOR]), Closures::default());
    let shut = drawn(&game, "door-a");
    assert_eq!(files(&shut), ["frame.glb", "leaf.glb", "leaf.glb"]);
    assert_eq!(shut[0].at, at(1_000, 0, 0));
    assert!(is_near(shut[1].at, [1_000, 100]) && is_near(shut[2].at, [1_000, -100]));
    assert_eq!(shut[1].turn[1], Fx::ZERO);
    assert_eq!(shut[2].turn[1], Fx::from_int(180));
    game.step(here(), Some("door-a"));
    game.stay(here(), 120);
    let open = drawn(&game, "door-a");
    assert_eq!((open[1].at, open[2].at), (shut[1].at, shut[2].at));
    assert_eq!(open[1].turn[1], Fx::from_int(-90));
    assert_eq!(open[2].turn[1], Fx::from_int(270));
}

#[test]
fn a_taken_key_is_gone_and_a_lamp_glows_only_while_it_is_lit() {
    let mut game = Game::new(read(&[KEY, LAMP, TRIGGER]), Closures::default());
    let key = drawn(&game, "key-a");
    assert_eq!(files(&key), ["key.glb"]);
    assert_eq!(key[0].turn, [Fx::ZERO, Fx::from_int(45), Fx::ZERO]);
    game.step(here(), Some("key-a"));
    assert_eq!(drawn(&game, "key-a"), []);
    assert_eq!(files(&drawn(&game, "point_light-a")), ["lamp.glb"]);
    game.step(here(), Some("point_light-a"));
    let lit = drawn(&game, "point_light-a");
    assert_eq!(files(&lit), ["lamp.glb", "glow.glb"]);
    assert_eq!((lit[0].glow, lit[1].glow), (None, Some(Fx::ONE)));
    assert_eq!(drawn(&game, "trigger-a"), []);
}
