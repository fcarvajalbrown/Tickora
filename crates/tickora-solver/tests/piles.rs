mod common;

use common::scene::{add_box, at, step};
use tickora_solver::body::{body_get_position, create_body};
use tickora_solver::fix;
use tickora_solver::geometry::{Capsule, Sphere};
use tickora_solver::hull::make_box_hull;
use tickora_solver::id::BodyId;
use tickora_solver::math_functions::{
    Pos, VEC3_AXIS_X, VEC3_ZERO, Vec3, make_quat_from_axis_angle,
};
use tickora_solver::real::Real;
use tickora_solver::shape::{create_capsule_shape, create_hull_shape, create_sphere_shape};
use tickora_solver::types::{BodyDef, BodyType, ShapeDef, WorldDef};
use tickora_solver::world::World;

const FLOOR_HALF_WIDTH: Real = fix!(20.0);

#[derive(Clone, Copy)]
enum Kind {
    Box,
    Ball,
    Capsule,
}

fn world_with_floor() -> World {
    let mut world = World::new(&WorldDef::default());
    let half = Vec3::new(FLOOR_HALF_WIDTH, fix!(1.0), FLOOR_HALF_WIDTH);
    let below = at(fix!(0.0), -fix!(1.0), fix!(0.0));
    let shape = ShapeDef::default();
    add_box(&mut world, BodyType::Static, below, half, &shape);
    world
}

fn add_tilted(world: &mut World, kind: Kind, position: Pos, angle: Real) -> BodyId {
    let def = BodyDef {
        type_: BodyType::Dynamic,
        position,
        rotation: make_quat_from_axis_angle(VEC3_AXIS_X, angle),
        ..BodyDef::default()
    };
    let body = create_body(world, &def);
    let shape = ShapeDef::default();
    match kind {
        Kind::Box => {
            let hull = make_box_hull(fix!(0.4), fix!(0.25), fix!(0.3));
            create_hull_shape(world, body, &shape, &hull.base);
        }
        Kind::Ball => {
            let ball = Sphere {
                center: VEC3_ZERO,
                radius: fix!(0.3),
            };
            create_sphere_shape(world, body, &shape, &ball);
        }
        Kind::Capsule => {
            let capsule = Capsule {
                center1: Vec3::new(-fix!(0.3), fix!(0.0), fix!(0.0)),
                center2: Vec3::new(fix!(0.3), fix!(0.0), fix!(0.0)),
                radius: fix!(0.2),
            };
            create_capsule_shape(world, body, &shape, &capsule);
        }
    }
    body
}

fn remainder(value: Real, divisor: Real) -> Real {
    Real::from_raw(value.raw() % divisor.raw())
}

fn drop_a_pile(kinds: &[Kind], count: i64) {
    let mut world = world_with_floor();
    let mut bodies = Vec::new();
    for index in 0..count {
        let number = Real::from_int(index);
        let place = at(
            remainder(fix!(0.37) * number, fix!(1.3)),
            fix!(0.6) + fix!(1.1) * number,
            remainder(fix!(0.53) * number, fix!(1.1)),
        );
        let kind = kinds[index as usize % kinds.len()];
        bodies.push(add_tilted(&mut world, kind, place, fix!(0.4) * number));
    }
    step(&mut world, 600);
    for body in bodies {
        let place = body_get_position(&world, body);
        let off_the_floor = place.x.abs().max(place.z.abs()) > FLOOR_HALF_WIDTH;
        assert!(
            off_the_floor || place.y > fix!(0.15),
            "sank to {}",
            place.y.raw()
        );
        assert!(place.y < fix!(33.0), "rose to {}", place.y.raw());
    }
}

#[test]
fn tilted_boxes_fall_and_stay_on_the_floor() {
    for count in [2, 10, 30] {
        drop_a_pile(&[Kind::Box], count);
    }
}

#[test]
fn balls_fall_and_stay_on_the_floor() {
    drop_a_pile(&[Kind::Ball], 30);
}

#[test]
fn capsules_fall_and_stay_on_the_floor() {
    for count in [10, 30] {
        drop_a_pile(&[Kind::Capsule], count);
    }
}

#[test]
fn a_mixed_pile_of_thirty_falls_and_stays_on_the_floor() {
    drop_a_pile(&[Kind::Box, Kind::Ball, Kind::Capsule], 30);
}
