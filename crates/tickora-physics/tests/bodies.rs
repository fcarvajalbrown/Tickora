mod common;

use common::*;
use tickora_core::ecs::World as Entities;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_physics::{
    Body, BodySetup, CollisionProfile, Mobility, PhysicsError, PhysicsWorld, Placed, Placement,
    Rotation, Shape,
};

#[test]
fn a_crate_falls_on_the_level_and_goes_to_sleep() {
    let mut world = on_floor();
    put(&mut world, 1, crate_of(25, 20), at(30, 40, 200));
    steps(&mut world, 240);
    let body = world.body(entity(1)).unwrap();
    assert!((body.place.at.z.to_f64() - 25.0).abs() < 1.0, "{body:?}");
    assert!(body.asleep);
}

#[test]
fn a_ball_lands_on_a_floor_from_above_and_passes_it_from_below() {
    let mut world = on_floor();
    let setup = || BodySetup::loose(vec![Placed::from(ball(10))], cm(1));
    put(&mut world, 1, setup(), at(30, 30, 150));
    put(&mut world, 2, setup(), at(-130, 30, -150));
    world
        .set_speeds(entity(2), at(0, 0, 900), at(0, 0, 0))
        .unwrap();
    let mut highest = f64::MIN;
    for _ in 0..60 {
        world.step();
        highest = highest.max(height(&world, 2));
    }
    assert!(highest > 50.0, "{highest}");
    steps(&mut world, 60);
    assert!((height(&world, 1) - 10.0).abs() < 1.0);
}

#[test]
fn shapes_stand_upright_along_z() {
    let tall = |shape| BodySetup::loose(vec![Placed::from(shape)], cm(10));
    let mut world = on_floor();
    let (radius, half_height) = (cm(20), cm(45));
    put(
        &mut world,
        1,
        tall(Shape::Cylinder {
            radius,
            half_height,
        }),
        at(-100, 0, 50),
    );
    put(
        &mut world,
        2,
        BodySetup {
            mobility: Mobility::Static,
            ..tall(Shape::Capsule {
                radius,
                half_height,
            })
        },
        at(100, 0, 45),
    );
    steps(&mut world, 120);
    let standing = world.body(entity(1)).unwrap();
    assert!((standing.place.at.z.to_f64() - 45.0).abs() < 1.0);
    assert!(standing.place.turn.axes().up.z.to_f64() > 0.999);
    let down = |x| {
        world
            .line_trace(at(x, 0, 300), at(x, 0, -10), &sight())
            .unwrap()
    };
    assert!((down(100).at.z.to_f64() - 90.0).abs() < 0.1);
}

fn sight() -> tickora_physics::QueryParams<'static> {
    tickora_physics::QueryParams::on(tickora_physics::Channel::Sight)
}

#[test]
fn small_things_have_a_shape_and_come_to_rest() {
    for half in [1, 2, 3, 5] {
        let corners = (0..8)
            .map(|corner| {
                let side = |bit: i32| if corner >> bit & 1 == 1 { half } else { -half };
                at(side(0), side(1), side(2))
            })
            .collect();
        let shapes = [
            block(half, half, half),
            ball(half),
            Shape::Convex { points: corners },
            Shape::Cylinder {
                radius: cm(half),
                half_height: cm(half),
            },
        ];
        let mut world = on_floor();
        for (index, shape) in shapes.into_iter().enumerate() {
            let setup = BodySetup::loose(vec![Placed::from(shape)], Fx::from_ratio(1, 10));
            put(
                &mut world,
                index as u32,
                setup,
                at(index as i32 * 60 - 90, 10, 30),
            );
        }
        steps(&mut world, 180);
        for index in 0..4 {
            let rest = height(&world, index);
            assert!(
                (rest - f64::from(half)).abs() < 0.6,
                "{index} {half} {rest}"
            );
        }
    }
}

fn resistance_to_turning(half: i32, points: bool) -> f64 {
    let shape = if points {
        Shape::Convex {
            points: (0..8)
                .map(|corner| {
                    let side = |bit: i32| if corner >> bit & 1 == 1 { half } else { -half };
                    at(side(0), side(1), side(2))
                })
                .collect(),
        }
    } else {
        block(half, half, half)
    };
    let mut world = PhysicsWorld::with_gravity(Fx::ZERO);
    put(
        &mut world,
        1,
        BodySetup::loose(vec![Placed::from(shape)], cm(1)),
        at(0, 0, 0),
    );
    world.turning_weight(entity(1)).unwrap().x.to_f64()
}

#[test]
fn a_small_cube_resists_turning_as_much_as_it_should() {
    for half in [5, 10, 20, 50] {
        for points in [false, true] {
            let side = f64::from(2 * half) / 100.0;
            let right = side * side / 6.0;
            let found = resistance_to_turning(half, points);
            let step = 1.0 / 65_536.0;
            assert!(
                (found - right).abs() <= step + right * 0.01,
                "{half} {points}: {found} for {right}"
            );
        }
    }
}

