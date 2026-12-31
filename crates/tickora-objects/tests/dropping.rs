mod support;

use support::{at, solids};
use tickora_core::noise::Location;
use tickora_objects::place_to_drop;
use tickora_physics::PhysicsWorld;

fn ledge(top: i32) -> (Location, Location) {
    (at(-100, 0, top - 10), at(100, 100, 10))
}

fn floor() -> (Location, Location) {
    (at(0, 0, -10), at(1_000, 1_000, 10))
}

fn over_the_edge(physics: &PhysicsWorld, top: i32) -> Location {
    place_to_drop(physics, at(-20, 0, top), at(1, 0, 0))
}

fn lies_on_the_floor_far_below(top: i32) {
    let physics = solids(&[ledge(top), floor()]).physics();
    let place = over_the_edge(&physics, top);
    assert_eq!((place.x, place.y), (at(50, 0, 0).x, at(50, 0, 0).y));
    let height = place.z.floor_to_int();
    assert!((-1..=1).contains(&height), "it lies at {height}");
}

#[test]
fn an_item_dropped_over_an_edge_lies_on_a_floor_thirty_metres_below() {
    lies_on_the_floor_far_below(3_000);
}

#[test]
fn an_item_dropped_over_an_edge_lies_on_a_floor_two_hundred_metres_below() {
    lies_on_the_floor_far_below(20_000);
}

#[test]
fn an_item_dropped_where_there_is_no_floor_below_lies_at_his_feet() {
    let physics = solids(&[ledge(3_000)]).physics();
    assert_eq!(over_the_edge(&physics, 3_000), at(-20, 0, 3_000));
}

#[test]
fn an_item_dropped_where_nothing_is_solid_lies_at_his_feet() {
    let physics = PhysicsWorld::new();
    assert_eq!(over_the_edge(&physics, 0), at(-20, 0, 0));
}

#[test]
fn an_item_dropped_below_every_floor_is_not_thrown_up_onto_one() {
    let physics = solids(&[floor()]).physics();
    assert_eq!(over_the_edge(&physics, -5_000), at(-20, 0, -5_000));
}
