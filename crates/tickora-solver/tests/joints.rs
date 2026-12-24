mod common;

use common::scene::{HEAVY, LIGHT, Weight, add_body, add_weight, assert_near, at, step};
use tickora_solver::body::{
    body_apply_linear_impulse_to_center, body_get_angular_velocity, body_get_linear_velocity,
    body_get_position, body_get_transform,
};
use tickora_solver::fix;
use tickora_solver::id::{BodyId, JointId};
use tickora_solver::joint::{
    create_distance_joint, create_motor_joint, create_parallel_joint, create_prismatic_joint,
    create_revolute_joint, create_spherical_joint, create_weld_joint,
    distance_joint_get_current_length, impulse_over_cap2, impulse_over_cap3,
    joint_get_angular_separation, joint_get_constraint_force, joint_get_constraint_torque,
    joint_get_linear_separation, prismatic_joint_get_translation, revolute_joint_get_angle,
};
use tickora_solver::math_functions::{
    POS_ZERO, Quat, VEC3_AXIS_X, VEC3_AXIS_Y, VEC3_AXIS_Z, VEC3_ZERO, Vec2, Vec3, length,
    make_quat_from_axis_angle, rotate_vector,
};
use tickora_solver::real::Real;
use tickora_solver::types::{
    BodyType, DistanceJointDef, JointDef, MotorJointDef, ParallelJointDef, PrismaticJointDef,
    RevoluteJointDef, SphericalJointDef, WeldJointDef, WorldDef,
};
use tickora_solver::world::World;

const GRAVITY: Real = fix!(10.0);

struct Pair {
    world: World,
    post: BodyId,
    body: BodyId,
}

fn post_and_body(weight: Weight, position: Vec3) -> Pair {
    let mut world = World::new(&WorldDef::default());
    let post = add_body(&mut world, BodyType::Static, POS_ZERO);
    let place = at(position.x, position.y, position.z);
    let body = add_weight(&mut world, weight, place);
    Pair { world, post, body }
}

fn arm(weight: Weight) -> Real {
    fix!(2.0) * weight.half
}

fn smallest_turn(weight: Weight) -> Real {
    let side = arm(weight);
    Real::EPSILON * fix!(6.0) / (weight.mass * side * side)
}

fn beside(weight: Weight) -> Vec3 {
    Vec3::new(arm(weight), Real::ZERO, Real::ZERO)
}

fn below(weight: Weight) -> Vec3 {
    Vec3::new(Real::ZERO, -arm(weight), Real::ZERO)
}

fn joined_at_the_post(base: &mut JointDef, pair: &Pair, position: Vec3) {
    base.body_id_a = pair.post;
    base.body_id_b = pair.body;
    base.local_frame_b.p = Vec3::new(-position.x, -position.y, -position.z);
}

fn turned(base: &mut JointDef, turn: Quat) {
    base.local_frame_a.q = turn;
    base.local_frame_b.q = turn;
}

fn add_hinge(pair: &mut Pair, position: Vec3, change: impl Fn(&mut RevoluteJointDef)) -> JointId {
    let mut def = RevoluteJointDef::default();
    joined_at_the_post(&mut def.base, pair, position);
    change(&mut def);
    create_revolute_joint(&mut pair.world, &def)
}

#[test]
fn a_hinge_holds_a_swinging_body() {
    for weight in [HEAVY, LIGHT] {
        let mut pair = post_and_body(weight, beside(weight));
        let hinge = add_hinge(&mut pair, beside(weight), |_| {});
        let mut lowest = Real::ZERO;
        let mut farthest = Real::ZERO;
        for _ in 0..600 {
            step(&mut pair.world, 1);
            let place = body_get_position(&pair.world, pair.body);
            lowest = lowest.min(place.y);
            farthest = farthest.min(place.x);
            assert!(place.y < fix!(0.01), "rose to {}", place.y.raw());
            assert_near(place.z, Real::ZERO, fix!(0.005));
            let apart = joint_get_linear_separation(&pair.world, hinge);
            assert!(apart < fix!(0.005), "{} apart", apart.raw());
            let turn = body_get_transform(&pair.world, pair.body).q;
            let axis = rotate_vector(turn, VEC3_AXIS_Z);
            assert_near(axis.z, fix!(1.0), fix!(0.001));
        }
        assert_near(lowest, -arm(weight), fix!(0.01));
        assert!(
            farthest < -fix!(0.9) * arm(weight),
            "swung only to {}",
            farthest.raw()
        );
    }
}

