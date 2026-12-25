mod common;

use common::*;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_physics::{Channel, CharacterTuning, LevelPart, PhysicsWorld, QueryParams, Walkable};

const CELL: i32 = 40;

fn on() -> QueryParams<'static> {
    QueryParams::on(Channel::Characters)
}

fn ground() -> LevelPart {
    slab("ground", at(0, 0, -20), at(1_000, 600, 0))
}

fn from(parts: &[LevelPart], start: Location) -> (PhysicsWorld, Walkable) {
    let world = standing_on(parts);
    let found = CharacterTuning::default().walkable(&world, start, CELL, 5_000, &on());
    assert!(found.is_whole);
    (world, found)
}

fn has(found: &Walkable, x: i32, y: i32, z: i32) -> bool {
    found.points.iter().any(|point| {
        let near = |a: Fx, b: i32| (a - cm(b)).abs() <= cm(20);
        near(point.x, x) && near(point.y, y) && (point.z - cm(z)).abs() <= cm(1)
    })
}

#[test]
fn a_wall_with_a_gap_is_walked_through_only_at_the_gap() {
    let wall = |gap: i32| {
        vec![
            ground(),
            slab("left", at(500, 0, 0), at(505, 300, 250)),
            slab("right", at(500, 300 + gap, 0), at(505, 600, 250)),
        ]
    };
    for gap in [0, 60, 85, 100, 140] {
        let (_, found) = from(&wall(gap), at(100, 100, 0));
        assert!(has(&found, 100, 500, 0), "gap {gap}");
        assert_eq!(has(&found, 900, 100, 0), gap >= 85, "gap {gap}");
        let inside = |point: &Location| {
            let across = (point.x - cm(502)).abs() < cm(30);
            across && (point.y < cm(300) || point.y > cm(300 + gap))
        };
        assert!(!found.points.iter().any(inside), "gap {gap}");
    }
}

#[test]
fn low_things_are_walked_over_and_high_ones_round() {
    let parts = [
        ground(),
        slab("step", at(200, 200, 0), at(400, 400, 25)),
        slab("crate", at(600, 200, 0), at(700, 400, 100)),
        slab("table", at(800, 200, 90), at(900, 400, 100)),
    ];
    let (_, found) = from(&parts, at(100, 100, 0));
    assert!(has(&found, 300, 300, 25));
    assert!(!has(&found, 650, 300, 0) && !has(&found, 650, 300, 100));
    assert!(!has(&found, 850, 300, 0));
    assert!(has(&found, 650, 100, 0) && has(&found, 750, 540, 0));
}

#[test]
fn a_ledge_is_reached_by_its_stair_and_not_from_the_floor_beside_it() {
    let mut parts = vec![ground(), slab("ledge", at(600, 0, 0), at(1_000, 300, 100))];
    for step in 0..4 {
        let low = at(480 + step * 30, 0, 0);
        parts.push(slab("step", low, at(600, 200, 25 * (step + 1))));
    }
    let (world, found) = from(&parts, at(100, 100, 0));
    assert!(has(&found, 900, 100, 100) && has(&found, 900, 500, 0));
    let tuning = CharacterTuning::default();
    let far = |a: &Location, b: &Location| {
        let (x, y) = ((a.x - b.x).to_f64(), (a.y - b.y).to_f64());
        x.hypot(y)
    };
    let mut joined = 0;
    for one in &found.points {
        for other in &found.points {
            let across = |a: Fx, b: Fx| {
                (a.floor_to_int().div_euclid(40) - b.floor_to_int().div_euclid(40)).abs()
            };
            if one != other && across(one.x, other.x) + across(one.y, other.y) == 1 {
                let end = tuning.walks_straight(&world, *one, *other, &on());
                assert!(end.is_some(), "{one:?} {other:?} {}", far(one, other));
                joined += 1;
            }
        }
    }
    assert!(joined > 500);
}

#[test]
fn what_is_walked_straight_is_free_all_the_way() {
    let mut rng = Rng::from_seed(4);
    let mut parts = vec![ground()];
    for index in 0..14 {
        let (x, y) = (rng.below(900) as i32, rng.below(500) as i32);
        let size = 10 + rng.below(80) as i32;
        let high = 10 + rng.below(150) as i32;
        parts.push(slab(
            &format!("{index}"),
            at(x, y, 0),
            at(x + size, y + size, high),
        ));
    }
    let world = standing_on(&parts);
    let tuning = CharacterTuning::default();
    let (mut free, mut barred) = (0, 0);
    for _ in 0..3_000 {
        let mut pick = || at(rng.below(1_000) as i32, rng.below(600) as i32, 0);
        let (start, end) = (pick(), pick());
        let Some(start) = tuning.stand(&world, start, cm(5), &on()) else {
            continue;
        };
        let Some(end) = tuning.walks_straight(&world, start, end, &on()) else {
            barred += 1;
            continue;
        };
        free += 1;
        for part in 0..=40 {
            let share = Fx::from_ratio(part, 40);
            let between = |a: Fx, b: Fx| a + (b - a) * share;
            let (x, y) = (between(start.x, end.x), between(start.y, end.y));
            let slim = CharacterTuning {
                radius: tuning.radius - cm(2),
                ..tuning
            };
            let stands = (0..=16).any(|tens| {
                let place = Location::new(x, y, cm(tens * 10));
                slim.stand(&world, place, cm(30), &on()).is_some()
            });
            assert!(stands, "{x:?} {y:?} from {start:?} to {end:?}");
        }
    }
    assert!(free > 100 && barred > 100, "{free} {barred}");
}

#[test]
fn a_place_too_large_is_cut_short_and_says_so() {
    let world = standing_on(&[ground()]);
    let tuning = CharacterTuning::default();
    let found = tuning.walkable(&world, at(100, 100, 0), CELL, 50, &on());
    assert!(!found.is_whole && found.points.len() == 50);
    let nowhere = tuning.walkable(&world, at(100, 100, -100), CELL, 50, &on());
    assert!(nowhere.points.is_empty());
}