#[test]
fn a_table_is_heavier_to_turn_than_its_top_alone() {
    let top = Placed {
        shape: block(60, 40, 2),
        place: Placement::at(at(0, 0, 70)),
    };
    let leg = |x, y| Placed {
        shape: block(3, 3, 34),
        place: Placement::at(at(x, y, 34)),
    };
    let table = vec![top, leg(-50, -30), leg(50, -30), leg(-50, 30), leg(50, 30)];
    let mut world = on_floor();
    put(&mut world, 1, BodySetup::loose(table, cm(12)), at(0, 0, 3));
    let middle = world.middle_of_mass(entity(1)).unwrap();
    assert!((middle.x.to_f64()).abs() < 0.01 && (middle.y.to_f64()).abs() < 0.01);
    let volumes = (120.0 * 80.0 * 4.0, 4.0 * 6.0 * 6.0 * 68.0);
    let right = (volumes.0 * 70.0 + volumes.1 * 34.0) / (volumes.0 + volumes.1);
    assert!(
        (middle.z.to_f64() - right).abs() < 0.05,
        "{middle:?} {right}"
    );
    steps(&mut world, 120);
    assert!(height(&world, 1).abs() < 1.0);
    assert!(world.body(entity(1)).unwrap().asleep);
}

#[test]
fn a_setup_that_cannot_work_is_refused_with_the_reason() {
    let refused = |setup: BodySetup, place: Placement| {
        let mut world = PhysicsWorld::new();
        let error = world.spawn_body(entity(1), setup, place).unwrap_err();
        assert!(world.body(entity(1)).is_none());
        error.to_string()
    };
    let loose = |shapes: Vec<Shape>, mass| {
        BodySetup::loose(shapes.into_iter().map(Placed::from).collect(), mass)
    };
    let here = Placement::default();
    let cube = || block(10, 10, 10);
    for (setup, place, said) in [
        (loose(vec![], cm(1)), here, "no shape"),
        (loose(vec![cube()], cm(1_001)), here, "1001.000 kg"),
        (loose(vec![cube()], Fx::from_ratio(1, 25)), here, "0.040 kg"),
        (loose(vec![block(10, 0, 10)], cm(1)), here, "without a size"),
        (loose(vec![ball(-3)], cm(1)), here, "without a size"),
        (
            loose(
                vec![Shape::Capsule {
                    radius: cm(20),
                    half_height: cm(10),
                }],
                cm(1),
            ),
            here,
            "lower than it is wide",
        ),
        (
            loose(
                vec![Shape::Convex {
                    points: vec![at(0, 0, 0), at(9, 0, 0), at(9, 9, 0), at(0, 9, 0)],
                }],
                cm(1),
            ),
            here,
            "thinner than 1 cm",
        ),
        (
            loose(vec![cube(), block(1, 30, 30)], cm(1)),
            here,
            "thinner than 3 cm",
        ),
        (
            loose(vec![cube()], cm(1)),
            Placement::at(at(10_000_001, 0, 0)),
            "100 km",
        ),
        (
            loose(vec![cube()], cm(1)),
            Placement {
                turn: Rotation {
                    w: Fx::from_int(2),
                    ..Rotation::NONE
                },
                ..here
            },
            "not a turn",
        ),
    ] {
        let reason = refused(setup, place);
        assert!(reason.contains(said), "{reason:?} should say {said:?}");
    }
}

#[test]
fn one_entity_has_one_body_and_loses_it_whole() {
    let mut world = on_floor();
    put(&mut world, 1, crate_of(20, 5), at(0, 0, 20));
    let again = world.spawn_body(entity(1), crate_of(20, 5), Placement::default());
    assert_eq!(again, Err(PhysicsError::Taken));
    steps(&mut world, 5);
    assert!(world.remove_body(entity(1)));
    assert!(!world.remove_body(entity(1)));
    assert!(world.body(entity(1)).is_none());
    let hit = world.line_trace(at(0, 0, 100), at(0, 0, -5), &sight());
    assert_eq!(hit.unwrap().struck, tickora_physics::Struck::Level);
    let speed = world.set_speeds(entity(1), Location::default(), Location::default());
    assert_eq!(speed, Err(PhysicsError::Unknown));
}

#[test]
fn a_body_that_stops_only_characters_lets_a_crate_through() {
    let mut world = on_floor();
    let slab = BodySetup {
        profile: CollisionProfile::CHARACTERS_ONLY,
        ..BodySetup::fixed(vec![Placed::from(block(50, 50, 10))])
    };
    put(&mut world, 1, slab.clone(), at(0, 0, 100));
    put(&mut world, 2, crate_of(20, 5), at(0, 0, 200));
    steps(&mut world, 120);
    assert!((height(&world, 2) - 20.0).abs() < 1.0);
    let solid = BodySetup {
        profile: CollisionProfile::SEE_THROUGH,
        ..slab
    };
    put(&mut world, 3, solid, at(150, 0, 100));
    put(&mut world, 4, crate_of(20, 5), at(150, 0, 200));
    steps(&mut world, 120);
    assert!((height(&world, 4) - 130.0).abs() < 1.0);
}

#[test]
fn the_component_is_a_copy_of_every_body() {
    let mut entities = Entities::new();
    entities.register::<Body>();
    let owner = entities.spawn();
    let mut world = on_floor();
    world
        .spawn_body(owner, crate_of(20, 5), Placement::at(at(0, 0, 90)))
        .unwrap();
    steps(&mut world, 10);
    world.write_bodies(&mut entities).unwrap();
    assert_eq!(entities.get::<Body>(owner).copied(), world.body(owner));
    let fields = entities.describe(owner).unwrap();
    assert_eq!(fields[0].0, "body");
    assert!(fields[0].1.iter().any(|(name, _)| *name == "asleep"));
}