#[test]
fn every_build_swings_a_hinge_to_the_same_bits() {
    let place_after_two_seconds = |weight| {
        let mut pair = post_and_body(weight, beside(weight));
        add_hinge(&mut pair, beside(weight), |_| {});
        step(&mut pair.world, 120);
        let place = body_get_position(&pair.world, pair.body);
        [place.x.raw(), place.y.raw(), place.z.raw()]
    };
    let places = [HEAVY, LIGHT].map(place_after_two_seconds);
    assert_eq!(places, [[26208, -60113, 0], [-6544, -406, 0]]);
}

#[test]
fn a_hinge_carries_the_weight_of_a_hanging_body() {
    for weight in [HEAVY, LIGHT] {
        let mut pair = post_and_body(weight, below(weight));
        let hinge = add_hinge(&mut pair, below(weight), |_| {});
        step(&mut pair.world, 30);
        let load = joint_get_constraint_force(&pair.world, hinge);
        let expected = weight.mass * GRAVITY;
        assert_near(length(load), expected, expected / fix!(50.0));
        assert_near(
            body_get_position(&pair.world, pair.body).y,
            -arm(weight),
            fix!(0.002),
        );
    }
}

#[test]
fn a_hinge_stops_at_its_limit() {
    for weight in [HEAVY, LIGHT] {
        let mut pair = post_and_body(weight, beside(weight));
        let hinge = add_hinge(&mut pair, beside(weight), |def| {
            def.enable_limit = true;
            def.lower_angle = -fix!(0.5);
            def.upper_angle = fix!(0.5);
        });
        step(&mut pair.world, 180);
        let angle = revolute_joint_get_angle(&pair.world, hinge);
        assert_near(angle, -fix!(0.5), fix!(0.02));
    }
}

#[test]
fn a_hinge_motor_turns_at_its_speed_against_the_weight() {
    for weight in [HEAVY, LIGHT] {
        let mut pair = post_and_body(weight, beside(weight));
        add_hinge(&mut pair, beside(weight), |def| {
            def.enable_motor = true;
            def.motor_speed = fix!(1.0);
            def.max_motor_torque = weight.mass * fix!(100.0);
        });
        step(&mut pair.world, 60);
        let turning = body_get_angular_velocity(&pair.world, pair.body);
        assert_near(turning.z, fix!(1.0), fix!(0.02));
    }
}

#[test]
fn a_ball_joint_holds_a_body_that_swings_in_two_directions() {
    for weight in [HEAVY, LIGHT] {
        let mut pair = post_and_body(weight, beside(weight));
        let mut def = SphericalJointDef::default();
        joined_at_the_post(&mut def.base, &pair, beside(weight));
        let joint = create_spherical_joint(&mut pair.world, &def);
        let push = Vec3::new(Real::ZERO, Real::ZERO, weight.mass * arm(weight));
        body_apply_linear_impulse_to_center(&mut pair.world, pair.body, push, true);
        let mut sideways = Real::ZERO;
        for _ in 0..300 {
            step(&mut pair.world, 1);
            let apart = joint_get_linear_separation(&pair.world, joint);
            assert!(apart < fix!(0.005), "{} apart", apart.raw());
            let place = body_get_position(&pair.world, pair.body);
            sideways = sideways.max(place.z.abs());
        }
        assert!(sideways > fix!(0.1) * arm(weight));
    }
}

