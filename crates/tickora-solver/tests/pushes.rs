mod common;

use common::scene::{HEAVY, LIGHT, add_weight, assert_near, at, step};
use tickora_solver::body::{
    body_apply_angular_impulse, body_apply_force_to_center, body_apply_linear_impulse,
    body_apply_linear_impulse_to_center, body_apply_torque, body_get_angular_velocity,
    body_get_inverse_mass, body_get_linear_velocity, body_get_mass_data,
    body_get_world_inverse_rotational_inertia, body_set_mass_data,
};
use tickora_solver::fix;
use tickora_solver::geometry::MassData;
use tickora_solver::math_functions::{MAT3_ZERO, POS_ZERO, VEC3_ZERO, Vec3, make_diagonal_matrix};
use tickora_solver::real::Real;
use tickora_solver::types::WorldDef;
use tickora_solver::world::World;

fn still_world() -> World {
    World::new(&WorldDef {
        gravity: VEC3_ZERO,
        ..WorldDef::default()
    })
}

fn along_x(x: Real) -> Vec3 {
    Vec3::new(x, Real::ZERO, Real::ZERO)
}

#[test]
fn a_push_gives_heavy_and_light_bodies_the_right_speed() {
    for weight in [HEAVY, LIGHT] {
        for speed in [fix!(0.1), fix!(1.0), fix!(5.0)] {
            let mut world = still_world();
            let body = add_weight(&mut world, weight, POS_ZERO);
            let push = weight.mass * speed;
            body_apply_linear_impulse_to_center(&mut world, body, along_x(push), true);
            let expected = push / weight.mass;
            let velocity = body_get_linear_velocity(&world, body);
            assert_near(velocity.x, expected, Real::EPSILON);
            assert_eq!((velocity.y, velocity.z), (Real::ZERO, Real::ZERO));
            step(&mut world, 60);
            assert_near(
                body_get_linear_velocity(&world, body).x,
                expected,
                Real::EPSILON,
            );
        }
    }
}

#[test]
fn a_steady_force_gives_heavy_and_light_bodies_the_right_speed() {
    for weight in [HEAVY, LIGHT] {
        let mut world = still_world();
        let body = add_weight(&mut world, weight, POS_ZERO);
        for _ in 0..60 {
            let force = along_x(weight.mass * fix!(3.0));
            body_apply_force_to_center(&mut world, body, force, true);
            step(&mut world, 1);
        }
        let velocity = body_get_linear_velocity(&world, body);
        assert_near(velocity.x, fix!(3.0), fix!(0.01));
    }
}

#[test]
fn a_twist_gives_heavy_and_light_bodies_the_right_turning_speed() {
    for weight in [HEAVY, LIGHT] {
        let mut world = still_world();
        let body = add_weight(&mut world, weight, POS_ZERO);
        let inertia = body_get_mass_data(&world, body).inertia.cx.x;
        assert!(inertia > Real::ZERO);
        let twist = along_x(inertia * fix!(2.0));
        body_apply_angular_impulse(&mut world, body, twist, true);
        let turning = body_get_angular_velocity(&world, body);
        assert_near(turning.x, fix!(2.0), Real::from_raw(8));
        step(&mut world, 30);
        let later = body_get_angular_velocity(&world, body);
        assert_near(later.x, fix!(2.0), fix!(0.01));
    }
}

#[test]
fn a_steady_torque_turns_a_heavy_body_at_the_right_speed() {
    let mut world = still_world();
    let body = add_weight(&mut world, HEAVY, POS_ZERO);
    let inertia = body_get_mass_data(&world, body).inertia.cx.x;
    for _ in 0..60 {
        body_apply_torque(&mut world, body, along_x(inertia), true);
        step(&mut world, 1);
    }
    let turning = body_get_angular_velocity(&world, body);
    assert_near(turning.x, fix!(1.0), fix!(0.01));
}

#[test]
fn a_push_beside_the_centre_moves_and_turns() {
    let mut world = still_world();
    let body = add_weight(&mut world, HEAVY, POS_ZERO);
    let inertia = body_get_mass_data(&world, body).inertia.cz.z;
    let edge = at(Real::ZERO, fix!(0.5), Real::ZERO);
    let push = fix!(1000.0);
    body_apply_linear_impulse(&mut world, body, along_x(push), edge, true);
    let speed = body_get_linear_velocity(&world, body).x;
    let turning = body_get_angular_velocity(&world, body).z;
    assert_near(speed, fix!(1.0), Real::EPSILON);
    assert_near(turning, -fix!(0.5) * push / inertia, Real::from_raw(4));
}

#[test]
fn a_heavy_body_hands_its_speed_on_in_a_collision() {
    let mut world = still_world();
    let first = add_weight(&mut world, HEAVY, POS_ZERO);
    let second = add_weight(&mut world, HEAVY, at(fix!(1.5), Real::ZERO, Real::ZERO));
    let push = along_x(fix!(2000.0));
    body_apply_linear_impulse_to_center(&mut world, first, push, true);
    step(&mut world, 60);
    let after = [first, second].map(|body| body_get_linear_velocity(&world, body).x);
    assert_near(after[0], fix!(1.0), fix!(0.05));
    assert_near(after[1], fix!(1.0), fix!(0.05));
    assert_near(after[0] + after[1], fix!(2.0), fix!(0.001));
}

#[test]
fn the_inverses_are_given_out_at_the_ordinary_scale() {
    let mut world = still_world();
    let body = add_weight(&mut world, LIGHT, POS_ZERO);
    assert_near(body_get_inverse_mass(&world, body), fix!(10.0), fix!(0.001));
    let data = body_get_mass_data(&world, body);
    let inverse = body_get_world_inverse_rotational_inertia(&world, body);
    assert_near(inverse.cy.y, fix!(1.0) / data.inertia.cy.y, fix!(0.01));
}

#[test]
fn a_body_without_usable_inertia_moves_but_does_not_turn() {
    let negative = make_diagonal_matrix(-fix!(1.0), -fix!(1.0), -fix!(1.0));
    for inertia in [MAT3_ZERO, negative] {
        let mut world = still_world();
        let body = add_weight(&mut world, HEAVY, POS_ZERO);
        let data = MassData {
            mass: fix!(1000.0),
            center: VEC3_ZERO,
            inertia,
        };
        body_set_mass_data(&mut world, body, data);
        assert_eq!(body_get_mass_data(&world, body).inertia, MAT3_ZERO);
        let above = at(Real::ZERO, fix!(0.5), Real::ZERO);
        body_apply_linear_impulse(&mut world, body, along_x(fix!(1000.0)), above, true);
        step(&mut world, 1);
        assert_near(
            body_get_linear_velocity(&world, body).x,
            fix!(1.0),
            Real::EPSILON,
        );
        assert_eq!(body_get_angular_velocity(&world, body), VEC3_ZERO);
    }
}
