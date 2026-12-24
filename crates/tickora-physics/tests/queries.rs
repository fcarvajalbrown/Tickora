mod common;

use common::*;
use tickora_core::fx::Fx;
use tickora_physics::{
    BodySetup, Channel, CollisionProfile, PhysicsWorld, Placed, Placement, QueryParams, Struck,
};

fn player() -> tickora_physics::Shape {
    tickora_physics::Shape::Capsule {
        radius: cm(35),
        half_height: cm(80),
    }
}

fn still(half: i32) -> BodySetup {
    BodySetup::fixed(vec![Placed::from(block(half, half, half))])
}

#[test]
fn a_trace_meets_the_nearest_thing_first() {
    let mut world = on_floor();
    put(&mut world, 7, still(10), at(100, 0, 50));
    put(&mut world, 3, still(10), at(200, 0, 50));
    let sight = QueryParams::on(Channel::Sight);
    let (from, to) = (at(0, 0, 50), at(300, 0, 50));
    let hit = world.line_trace(from, to, &sight).unwrap();
    assert_eq!(hit.struck, Struck::Body(entity(7)));
    assert!((hit.distance.to_f64() - 90.0).abs() < 0.02);
    assert!((hit.at.x.to_f64() - 90.0).abs() < 0.02);
    assert!(hit.normal.x.to_f64() < -0.999);
    assert_eq!(hit.material.name, "default");
    let ignore = [entity(7)];
    let past = QueryParams {
        ignore: &ignore,
        ..sight
    };
    let next = world.line_trace(from, to, &past).unwrap();
    assert_eq!(next.struck, Struck::Body(entity(3)));
    let all: Vec<Struck> = world
        .line_trace_all(from, to, &sight)
        .iter()
        .map(|hit| hit.struck)
        .collect();
    assert_eq!(all, [Struck::Body(entity(7)), Struck::Body(entity(3))]);
    assert_eq!(world.line_trace(from, at(80, 0, 50), &sight), None);
}

#[test]
fn equal_distances_go_by_entity_in_whatever_order_things_were_made() {
    let orders: [[u32; 4]; 4] = [[1, 2, 3, 4], [4, 3, 2, 1], [2, 4, 1, 3], [3, 1, 4, 2]];
    for order in orders {
        let mut world = PhysicsWorld::new();
        for index in order {
            put(&mut world, index, still(10), at(100, 0, 0));
        }
        let sight = QueryParams::on(Channel::Sight);
        let (from, to) = (at(0, 0, 0), at(200, 0, 0));
        let wanted: Vec<Struck> = (1..=4).map(|index| Struck::Body(entity(index))).collect();
        let all: Vec<Struck> = world
            .line_trace_all(from, to, &sight)
            .iter()
            .map(|hit| hit.struck)
            .collect();
        assert_eq!(all, wanted, "{order:?}");
        let first = world.line_trace(from, to, &sight).unwrap();
        assert_eq!(first.struck, wanted[0], "{order:?}");
        let swept = world.sweep(&ball(5), Placement::at(from), to, &sight);
        assert_eq!(swept.unwrap().unwrap().struck, wanted[0], "{order:?}");
        let met = world.overlap(&ball(5), Placement::at(at(100, 0, 0)), &sight);
        assert_eq!(met.unwrap(), wanted, "{order:?}");
    }
}

#[test]
fn a_player_sized_shape_stops_at_a_placed_cube() {
    let mut world = on_floor();
    put(&mut world, 1, still(50), at(300, 0, 50));
    let characters = QueryParams::on(Channel::Characters);
    let from = Placement::at(at(-50, 0, 81));
    let hit = world
        .sweep(&player(), from, at(390, 0, 81), &characters)
        .unwrap()
        .unwrap();
    assert_eq!(hit.struck, Struck::Body(entity(1)));
    assert!((hit.distance.to_f64() - 265.0).abs() < 1.0, "{hit:?}");
    assert!(!hit.starts_touching);
}

#[test]
fn a_channel_sees_only_what_stops_it() {
    let mut world = PhysicsWorld::new();
    let with = |profile| BodySetup {
        profile,
        ..still(10)
    };
    put(
        &mut world,
        1,
        with(CollisionProfile::CHARACTERS_ONLY),
        at(100, 0, 0),
    );
    put(
        &mut world,
        2,
        with(CollisionProfile::SEE_THROUGH),
        at(200, 0, 0),
    );
    put(
        &mut world,
        3,
        with(CollisionProfile::BLOCK_ALL),
        at(300, 0, 0),
    );
    let first = |channel| {
        let hit = world.line_trace(at(0, 0, 0), at(400, 0, 0), &QueryParams::on(channel));
        hit.unwrap().struck
    };
    assert_eq!(first(Channel::Characters), Struck::Body(entity(1)));
    assert_eq!(first(Channel::Bodies), Struck::Body(entity(2)));
    assert_eq!(first(Channel::Sight), Struck::Body(entity(3)));
    assert_eq!(first(Channel::Sound), Struck::Body(entity(3)));
}

#[test]
fn a_query_that_starts_inside_says_so() {
    let mut world = PhysicsWorld::new();
    put(&mut world, 1, still(50), at(0, 0, 0));
    let bodies = QueryParams::on(Channel::Bodies);
    let swept = world
        .sweep(&ball(5), Placement::default(), at(200, 0, 0), &bodies)
        .unwrap()
        .unwrap();
    assert!(swept.starts_touching);
    assert_eq!(swept.distance, Fx::ZERO);
}

#[test]
fn a_shape_without_a_size_cannot_be_asked_with() {
    let world = PhysicsWorld::new();
    let bodies = QueryParams::on(Channel::Bodies);
    let place = Placement::default();
    assert!(world.overlap(&ball(0), place, &bodies).is_err());
    assert!(world.sweep(&ball(0), place, at(1, 0, 0), &bodies).is_err());
}