#[test]
fn a_ball_joint_keeps_inside_its_cone() {
    for weight in [HEAVY, LIGHT] {
        let mut pair = post_and_body(weight, beside(weight));
        let mut def = SphericalJointDef::default();
        joined_at_the_post(&mut def.base, &pair, beside(weight));
        let z_to_x = make_quat_from_axis_angle(VEC3_AXIS_Y, fix!(1.5707963));
        turned(&mut def.base, z_to_x);
        def.enable_cone_limit = true;
        def.cone_angle = fix!(0.5);
        def.enable_twist_limit = true;
        def.lower_twist_angle = -fix!(0.2);
        def.upper_twist_angle = fix!(0.2);
        create_spherical_joint(&mut pair.world, &def);
        step(&mut pair.world, 180);
        let turn = body_get_transform(&pair.world, pair.body).q;
        let axis = rotate_vector(turn, VEC3_AXIS_X);
        assert_near(axis.x, fix!(0.8776), fix!(0.02));
        assert_near(axis.y, -fix!(0.4794), fix!(0.02));
    }
}

#[test]
fn a_weld_holds_a_body_out_level() {
    for weight in [HEAVY, LIGHT] {
        let mut pair = post_and_body(weight, beside(weight));
        let mut def = WeldJointDef::default();
        joined_at_the_post(&mut def.base, &pair, beside(weight));
        let weld = create_weld_joint(&mut pair.world, &def);
        step(&mut pair.world, 120);
        assert_near(
            body_get_position(&pair.world, pair.body).y,
            Real::ZERO,
            fix!(0.02),
        );
        assert!(joint_get_angular_separation(&pair.world, weld) < fix!(0.02));
        let load = joint_get_constraint_torque(&mut pair.world, weld);
        let expected = weight.mass * GRAVITY * arm(weight);
        assert_near(length(load), expected, expected / fix!(20.0));
    }
}

#[test]
fn a_rod_keeps_its_length() {
    for weight in [HEAVY, LIGHT] {
        let mut pair = post_and_body(weight, beside(weight));
        let mut def = DistanceJointDef {
            length: arm(weight),
            ..DistanceJointDef::default()
        };
        def.base.body_id_a = pair.post;
        def.base.body_id_b = pair.body;
        let rod = create_distance_joint(&mut pair.world, &def);
        let mut lowest = Real::ZERO;
        for _ in 0..300 {
            step(&mut pair.world, 1);
            let length = distance_joint_get_current_length(&pair.world, rod);
            assert_near(length, arm(weight), fix!(0.005));
            lowest = lowest.min(body_get_position(&pair.world, pair.body).y);
        }
        assert_near(lowest, -arm(weight), fix!(0.01));
    }
}

#[test]
fn a_slider_moves_only_along_its_axis_and_stops_at_its_limit() {
    for weight in [HEAVY, LIGHT] {
        let mut pair = post_and_body(weight, VEC3_ZERO);
        let mut def = PrismaticJointDef {
            enable_limit: true,
            lower_translation: Real::ZERO,
            upper_translation: fix!(0.6),
            ..PrismaticJointDef::default()
        };
        joined_at_the_post(&mut def.base, &pair, VEC3_ZERO);
        let slider = create_prismatic_joint(&mut pair.world, &def);
        let push = Vec3::new(weight.mass, Real::ZERO, Real::ZERO);
        body_apply_linear_impulse_to_center(&mut pair.world, pair.body, push, true);
        step(&mut pair.world, 1);
        let speed = body_get_linear_velocity(&pair.world, pair.body).x;
        assert_near(speed, fix!(1.0), fix!(0.01));
        step(&mut pair.world, 120);
        let place = body_get_position(&pair.world, pair.body);
        let moved = prismatic_joint_get_translation(&pair.world, slider);
        assert_near(moved, fix!(0.6), fix!(0.02));
        assert_near(place.x, fix!(0.6), fix!(0.02));
        assert_near(place.y, Real::ZERO, fix!(0.005));
        assert_near(place.z, Real::ZERO, fix!(0.005));
    }
}

