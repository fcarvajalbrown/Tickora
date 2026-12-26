mod support;

use support::{Closures, Game, at, read};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_objects::{Hands, Shine, shine};

const TRIGGER: &str = r#"{"id": "trigger-a", "kind": "trigger", "at": [900, 0, 0],
    "on": [{"when": "entered", "run": "dark"}]}"#;

fn lamp(id: &str, kind: &str, x: i32, set: &str) -> String {
    format!(
        r#"{{"id": "{id}", "kind": "{kind}", "name": "{id}", "at": [{x}, 0, 0], "set": {{{set}}}}}"#
    )
}

fn game(objects: &[&str]) -> Game<Closures> {
    let functions = Closures::default().with("dark", |room, _, _| {
        let lamp = room.object("lamp-a")?;
        room.act(&lamp, "put_out")
    });
    Game::new(read(objects), functions)
}

fn light(game: &Game<Closures>, place: Location) -> [f64; 3] {
    let wall = game.wall;
    let is_clear = |from: Location, to: Location| {
        let is_before = |at: Location| wall.is_none_or(|x| at.x < Fx::from_int(x));
        is_before(from) == is_before(to)
    };
    let fallen = game.objects.light_at(&game.world, place, &is_clear);
    fallen.map(|part| (part.to_f64() * 1_000.0).round() / 1_000.0)
}

const YELLOW: &str = r#""color": [1, 0.5, 0.25], "intensity": 2, "attenuation_radius": 400"#;
const BLUE: &str = r#""color": [0, 0.25, 1], "attenuation_radius": 400"#;

#[test]
fn a_lamp_gives_its_colour_times_its_strength_and_less_with_distance() {
    let game = game(&[&lamp("lamp-a", "point_light", 0, YELLOW)]);
    assert_eq!(light(&game, at(0, 0, 0)), [2.0, 1.0, 0.5]);
    assert_eq!(light(&game, at(200, 0, 0)), [1.0, 0.5, 0.25]);
    assert_eq!(light(&game, at(0, 0, 300)), [0.5, 0.25, 0.125]);
    assert_eq!(light(&game, at(400, 0, 0)), [0.0; 3]);
    assert_eq!(light(&game, at(9_000_000, 9_000_000, 0)), [0.0; 3]);
}

#[test]
fn nothing_falls_behind_a_wall_or_outside_a_cone() {
    let mut point = game(&[&lamp("lamp-a", "point_light", 0, YELLOW)]);
    point.wall = Some(100);
    assert_eq!(light(&point, at(50, 0, 0)), [1.75, 0.875, 0.438]);
    assert_eq!(light(&point, at(200, 0, 0)), [0.0; 3]);
    let cone = format!(r#"{YELLOW}, "fov": 60"#);
    let spot = game(&[&lamp("lamp-a", "spot_light", 0, &cone)]);
    assert_eq!(light(&spot, at(200, 0, 0)), [1.0, 0.5, 0.25]);
    assert_eq!(light(&spot, at(-200, 0, 0)), [0.0; 3]);
    assert_eq!(light(&spot, at(0, 200, 0)), [0.0; 3]);
}

#[test]
fn two_lamps_add_up_and_one_put_out_gives_nothing() {
    let mut game = game(&[
        &lamp("lamp-a", "point_light", 0, YELLOW),
        &lamp("lamp-b", "point_light", 400, BLUE),
        TRIGGER,
    ]);
    game.step(at(200, 0, 0), None);
    assert_eq!(light(&game, at(200, 0, 0)), [1.0, 0.625, 0.75]);
    let before = game.hash();
    assert_eq!(light(&game, at(200, 0, 0)), [1.0, 0.625, 0.75]);
    assert_eq!(game.hash(), before);
    game.step(at(900, 0, 0), None);
    game.step(at(900, 0, 0), None);
    assert_eq!(light(&game, at(200, 0, 0)), [0.0, 0.125, 0.5]);
    assert_eq!(game.mistakes(), [""; 0]);
}

#[test]
fn a_lamp_that_fades_counts_by_how_far_it_has_faded() {
    let fading = format!(r#"{YELLOW}, "fade": 1"#);
    let mut game = game(&[&lamp("lamp-a", "point_light", 0, &fading), TRIGGER]);
    game.step(at(0, 0, 0), None);
    assert_eq!(light(&game, at(200, 0, 0)), [1.0, 0.5, 0.25]);
    game.step(at(900, 0, 0), None);
    game.stay(at(900, 0, 0), 30);
    let half = light(&game, at(200, 0, 0));
    assert!(half[0] > 0.4 && half[0] < 0.6, "{half:?}");
    game.stay(at(900, 0, 0), 40);
    assert_eq!(light(&game, at(200, 0, 0)), [0.0; 3]);
}

#[test]
fn a_light_the_game_carries_follows_the_same_rule() {
    let carried = Shine {
        at: at(0, 0, 100),
        color: [Fx::ONE, Fx::from_ratio(1, 2), Fx::ZERO],
        strength: Fx::from_int(4),
        reach: Fx::from_int(200),
    };
    let half = carried.falls_on(at(0, 100, 100)).map(Fx::to_f64);
    assert_eq!(half, [2.0, 1.0, 0.0]);
    assert_eq!(carried.falls_on(at(0, 200, 100)), Shine::DARK);
    let without_reach = Shine {
        reach: Fx::ZERO,
        ..carried
    };
    assert_eq!(without_reach.falls_on(at(0, 0, 100)), Shine::DARK);
    let both = shine::add(carried.falls_on(at(0, 0, 100)), [Fx::ONE; 3]);
    assert_eq!(both.map(Fx::to_f64), [5.0, 3.0, 1.0]);
}
