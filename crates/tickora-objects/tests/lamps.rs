mod support;

use support::{Closures, Game, at, read};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_objects::{Hands, LampState, Prompt};
use tickora_play::stalker::sees;
use tickora_play::{Cell, Grid, Legend, Quarry, StalkerTuning, Temper, Tile};

const TRIGGER: &str = r#"{"id": "trigger-a", "kind": "trigger", "at": [900, 0, 0],
    "on": [{"when": "entered", "run": "dark"}]}"#;

fn lamp(kind: &str, set: &str) -> String {
    format!(
        r#"{{"id": "lamp-a", "kind": "{kind}", "name": "Lamp", "at": [0, 0, 170], "set": {{{set}}}}}"#
    )
}

fn game(objects: &[&str]) -> Game<Closures> {
    let functions = Closures::default().with("dark", |room, _, _| {
        let lamp = room.object("Lamp")?;
        room.act(&lamp, "put_out")
    });
    Game::new(read(objects), functions)
}

fn beside() -> Location {
    at(-60, 0, 0)
}

fn state(game: &Game<Closures>) -> LampState {
    *game.world.query::<LampState>()[0].1
}

fn brightness(game: &Game<Closures>) -> Fx {
    game.objects.brightness(&game.world, "lamp-a").unwrap()
}

fn creature_tuning() -> StalkerTuning {
    let temper = Temper {
        patrol_cm_per_tick: Fx::from_int(2),
        wait_ticks: 60,
        search_ticks: 240,
    };
    StalkerTuning {
        shy: temper,
        bold: temper,
        investigate_cm_per_tick: Fx::from_int(4),
        hunt_cm_per_tick: Fx::from_int(6),
        stride_cm: 80,
        catch_cm: 95,
        sight_lit_cm: 1_400,
        sight_dark_cm: 220,
        sight_cosine_squared: (1, 4),
        loud: Fx::ONE,
        turn_ticks: 10,
        prowl_picks: 3,
        drone_picks: 3,
    }
}

fn is_seen(game: &Game<Closures>, feet: Location) -> bool {
    let legend = Legend::new(&[Cell::open(b' '), Cell::wall(b'H')], b'H', 100).unwrap();
    let grid = Grid::parse(legend, "HHHHHHHHHHHHHH\nH            H\nHHHHHHHHHHHHHH").unwrap();
    let tile = |column: i32| Tile { column, row: 1 };
    let quarry = Quarry {
        at: grid.centre(tile(2)),
        lit: game.is_player_lit(feet),
    };
    let creature = grid.centre(tile(11));
    sees(&grid, &creature_tuning(), tile(10), creature, quarry)
}