#[test]
fn a_motor_joint_drives_a_body_at_the_wanted_speed() {
    for weight in [HEAVY, LIGHT] {
        let mut pair = post_and_body(weight, VEC3_ZERO);
        let mut def = MotorJointDef {
            linear_velocity: Vec3::new(fix!(0.5), Real::ZERO, Real::ZERO),
            max_velocity_force: weight.mass * fix!(100.0),
            angular_velocity: Vec3::new(Real::ZERO, fix!(0.5), Real::ZERO),
            max_velocity_torque: weight.mass * fix!(100.0),
            ..MotorJointDef::default()
        };
        joined_at_the_post(&mut def.base, &pair, VEC3_ZERO);
        create_motor_joint(&mut pair.world, &def);
        step(&mut pair.world, 30);
        let speed = body_get_linear_velocity(&pair.world, pair.body);
        assert_near(speed.x, fix!(0.5), fix!(0.02));
        assert_near(speed.y, Real::ZERO, fix!(0.02));
        let turning = body_get_angular_velocity(&pair.world, pair.body);
        assert_near(turning.y, fix!(0.5), fix!(0.02) + smallest_turn(weight));
    }
}

#[test]
fn a_motor_joint_spring_pulls_a_body_back() {
    for weight in [HEAVY, LIGHT] {
        let mut pair = post_and_body(weight, beside(weight));
        let mut def = MotorJointDef {
            linear_hertz: fix!(4.0),
            linear_damping_ratio: fix!(1.0),
            max_spring_force: weight.mass * fix!(1000.0),
            angular_hertz: fix!(4.0),
            angular_damping_ratio: fix!(1.0),
            max_spring_torque: weight.mass * fix!(1000.0),
            ..MotorJointDef::default()
        };
        joined_at_the_post(&mut def.base, &pair, VEC3_ZERO);
        create_motor_joint(&mut pair.world, &def);
        step(&mut pair.world, 120);
        let place = body_get_position(&pair.world, pair.body);
        assert_near(place.x, Real::ZERO, fix!(0.02));
        let sag = GRAVITY / (fix!(25.132741) * fix!(25.132741));
        assert_near(place.y, -sag, fix!(0.005));
    }
}

#[test]
fn a_parallel_joint_turns_a_body_upright() {
    for weight in [HEAVY, LIGHT] {
        let mut pair = post_and_body(weight, beside(weight));
        let mut def = ParallelJointDef {
            hertz: fix!(4.0),
            damping_ratio: fix!(1.0),
            max_torque: weight.mass * fix!(1000.0),
            ..ParallelJointDef::default()
        };
        joined_at_the_post(&mut def.base, &pair, VEC3_ZERO);
        def.base.local_frame_a.q = make_quat_from_axis_angle(VEC3_AXIS_X, fix!(0.5));
        create_parallel_joint(&mut pair.world, &def);
        step(&mut pair.world, 120);
        let turn = body_get_transform(&pair.world, pair.body).q;
        let axis = rotate_vector(turn, VEC3_AXIS_Z);
        let tolerance = fix!(0.01) + smallest_turn(weight) / fix!(2.0);
        assert_near(axis.y, -fix!(0.4794), tolerance);
        assert_near(axis.z, fix!(0.8776), tolerance);
    }
}

fn spring_to_a_turned_post(weight: Weight, max_torque: Real) -> Vec<Vec3> {
    let mut pair = post_and_body(weight, VEC3_ZERO);
    let mut def = ParallelJointDef {
        max_torque,
        ..ParallelJointDef::default()
    };
    joined_at_the_post(&mut def.base, &pair, VEC3_ZERO);
    def.base.local_frame_a.q = make_quat_from_axis_angle(VEC3_AXIS_X, fix!(0.5));
    create_parallel_joint(&mut pair.world, &def);
    let axis_after_a_tick = |_| {
        step(&mut pair.world, 1);
        rotate_vector(body_get_transform(&pair.world, pair.body).q, VEC3_AXIS_Z)
    };
    (0..120).map(axis_after_a_tick).collect()
}

#[test]
fn a_parallel_joint_has_no_torque_limit_unless_given_one() {
    assert_eq!(ParallelJointDef::default().max_torque, Real::MAX);
    for weight in [HEAVY, LIGHT] {
        let limited = spring_to_a_turned_post(weight, weight.mass * fix!(1000.0));
        assert_eq!(spring_to_a_turned_post(weight, Real::MAX), limited);
    }
    let last = spring_to_a_turned_post(HEAVY, Real::MAX)[119];
    assert_near(last.y, -fix!(0.4794), fix!(0.01));
    assert_near(last.z, fix!(0.8776), fix!(0.01));
}

