use std::path::Path;

use tickora_assets::Folder;
use tickora_collision::{build, stamp};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_physics::{Channel, PhysicsWorld, Placement, QueryParams, Shape};
use tickora_project::{Kinds, Level};

const ROOM: &str = include_str!("shapes.level.json");
const SOLID_ROOM: u64 = 13_832_931_412_124_494_901;

fn assets() -> Folder {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/gen/render_fixtures");
    Folder::open(root).unwrap()
}

fn level(text: &str) -> Level {
    Level::read(&Kinds::engine(), text.as_bytes()).unwrap()
}

fn cm(value: f64) -> Fx {
    Fx::from_ratio((value * 100.0) as i64, 100)
}

fn at(x: f64, y: f64, z: f64) -> Location {
    Location::new(cm(x), cm(y), cm(z))
}

fn walked_from(world: &PhysicsWorld, y: f64) -> Option<f64> {
    let player = Shape::Capsule {
        radius: cm(35.0),
        half_height: cm(80.0),
    };
    let from = Placement::at(at(-300.0, y, 82.0));
    let to = at(300.0, y, 82.0);
    let query = QueryParams::on(Channel::Characters);
    let hit = world.sweep(&player, from, to, &query).unwrap()?;
    Some(-300.0 + hit.distance.to_f64())
}

#[test]
fn a_doorway_lets_the_player_through_and_the_wall_beside_it_stops_him() {
    let built = build(&level(ROOM), &Kinds::engine(), &assets());
    assert_eq!(built.faults, []);
    assert_eq!(built.warnings, []);
    let mut world = PhysicsWorld::new();
    world.set_level(Some(built.level)).unwrap();
    assert_eq!(walked_from(&world, 50.0), None);
    let stopped = walked_from(&world, -150.0).unwrap();
    assert!((stopped + 45.0).abs() < 0.5, "{stopped}");
    let grazed = walked_from(&world, 80.0).unwrap();
    assert!((-46.0..0.0).contains(&grazed), "{grazed}");
}

#[test]
fn the_same_level_is_the_same_solid_on_every_computer() {
    let once = build(&level(ROOM), &Kinds::engine(), &assets());
    let again = build(&level(ROOM), &Kinds::engine(), &assets());
    assert_eq!(once.level.to_bytes(), again.level.to_bytes());
    assert_eq!(once.level.fingerprint(), SOLID_ROOM);
}

#[test]
fn whatever_changes_a_shape_or_a_hole_makes_the_file_again() {
    let kinds = Kinds::engine();
    let before = stamp(&level(ROOM), &kinds, &assets());
    for (from, to) in [
        ("[60, 100, 210]", "[60, 110, 210]"),
        ("\"at\": [0, 50, 0]", "\"at\": [0, 51, 0]"),
        ("\"steps\": 8", "\"steps\": 9"),
        ("\"sides\": 12", "\"sides\": 13"),
        ("\"hole\": true", "\"hole\": false"),
        ("\"stone\"", "\"wood\""),
    ] {
        assert!(ROOM.contains(from), "{from}");
        let changed = ROOM.replacen(from, to, 1);
        assert_ne!(stamp(&level(&changed), &kinds, &assets()), before, "{from}");
    }
    let painted = ROOM.replacen("\"hole\": true", "\"picture_size\": 50, \"hole\": true", 1);
    assert_eq!(stamp(&level(&painted), &kinds, &assets()), before);
}