#[test]
fn a_lamp_put_out_by_a_function_no_longer_lights_the_player_for_the_creature() {
    let mut game = game(&[&lamp("point_light", r#""out_sound": "puff.wav""#), TRIGGER]);
    game.step(beside(), None);
    assert!(game.is_player_lit(beside()) && is_seen(&game, beside()));
    game.step(at(900, 0, 0), None);
    game.step(at(900, 0, 0), None);
    assert_eq!(game.heard(), ["puff.wav"]);
    assert!(!game.is_player_lit(beside()) && !is_seen(&game, beside()));
    let last = game.happened().pop();
    assert_eq!(last, Some((2, "lamp-a".to_string(), "put_out".to_string())));
    assert_eq!(game.mistakes(), [""; 0]);
}

#[test]
fn light_ends_at_its_reach_at_a_wall_and_at_the_edge_of_its_cone() {
    let mut point = game(&[&lamp("point_light", r#""attenuation_radius": 300"#)]);
    assert!(point.is_player_lit(at(299, 0, 0)));
    assert!(!point.is_player_lit(at(301, 0, 0)));
    assert!(!point.is_player_lit(at(9_000_000, 9_000_000, 0)));
    point.wall = Some(100);
    assert!(!point.is_player_lit(at(150, 0, 0)));
    let spot = game(&[&lamp("spot_light", r#""fov": 60"#)]);
    for (feet, wanted) in [
        (at(300, 0, 0), true),
        (at(300, 170, 0), true),
        (at(300, 180, 0), false),
        (at(-300, 0, 0), false),
        (at(501, 0, 0), false),
    ] {
        assert_eq!(spot.is_player_lit(feet), wanted, "{feet:?}");
    }
    let without_strength = game(&[&lamp("point_light", r#""intensity": 0"#)]);
    assert!(!without_strength.is_player_lit(beside()));
}

#[test]
fn a_lamp_in_a_box_lights_nobody_beyond_it() {
    let boxed = r#""attenuation_radius": 500, "in_box": true, "box_size": [400, 200, 300]"#;
    let straight = game(&[&lamp("point_light", boxed)]);
    assert!(straight.is_player_lit(at(190, 0, 0)));
    assert!(!straight.is_player_lit(at(210, 0, 0)));
    assert!(!straight.is_player_lit(at(0, 110, 0)));
    let moved = format!(r#"{boxed}, "box_offset": [150, 0, 0]"#);
    let moved = game(&[&lamp("point_light", &moved)]);
    assert!(moved.is_player_lit(at(340, 0, 0)));
    assert!(!moved.is_player_lit(at(-60, 0, 0)));
    let turned = game(&[&lamp("point_light", &format!(r#"{boxed}, "box_turn": 90"#))]);
    assert!(turned.is_player_lit(at(0, 190, 0)));
    assert!(!turned.is_player_lit(at(190, 0, 0)));
    let off = boxed.replace("true", "false");
    assert!(game(&[&lamp("point_light", &off)]).is_player_lit(at(210, 0, 0)));
}

#[test]
fn a_lamp_fades_in_the_picture_and_counts_as_out_at_once() {
    let mut game = game(&[&lamp("point_light", r#""fade": 0.5"#), TRIGGER]);
    assert_eq!(brightness(&game), Fx::ONE);
    game.step(at(900, 0, 0), None);
    game.step(beside(), None);
    assert!(!game.is_player_lit(beside()));
    assert_eq!(state(&game).fade, 29);
    game.stay(beside(), 14);
    assert_eq!(brightness(&game), Fx::from_ratio(1, 2));
    game.stay(beside(), 40);
    assert_eq!(brightness(&game), Fx::ZERO);
}

#[test]
fn flicker_is_seen_and_changes_no_state() {
    let play = |flicker: &str| {
        let mut game = game(&[&lamp("point_light", flicker)]);
        let mut seen = Vec::new();
        for _ in 0..200 {
            game.step(beside(), None);
            seen.push(brightness(&game));
        }
        (game.hash(), seen)
    };
    let (steady, constant) = play("");
    let (wavering, seen) = play(r#""flicker": 40"#);
    assert_eq!(steady, wavering);
    assert!(constant.iter().all(|it| *it == Fx::ONE));
    let least = Fx::from_ratio(59, 100);
    assert!(seen.iter().all(|it| *it >= least && *it <= Fx::ONE));
    assert!(seen.iter().min() < Some(&Fx::from_ratio(3, 4)));
    assert!(seen.iter().max() > Some(&Fx::from_ratio(9, 10)));
}

#[test]
fn the_player_may_do_with_a_lamp_what_it_allows() {
    let offered = |by_hand: &str, lit: bool| {
        let set = format!(r#""by_hand": "{by_hand}", "lit": {lit}, "light_sound": "match.wav""#);
        let mut game = game(&[&lamp("point_light", &set)]);
        let prompt = game.prompt(beside()).map(|(_, prompt)| prompt);
        game.step(beside(), Some("lamp-a"));
        (prompt, state(&game).lit)
    };
    let light = Some(Prompt::offer("light the lamp"));
    let put_out = Some(Prompt::offer("put out the lamp"));
    assert_eq!(offered("nobody", false), (None, false));
    assert_eq!(offered("nobody", true), (None, true));
    assert_eq!(offered("light_it", false), (light.clone(), true));
    assert_eq!(offered("light_it", true), (None, true));
    assert_eq!(offered("both", false), (light, true));
    assert_eq!(offered("both", true), (put_out, false));
}

#[test]
fn a_lamp_that_is_switched_off_keeps_its_light_and_ignores_the_player() {
    let set = r#""enabled": false, "by_hand": "both""#;
    let mut game = game(&[&lamp("point_light", set)]);
    game.step(beside(), Some("lamp-a"));
    assert_eq!(game.prompt(beside()), None);
    assert!(game.is_player_lit(beside()));
}