#[test]
fn a_motor_joint_without_limits_reaches_the_wanted_speed() {
    for weight in [HEAVY, LIGHT] {
        let mut pair = post_and_body(weight, VEC3_ZERO);
        let mut def = MotorJointDef {
            linear_velocity: Vec3::new(fix!(0.5), Real::ZERO, Real::ZERO),
            max_velocity_force: Real::MAX,
            angular_velocity: Vec3::new(Real::ZERO, fix!(0.5), Real::ZERO),
            max_velocity_torque: Real::MAX,
            ..MotorJointDef::default()
        };
        joined_at_the_post(&mut def.base, &pair, VEC3_ZERO);
        create_motor_joint(&mut pair.world, &def);
        step(&mut pair.world, 30);
        let speed = body_get_linear_velocity(&pair.world, pair.body);
        assert_near(speed.x, fix!(0.5), fix!(0.02));
        assert_near(speed.y, Real::ZERO, fix!(0.02));
        let turning = body_get_angular_velocity(&pair.world, pair.body);
        assert_near(turning.y, fix!(0.5), fix!(0.02) + smallest_turn(weight));
    }
}

#[test]
fn a_motor_joint_spring_without_limits_pulls_a_body_back() {
    for weight in [HEAVY, LIGHT] {
        let mut pair = post_and_body(weight, beside(weight));
        let mut def = MotorJointDef {
            linear_hertz: fix!(4.0),
            linear_damping_ratio: fix!(1.0),
            max_spring_force: Real::MAX,
            angular_hertz: fix!(4.0),
            angular_damping_ratio: fix!(1.0),
            max_spring_torque: Real::MAX,
            ..MotorJointDef::default()
        };
        joined_at_the_post(&mut def.base, &pair, VEC3_ZERO);
        def.base.local_frame_a.q = make_quat_from_axis_angle(VEC3_AXIS_X, fix!(0.5));
        create_motor_joint(&mut pair.world, &def);
        step(&mut pair.world, 120);
        let place = body_get_position(&pair.world, pair.body);
        assert_near(place.x, Real::ZERO, fix!(0.02));
        let turn = body_get_transform(&pair.world, pair.body).q;
        let axis = rotate_vector(turn, VEC3_AXIS_Z);
        assert_near(axis.y, -fix!(0.4794), fix!(0.01) + smallest_turn(weight));
    }
}

#[test]
fn a_motor_joint_holds_no_more_than_its_limit() {
    let mut pair = post_and_body(HEAVY, VEC3_ZERO);
    let mut def = MotorJointDef {
        max_velocity_force: HEAVY.mass * GRAVITY / fix!(2.0),
        ..MotorJointDef::default()
    };
    joined_at_the_post(&mut def.base, &pair, VEC3_ZERO);
    create_motor_joint(&mut pair.world, &def);
    step(&mut pair.world, 60);
    let speed = body_get_linear_velocity(&pair.world, pair.body);
    assert_near(speed.y, -GRAVITY / fix!(2.0), fix!(0.02));
}

#[test]
fn a_push_is_over_its_cap_at_every_size() {
    for size in [fix!(1.0), fix!(1000.0), fix!(100000000.0)] {
        let flat = Vec2 {
            x: fix!(3.0) * size,
            y: -fix!(4.0) * size,
        };
        assert!(!impulse_over_cap2(flat, fix!(5.0) * size));
        assert!(impulse_over_cap2(flat, fix!(4.9) * size));
        let push = Vec3::new(fix!(2.0) * size, -fix!(3.0) * size, fix!(6.0) * size);
        assert!(!impulse_over_cap3(push, fix!(7.0) * size));
        assert!(impulse_over_cap3(push, fix!(6.9) * size));
    }
    let largest = Vec3::new(Real::MAX, Real::MIN, Real::MAX);
    assert!(impulse_over_cap3(largest, Real::MAX));
    assert!(!impulse_over_cap3(VEC3_ZERO, Real::MAX));
}
