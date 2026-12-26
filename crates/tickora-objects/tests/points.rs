mod support;

use std::collections::BTreeSet;

use support::{Closures, Game, at, read};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_objects::DoorState;
use tickora_objects::way::{Person, Solids};
use tickora_physics::{BodySetup, CollisionLevel, Placed, Placement, Shape};

fn solids(blocks: &[(Location, Location)]) -> Solids {
    let shapes = blocks.iter().map(|(middle, half)| Placed {
        shape: Shape::Box { half: *half },
        place: Placement::at(*middle),
    });
    let rooms = vec![BodySetup::fixed(shapes.collect())];
    Solids::new(CollisionLevel::default(), rooms, Person::default())
}

fn wall(x: i32) -> [(Location, Location); 2] {
    [-232, 232].map(|y| (at(x, y, 150), at(5, 167, 150)))
}

fn four_rooms() -> Solids {
    let mut blocks = vec![(at(600, 0, -10), at(1_000, 400, 10))];
    for x in [0, 400, 800] {
        blocks.extend(wall(x));
    }
    blocks.extend([-405, 405].map(|y| (at(600, y, 150), at(1_000, 5, 150))));
    blocks.extend([-405, 1_605].map(|x| (at(x, 0, 150), at(5, 400, 150))));
    solids(&blocks)
}

fn door(id: &str, x: i32, set: &str) -> String {
    format!(
        r#"{{"id": "{id}", "kind": "door", "at": [{x}, 0, 0], "set": {{"model": "door.glb"{set}}}}}"#
    )
}

fn creature(id: &str, at: [i32; 3]) -> String {
    format!(r#"{{"id": "{id}", "kind": "creature", "at": {at:?}}}"#)
}

fn open(objects: &[String]) -> Game<Closures> {
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    Game::new(read(&objects), Closures::default())
}

fn points(game: &mut Game<Closures>, creature: &str) -> BTreeSet<[i64; 3]> {
    let nodes = game.objects.points(&game.world, creature).unwrap();
    let raw = |at: &Location| [at.x, at.y, at.z].map(Fx::raw);
    nodes.points().map(raw).collect()
}

fn lock(game: &mut Game<Closures>, door: usize, locked: bool) {
    game.world.query_mut::<DoorState>()[door].1.locked = locked;
}

#[test]
fn of_three_doors_locking_one_closes_only_its_own_points() {
    let doors = [0, 400, 800].map(|x| door(&format!("door-{x}"), x, ""));
    let mut level = doors.to_vec();
    level.push(creature("creature-a", [-200, 0, 0]));
    let mut game = open(&level);
    let warnings = game.objects.find_ways(&four_rooms()).unwrap();
    assert_eq!(warnings, []);
    let all = points(&mut game, "creature-a");
    let farthest = all.iter().map(|at| at[0]).max().unwrap();
    assert!(farthest > Fx::from_int(1_500).raw());
    let mut closed_by_all = BTreeSet::new();
    for (index, x) in [0, 400, 800].into_iter().enumerate() {
        lock(&mut game, index, true);
        let left = points(&mut game, "creature-a");
        lock(&mut game, index, false);
        let closed: BTreeSet<[i64; 3]> = all.difference(&left).copied().collect();
        assert!(left.is_subset(&all) && !closed.is_empty());
        for [at_x, at_y, _] in &closed {
            assert!((at_x - Fx::from_int(x).raw()).abs() < Fx::from_int(38).raw());
            assert!(at_y.abs() < Fx::from_int(100).raw());
        }
        assert!(closed_by_all.is_disjoint(&closed));
        closed_by_all.extend(closed);
        assert_eq!(points(&mut game, "creature-a"), all);
    }
    for index in 0..3 {
        lock(&mut game, index, true);
    }
    let left = points(&mut game, "creature-a");
    let closed: BTreeSet<[i64; 3]> = all.difference(&left).copied().collect();
    assert_eq!(closed, closed_by_all);
}

#[test]
fn a_door_closes_its_points_for_as_long_as_no_creature_may_pass() {
    for (set, is_closed) in [
        ("", false),
        (r#", "locked": true"#, true),
        (r#", "locked": true, "creature": "breaks""#, false),
        (r#", "creature": "stops""#, true),
        (r#", "creature": "stops", "starts_open": true"#, false),
        (r#", "locked": true, "starts_open": true"#, false),
        (r#", "enabled": false"#, true),
        (r#", "enabled": false, "starts_open": true"#, false),
    ] {
        let level = [
            door("door-a", 400, set),
            creature("creature-a", [200, 0, 0]),
        ];
        let mut game = open(&level);
        game.objects.find_ways(&four_rooms()).unwrap();
        let points = points(&mut game, "creature-a");
        let doorway = points.iter().filter(|[x, _, _]| {
            let away = *x - Fx::from_int(400).raw();
            away.abs() < Fx::from_int(30).raw()
        });
        assert_eq!(doorway.count() == 0, is_closed, "{set}");
    }
}

#[test]
fn points_start_from_each_creature_and_creatures_that_can_meet_share_them() {
    let floors = solids(&[
        (at(0, 0, -10), at(300, 300, 10)),
        (at(2_000, 0, -10), at(300, 300, 10)),
    ]);
    let level = [
        creature("creature-a", [0, 0, 0]),
        creature("creature-b", [150, 150, 0]),
        creature("creature-c", [2_000, 0, 0]),
        creature("creature-d", [900, 0, 0]),
    ];
    let mut game = open(&level);
    let warnings = game.objects.find_ways(&floors).unwrap();
    let said: Vec<String> = warnings.iter().map(ToString::to_string).collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(warnings[0].object.as_deref(), Some("creature-d"));
    assert_eq!(
        warnings[0].reason,
        "stands where it cannot walk, so it never moves"
    );
    let [a, b, c] = ["a", "b", "c"].map(|id| points(&mut game, &format!("creature-{id}")));
    assert_eq!(a, b);
    assert!(a.is_disjoint(&c));
    assert!(c.iter().all(|[x, _, _]| *x > Fx::from_int(1_600).raw()));
    assert!(game.objects.points(&game.world, "creature-d").is_none());
}

#[test]
fn a_creature_that_stands_where_a_door_will_swing_still_finds_its_way() {
    let level = [door("door-a", 0, ""), creature("creature-a", [-60, 55, 0])];
    let mut game = open(&level);
    let warnings = game.objects.find_ways(&four_rooms()).unwrap();
    assert_eq!(warnings, []);
    assert!(points(&mut game, "creature-a").len() > 100);
}

#[test]
fn two_floors_above_each_other_give_the_warning() {
    let mut blocks = vec![(at(100, 0, -10), at(700, 300, 10))];
    let mut upstairs = blocks.clone();
    upstairs.push((at(-300, 0, 290), at(300, 300, 10)));
    for step in 0..12 {
        let height = 25 * (step + 1);
        blocks.push((
            at(570 - 50 * step, -250, height / 2),
            at(25, 50, height / 2),
        ));
    }
    blocks.push((at(-300, 0, 290), at(300, 300, 10)));
    for (blocks, wanted) in [(upstairs, 0), (blocks, 1)] {
        let mut game = open(&[creature("creature-a", [300, 100, 0])]);
        let warnings = game.objects.find_ways(&solids(&blocks)).unwrap();
        assert_eq!(warnings.len(), wanted, "{warnings:?}");
        for warning in warnings {
            let start = "two floors lie above each other here; the creature uses only one";
            assert!(warning.reason.starts_with(start), "{warning}");
        }
    }
}
