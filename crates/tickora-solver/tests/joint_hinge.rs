mod common;
#[path = "common/joint_scene.rs"]
mod joint_scene;

use common::scene::{HEAVY, LIGHT, Weight, add_body, add_box, add_weight, assert_near, at, step};
use common::{SEED, from_f64, to_f64};
use joint_scene::{
    contacts_of, forget_pushes_every_tick, give_speed, give_turn, joint_events, joints_of, put_at,
    put_to_sleep, stop_from_turning, switch_off, switch_on, turn_into,
};
use tickora_solver::body::{
    body_apply_linear_impulse_to_center, body_get_angular_velocity, body_get_linear_velocity,
    body_get_position,
};
use tickora_solver::fix;
use tickora_solver::id::{BodyId, JointId};
use tickora_solver::inverse::{
    Inverse, InverseMatrix3, InverseVec3, scaled_point_mass, solve3_across_scales,
};
use tickora_solver::joint::{
    JointType, create_distance_joint, create_filter_joint, create_motor_joint,
    create_parallel_joint, create_prismatic_joint, create_revolute_joint, create_spherical_joint,
    create_weld_joint, destroy_joint, joint_get_angular_separation, joint_get_body_a,
    joint_get_body_b, joint_get_collide_connected, joint_get_constraint_force,
    joint_get_constraint_torque, joint_get_constraint_tuning, joint_get_force_threshold,
    joint_get_linear_separation, joint_get_local_frame_a, joint_get_local_frame_b,
    joint_get_torque_threshold, joint_get_type, joint_get_user_data, joint_get_world,
    joint_is_awake, joint_is_valid, joint_set_collide_connected, joint_set_constraint_tuning,
    joint_set_force_threshold, joint_set_local_frame_a, joint_set_local_frame_b,
    joint_set_torque_threshold, joint_set_user_data, joint_wake_bodies,
    prismatic_joint_enable_limit, prismatic_joint_enable_motor, prismatic_joint_enable_spring,
    prismatic_joint_get_lower_limit, prismatic_joint_get_max_motor_force,
    prismatic_joint_get_motor_force, prismatic_joint_get_motor_speed, prismatic_joint_get_speed,
    prismatic_joint_get_spring_damping_ratio, prismatic_joint_get_spring_hertz,
    prismatic_joint_get_target_translation, prismatic_joint_get_translation,
    prismatic_joint_get_upper_limit, prismatic_joint_is_limit_enabled,
    prismatic_joint_is_motor_enabled, prismatic_joint_is_spring_enabled,
    prismatic_joint_set_limits, prismatic_joint_set_max_motor_force,
    prismatic_joint_set_motor_speed, prismatic_joint_set_spring_damping_ratio,
    prismatic_joint_set_spring_hertz, prismatic_joint_set_target_translation,
    revolute_joint_enable_limit, revolute_joint_enable_motor, revolute_joint_enable_spring,
    revolute_joint_get_angle, revolute_joint_get_lower_limit, revolute_joint_get_max_motor_torque,
    revolute_joint_get_motor_speed, revolute_joint_get_motor_torque,
    revolute_joint_get_spring_damping_ratio, revolute_joint_get_spring_hertz,
    revolute_joint_get_target_angle, revolute_joint_get_upper_limit,
    revolute_joint_is_limit_enabled, revolute_joint_is_motor_enabled,
    revolute_joint_is_spring_enabled, revolute_joint_set_limits,
    revolute_joint_set_max_motor_torque, revolute_joint_set_motor_speed,
    revolute_joint_set_spring_damping_ratio, revolute_joint_set_spring_hertz,
    revolute_joint_set_target_angle,
};
use tickora_solver::math_functions::{
    PI, POS_ZERO, QUAT_IDENTITY, Quat, Transform, VEC3_AXIS_X, VEC3_AXIS_Z, VEC3_ZERO, Vec3,
    make_quat_from_axis_angle,
};
use tickora_solver::real::Real;
use tickora_solver::types::{
    BodyDef, BodyType, DistanceJointDef, FilterJointDef, JointDef, MotorJointDef, ParallelJointDef,
    PrismaticJointDef, RevoluteJointDef, ShapeDef, SphericalJointDef, WeldJointDef, WorldDef,
};
use tickora_solver::world::World;

const GRAVITY: Real = fix!(10.0);
const FAR: Real = fix!(100000.0);
const HALF_CUBE: Vec3 = Vec3 {
    x: fix!(0.5),
    y: fix!(0.5),
    z: fix!(0.5),
};
const KINDS: [JointType; 8] = [
    JointType::Parallel,
    JointType::Distance,
    JointType::Filter,
    JointType::Motor,
    JointType::Prismatic,
    JointType::Revolute,
    JointType::Spherical,
    JointType::Weld,
];

struct Pair {
    world: World,
    post: BodyId,
    body: BodyId,
}

fn world_without_gravity() -> World {
    World::new(&WorldDef {
        gravity: VEC3_ZERO,
        ..WorldDef::default()
    })
}

fn add_cube(world: &mut World, type_: BodyType, x: Real) -> BodyId {
    let place = at(x, Real::ZERO, Real::ZERO);
    add_box(world, type_, place, HALF_CUBE, &ShapeDef::default()).0
}

fn cube_over_the_ground() -> Pair {
    let mut world = world_without_gravity();
    let post = add_body(&mut world, BodyType::Static, POS_ZERO);
    let shape = ShapeDef {
        density: fix!(1.0),
        ..ShapeDef::default()
    };
    let place = at(Real::ZERO, fix!(4.0), Real::ZERO);
    let body = add_box(&mut world, BodyType::Dynamic, place, HALF_CUBE, &shape).0;
    Pair { world, post, body }
}

fn joined_at_the_cube(pair: &Pair) -> JointDef {
    let mut base = RevoluteJointDef::default().base;
    base.body_id_a = pair.post;
    base.body_id_b = pair.body;
    base.local_frame_a.p = Vec3::new(Real::ZERO, fix!(4.0), Real::ZERO);
    base
}

fn add_kind(world: &mut World, kind: JointType, base: JointDef) -> JointId {
    match kind {
        JointType::Parallel => {
            let def = ParallelJointDef {
                base,
                ..ParallelJointDef::default()
            };
            create_parallel_joint(world, &def)
        }
        JointType::Distance => {
            let def = DistanceJointDef {
                base,
                ..DistanceJointDef::default()
            };
            create_distance_joint(world, &def)
        }
        JointType::Filter => create_filter_joint(world, &FilterJointDef { base }),
        JointType::Motor => {
            let def = MotorJointDef {
                base,
                ..MotorJointDef::default()
            };
            create_motor_joint(world, &def)
        }
        JointType::Prismatic => {
            let def = PrismaticJointDef {
                base,
                ..PrismaticJointDef::default()
            };
            create_prismatic_joint(world, &def)
        }
        JointType::Revolute => {
            let def = RevoluteJointDef {
                base,
                ..RevoluteJointDef::default()
            };
            create_revolute_joint(world, &def)
        }
        JointType::Spherical => {
            let def = SphericalJointDef {
                base,
                ..SphericalJointDef::default()
            };
            create_spherical_joint(world, &def)
        }
        JointType::Weld => {
            let def = WeldJointDef {
                base,
                ..WeldJointDef::default()
            };
            create_weld_joint(world, &def)
        }
    }
}

fn step_and_destroy(pair: &mut Pair, joint: JointId) {
    step(&mut pair.world, 8);
    destroy_joint(&mut pair.world, joint, true);
    assert!(!joint_is_valid(&pair.world, joint));
}

fn arm(weight: Weight) -> Real {
    fix!(2.0) * weight.half
}

fn weight_times_arm(weight: Weight) -> Real {
    weight.mass * GRAVITY * arm(weight)
}

fn smallest_turn(weight: Weight) -> Real {
    let side = arm(weight);
    Real::EPSILON * fix!(6.0) / (weight.mass * side * side)
}

fn body_beside_a_post(weight: Weight, distance: Real) -> Pair {
    let mut world = World::new(&WorldDef::default());
    let post = add_body(&mut world, BodyType::Static, POS_ZERO);
    let body = add_weight(&mut world, weight, at(distance, Real::ZERO, Real::ZERO));
    Pair { world, post, body }
}

fn hinged(weight: Weight, change: impl Fn(&mut RevoluteJointDef)) -> (Pair, JointId) {
    let mut pair = body_beside_a_post(weight, arm(weight));
    let mut def = RevoluteJointDef::default();
    def.base.body_id_a = pair.post;
    def.base.body_id_b = pair.body;
    def.base.local_frame_b.p.x = -arm(weight);
    change(&mut def);
    let hinge = create_revolute_joint(&mut pair.world, &def);
    (pair, hinge)
}

fn on_a_slider(
    weight: Weight,
    turn: Quat,
    change: impl Fn(&mut PrismaticJointDef),
) -> (Pair, JointId) {
    let mut pair = body_beside_a_post(weight, Real::ZERO);
    let mut def = PrismaticJointDef::default();
    def.base.body_id_a = pair.post;
    def.base.body_id_b = pair.body;
    def.base.local_frame_a.q = turn;
    def.base.local_frame_b.q = turn;
    change(&mut def);
    let slider = create_prismatic_joint(&mut pair.world, &def);
    (pair, slider)
}

fn exact_turn_about_z(angle: Real) -> Quat {
    let half = to_f64(angle) / 2.0;
    Quat {
        v: Vec3::new(Real::ZERO, Real::ZERO, from_f64(half.sin())),
        s: from_f64(half.cos()),
    }
}

fn upright() -> Quat {
    make_quat_from_axis_angle(VEC3_AXIS_Z, fix!(1.5707963))
}

fn places(pair: &mut Pair, ticks: i32) -> Vec<Vec3> {
    let place_after_a_tick = |_| {
        step(&mut pair.world, 1);
        let place = body_get_position(&pair.world, pair.body);
        Vec3::new(place.x, place.y, place.z)
    };
    (0..ticks).map(place_after_a_tick).collect()
}

fn hinge_places(weight: Weight, change: impl Fn(&mut RevoluteJointDef)) -> Vec<Vec3> {
    places(&mut hinged(weight, change).0, 90)
}

fn slider_places(weight: Weight, change: impl Fn(&mut PrismaticJointDef)) -> Vec<Vec3> {
    let (mut pair, _) = on_a_slider(weight, upright(), change);
    places(&mut pair, 90)
}

#[test]
fn every_joint_answers_the_shared_questions() {
    for kind in KINDS {
        let mut pair = cube_over_the_ground();
        let base = joined_at_the_cube(&pair);
        let world = &mut pair.world;
        let joint = add_kind(world, kind, base);
        assert!(joint_is_valid(world, joint));
        assert_eq!(joint_get_type(world, joint), kind);
        assert_eq!(joint_get_body_a(world, joint), pair.post);
        assert_eq!(joint_get_body_b(world, joint), pair.body);
        assert_eq!(joint_get_world(world, joint).index1, world.world_id + 1);
        assert_eq!(joint_get_world(world, joint).generation, world.generation);

        let frame_a = Transform {
            p: Vec3::new(fix!(0.1), fix!(0.2), fix!(0.3)),
            q: QUAT_IDENTITY,
        };
        joint_set_local_frame_a(world, joint, frame_a);
        assert_eq!(joint_get_local_frame_a(world, joint), frame_a);
        let frame_b = Transform {
            p: Vec3::new(-fix!(0.4), fix!(0.5), -fix!(0.6)),
            q: QUAT_IDENTITY,
        };
        joint_set_local_frame_b(world, joint, frame_b);
        assert_eq!(joint_get_local_frame_b(world, joint), frame_b);
        assert_eq!(joint_get_local_frame_a(world, joint), frame_a);

        joint_set_collide_connected(world, joint, true);
        assert!(joint_get_collide_connected(world, joint));
        joint_set_collide_connected(world, joint, false);
        assert!(!joint_get_collide_connected(world, joint));

        joint_set_user_data(world, joint, 77);
        assert_eq!(joint_get_user_data(world, joint), 77);
        assert_eq!(
            joint_get_constraint_tuning(world, joint),
            (fix!(60.0), fix!(2.0))
        );
        joint_set_constraint_tuning(world, joint, fix!(90.0), fix!(3.0));
        assert_eq!(
            joint_get_constraint_tuning(world, joint),
            (fix!(90.0), fix!(3.0))
        );
        assert_eq!(joint_get_force_threshold(world, joint), Real::MAX);
        joint_set_force_threshold(world, joint, fix!(100.0));
        assert_eq!(joint_get_force_threshold(world, joint), fix!(100.0));
        assert_eq!(joint_get_torque_threshold(world, joint), Real::MAX);
        joint_set_torque_threshold(world, joint, fix!(200.0));
        assert_eq!(joint_get_torque_threshold(world, joint), fix!(200.0));
        joint_wake_bodies(world, joint);

        assert_eq!(joint_get_constraint_force(world, joint), VEC3_ZERO);
        assert_eq!(joint_get_constraint_torque(world, joint), VEC3_ZERO);
        let turned_apart = joint_get_angular_separation(world, joint);
        assert_near(turned_apart, Real::ZERO, fix!(0.001));

        joint_set_local_frame_a(world, joint, base.local_frame_a);
        joint_set_local_frame_b(world, joint, base.local_frame_b);
        step_and_destroy(&mut pair, joint);
    }
}

#[test]
fn a_slider_keeps_its_settings() {
    let mut pair = cube_over_the_ground();
    let base = joined_at_the_cube(&pair);
    let slider = add_kind(&mut pair.world, JointType::Prismatic, base);
    let world = &mut pair.world;
    prismatic_joint_enable_spring(world, slider, true);
    assert!(prismatic_joint_is_spring_enabled(world, slider));
    prismatic_joint_set_spring_hertz(world, slider, fix!(5.0));
    assert_eq!(prismatic_joint_get_spring_hertz(world, slider), fix!(5.0));
    prismatic_joint_set_spring_damping_ratio(world, slider, fix!(0.5));
    assert_eq!(
        prismatic_joint_get_spring_damping_ratio(world, slider),
        fix!(0.5)
    );
    prismatic_joint_set_target_translation(world, slider, fix!(1.0));
    assert_eq!(
        prismatic_joint_get_target_translation(world, slider),
        fix!(1.0)
    );
    prismatic_joint_enable_limit(world, slider, true);
    assert!(prismatic_joint_is_limit_enabled(world, slider));
    prismatic_joint_set_limits(world, slider, -fix!(2.0), fix!(2.0));
    assert_eq!(prismatic_joint_get_lower_limit(world, slider), -fix!(2.0));
    assert_eq!(prismatic_joint_get_upper_limit(world, slider), fix!(2.0));
    prismatic_joint_enable_motor(world, slider, true);
    assert!(prismatic_joint_is_motor_enabled(world, slider));
    prismatic_joint_set_motor_speed(world, slider, fix!(1.5));
    assert_eq!(prismatic_joint_get_motor_speed(world, slider), fix!(1.5));
    prismatic_joint_set_max_motor_force(world, slider, fix!(30.0));
    assert_eq!(
        prismatic_joint_get_max_motor_force(world, slider),
        fix!(30.0)
    );
    assert_eq!(prismatic_joint_get_motor_force(world, slider), Real::ZERO);
    assert_eq!(prismatic_joint_get_translation(world, slider), Real::ZERO);
    assert_eq!(prismatic_joint_get_speed(world, slider), Real::ZERO);
    step_and_destroy(&mut pair, slider);
}

#[test]
fn a_hinge_keeps_its_settings() {
    let mut pair = cube_over_the_ground();
    let base = joined_at_the_cube(&pair);
    let hinge = add_kind(&mut pair.world, JointType::Revolute, base);
    let world = &mut pair.world;
    revolute_joint_enable_spring(world, hinge, true);
    assert!(revolute_joint_is_spring_enabled(world, hinge));
    revolute_joint_set_spring_hertz(world, hinge, fix!(5.0));
    assert_eq!(revolute_joint_get_spring_hertz(world, hinge), fix!(5.0));
    revolute_joint_set_spring_damping_ratio(world, hinge, fix!(0.5));
    assert_eq!(
        revolute_joint_get_spring_damping_ratio(world, hinge),
        fix!(0.5)
    );
    revolute_joint_set_target_angle(world, hinge, fix!(0.5));
    assert_eq!(revolute_joint_get_target_angle(world, hinge), fix!(0.5));
    assert_eq!(revolute_joint_get_angle(world, hinge), Real::ZERO);
    revolute_joint_enable_limit(world, hinge, true);
    assert!(revolute_joint_is_limit_enabled(world, hinge));
    revolute_joint_set_limits(world, hinge, -fix!(1.0), fix!(1.0));
    assert_eq!(revolute_joint_get_lower_limit(world, hinge), -fix!(1.0));
    assert_eq!(revolute_joint_get_upper_limit(world, hinge), fix!(1.0));
    revolute_joint_enable_motor(world, hinge, true);
    assert!(revolute_joint_is_motor_enabled(world, hinge));
    revolute_joint_set_motor_speed(world, hinge, fix!(2.0));
    assert_eq!(revolute_joint_get_motor_speed(world, hinge), fix!(2.0));
    revolute_joint_set_max_motor_torque(world, hinge, fix!(40.0));
    assert_eq!(
        revolute_joint_get_max_motor_torque(world, hinge),
        fix!(40.0)
    );
    assert_eq!(revolute_joint_get_motor_torque(world, hinge), Real::ZERO);
    step_and_destroy(&mut pair, hinge);
}

#[test]
fn a_joint_corrects_a_wrong_speed() {
    let mut pair = cube_over_the_ground();
    let base = joined_at_the_cube(&pair);
    add_kind(&mut pair.world, JointType::Prismatic, base);
    let push = Vec3::new(Real::ZERO, fix!(1.0), -fix!(0.5));
    give_speed(&mut pair.world, pair.body, push);
    step(&mut pair.world, 30);
    let speed = body_get_linear_velocity(&pair.world, pair.body);
    assert!(speed.y.abs() < fix!(0.025) && speed.z.abs() < fix!(0.025));

    let mut pair = cube_over_the_ground();
    let base = joined_at_the_cube(&pair);
    add_kind(&mut pair.world, JointType::Revolute, base);
    let turn = Vec3::new(fix!(0.5), -fix!(0.25), Real::ZERO);
    give_turn(&mut pair.world, pair.body, turn);
    step(&mut pair.world, 30);
    let turning = body_get_angular_velocity(&pair.world, pair.body);
    assert!(turning.x.abs() < fix!(0.025) && turning.y.abs() < fix!(0.025));
}

#[test]
fn a_new_joint_clears_the_contacts_of_its_bodies() {
    let mut world = world_without_gravity();
    let one = add_cube(&mut world, BodyType::Dynamic, Real::ZERO);
    let two = add_cube(&mut world, BodyType::Dynamic, fix!(0.5));
    step(&mut world, 1);
    assert!(contacts_of(&world, one) > 0);
    let mut base = RevoluteJointDef::default().base;
    base.body_id_a = one;
    base.body_id_b = two;
    let hinge = add_kind(&mut world, JointType::Revolute, base);
    assert_eq!(contacts_of(&world, one), 0);
    assert_eq!(contacts_of(&world, two), 0);
    step(&mut world, 1);
    assert_eq!(contacts_of(&world, one), 0);

    joint_set_collide_connected(&mut world, hinge, true);
    step(&mut world, 1);
    assert!(contacts_of(&world, one) > 0);
    joint_set_collide_connected(&mut world, hinge, false);
    assert_eq!(contacts_of(&world, one), 0);
}

#[test]
fn a_joint_outlives_bodies_that_stop_moving() {
    let mut world = world_without_gravity();
    let one = add_cube(&mut world, BodyType::Dynamic, Real::ZERO);
    let two = add_cube(&mut world, BodyType::Dynamic, fix!(2.0));
    let mut base = WeldJointDef::default().base;
    base.body_id_a = one;
    base.body_id_b = two;
    let weld = add_kind(&mut world, JointType::Weld, base);
    turn_into(&mut world, one, BodyType::Static);
    turn_into(&mut world, two, BodyType::Kinematic);
    step(&mut world, 1);
    switch_off(&mut world, two);
    step(&mut world, 1);
    switch_on(&mut world, two);
    step(&mut world, 1);
    assert!(joint_is_valid(&world, weld));
    turn_into(&mut world, two, BodyType::Dynamic);
    step(&mut world, 1);
    assert!(joint_is_awake(&world, weld));

    let three = add_cube(&mut world, BodyType::Kinematic, fix!(4.0));
    base.body_id_b = three;
    let hinge = add_kind(&mut world, JointType::Revolute, base);
    switch_off(&mut world, three);
    switch_on(&mut world, three);
    step(&mut world, 1);
    assert!(!joint_is_awake(&world, hinge));
}

#[test]
fn a_joint_between_sleeping_bodies_joins_their_sleep() {
    let mut world = world_without_gravity();
    let one = add_cube(&mut world, BodyType::Dynamic, Real::ZERO);
    let two = add_cube(&mut world, BodyType::Dynamic, fix!(2.0));
    put_to_sleep(&mut world, one);
    put_to_sleep(&mut world, two);
    let mut base = RevoluteJointDef::default().base;
    base.body_id_a = one;
    base.body_id_b = two;
    base.local_frame_a.p.x = fix!(1.0);
    base.local_frame_b.p.x = -fix!(1.0);
    let hinge = add_kind(&mut world, JointType::Revolute, base);
    assert!(!joint_is_awake(&world, hinge));
    assert_eq!(joint_get_local_frame_a(&world, hinge), base.local_frame_a);
    joint_wake_bodies(&mut world, hinge);
    assert!(joint_is_awake(&world, hinge));
    step(&mut world, 1);

    let mut disabled = world_without_gravity();
    let def = BodyDef {
        type_: BodyType::Dynamic,
        is_enabled: false,
        ..BodyDef::default()
    };
    base.body_id_a = tickora_solver::body::create_body(&mut disabled, &def);
    base.body_id_b = add_cube(&mut disabled, BodyType::Dynamic, fix!(2.0));
    let hinge = add_kind(&mut disabled, JointType::Revolute, base);
    step(&mut disabled, 1);
    assert!(!joint_is_awake(&disabled, hinge));
    switch_on(&mut disabled, base.body_id_a);
    assert!(joint_is_awake(&disabled, hinge));
}

#[test]
fn destroying_a_joint_keeps_the_others() {
    for removed in 0..3 {
        let mut pair = cube_over_the_ground();
        let base = joined_at_the_cube(&pair);
        let kinds = [
            JointType::Revolute,
            JointType::Prismatic,
            JointType::Spherical,
        ];
        let joints = kinds.map(|kind| add_kind(&mut pair.world, kind, base));
        destroy_joint(&mut pair.world, joints[removed], false);
        let left: Vec<_> = (0..3).rev().filter(|&index| index != removed).collect();
        let wanted: Vec<_> = left.iter().map(|&index| joints[index]).collect();
        for body in [pair.post, pair.body] {
            assert_eq!(joints_of(&pair.world, body), wanted);
        }
        for index in left {
            assert_eq!(joint_get_type(&pair.world, joints[index]), kinds[index]);
        }
        let next = add_kind(&mut pair.world, JointType::Weld, base);
        assert_eq!(next.index1, joints[removed].index1);
        assert!(joint_is_valid(&pair.world, next));
        assert!(!joint_is_valid(&pair.world, joints[removed]));
        destroy_joint(&mut pair.world, wanted[1], false);
        for body in [pair.post, pair.body] {
            assert_eq!(joints_of(&pair.world, body), [next, wanted[0]]);
        }
        step(&mut pair.world, 2);
    }
}

#[test]
fn a_joint_reports_a_load_over_its_threshold() {
    let events = |force: Real, torque: Real| {
        let (mut pair, hinge) = hinged(HEAVY, |def| {
            def.enable_motor = true;
            def.max_motor_torque = Real::MAX;
            def.base.user_data = 9;
        });
        joint_set_force_threshold(&mut pair.world, hinge, force);
        joint_set_torque_threshold(&mut pair.world, hinge, torque);
        step(&mut pair.world, 30);
        let found = joint_events(&pair.world);
        assert!(
            found
                .iter()
                .all(|event| event.joint_id == hinge && event.user_data == 9)
        );
        found.len()
    };
    let load = HEAVY.mass * GRAVITY;
    let torque = weight_times_arm(HEAVY);
    assert_eq!(events(load * fix!(0.9), Real::MAX), 1);
    assert_eq!(events(load * fix!(1.1), Real::MAX), 0);
    assert_eq!(events(Real::MAX, torque * fix!(0.9)), 1);
    assert_eq!(events(Real::MAX, torque * fix!(1.1)), 0);
}

#[test]
fn a_hinge_measures_its_angle_and_how_far_it_is_apart() {
    let mut pair = cube_over_the_ground();
    let base = joined_at_the_cube(&pair);
    let hinge = add_kind(&mut pair.world, JointType::Revolute, base);
    let world = &mut pair.world;
    let place = at(fix!(0.3), fix!(4.4), Real::ZERO);
    for angle in [fix!(-3.1), fix!(-1.0), fix!(0.25), fix!(2.0), fix!(3.1)] {
        let turn = exact_turn_about_z(angle);
        put_at(world, pair.body, place, turn);
        assert_near(revolute_joint_get_angle(world, hinge), angle, fix!(0.0002));
        let apart = joint_get_linear_separation(world, hinge);
        assert_near(apart, fix!(0.5), fix!(0.0001));
        let turned_apart = joint_get_angular_separation(world, hinge);
        assert_near(turned_apart, Real::ZERO, fix!(0.01));
    }
    revolute_joint_set_limits(world, hinge, -fix!(1.0), fix!(1.0));
    revolute_joint_enable_limit(world, hinge, true);
    for (angle, wanted) in [
        (fix!(0.5), Real::ZERO),
        (fix!(1.5), fix!(1.5)),
        (fix!(-1.5), fix!(1.5)),
    ] {
        let turn = exact_turn_about_z(angle);
        put_at(world, pair.body, place, turn);
        let turned_apart = joint_get_angular_separation(world, hinge);
        assert_near(turned_apart, wanted, fix!(0.01));
    }
}

#[test]
fn a_slider_measures_its_way_its_speed_and_how_far_it_is_apart() {
    let mut pair = cube_over_the_ground();
    let base = joined_at_the_cube(&pair);
    let slider = add_kind(&mut pair.world, JointType::Prismatic, base);
    let world = &mut pair.world;
    let place = at(fix!(1.5), fix!(4.4), Real::ZERO);
    put_at(world, pair.body, place, QUAT_IDENTITY);
    let speed = Vec3::new(fix!(0.75), fix!(2.0), Real::ZERO);
    give_speed(world, pair.body, speed);
    assert_near(
        prismatic_joint_get_translation(world, slider),
        fix!(1.5),
        fix!(0.0001),
    );
    assert_eq!(prismatic_joint_get_speed(world, slider), fix!(0.75));
    let apart = joint_get_linear_separation(world, slider);
    assert_near(apart, fix!(0.4), fix!(0.0001));
    prismatic_joint_enable_limit(world, slider, true);
    for (lower, upper) in [(fix!(-1.0), fix!(1.2)), (fix!(1.8), fix!(3.0))] {
        prismatic_joint_set_limits(world, slider, lower, upper);
        let apart = joint_get_linear_separation(world, slider);
        assert_near(apart, fix!(0.5), fix!(0.0001));
    }
}

#[test]
fn a_slider_on_a_turning_post_counts_the_turn_in_its_speed() {
    let mut world = world_without_gravity();
    let post = add_body(&mut world, BodyType::Kinematic, POS_ZERO);
    let place = at(fix!(2.0), fix!(1.0), Real::ZERO);
    let body = add_box(
        &mut world,
        BodyType::Dynamic,
        place,
        HALF_CUBE,
        &ShapeDef::default(),
    )
    .0;
    let mut base = PrismaticJointDef::default().base;
    base.body_id_a = post;
    base.body_id_b = body;
    let slider = add_kind(&mut world, JointType::Prismatic, base);
    let turn = Vec3::new(Real::ZERO, Real::ZERO, fix!(0.5));
    give_turn(&mut world, post, turn);
    assert_eq!(prismatic_joint_get_speed(&world, slider), fix!(0.5));
}

#[test]
fn limits_are_put_in_order_and_kept_under_half_a_turn() {
    let widest = fix!(0.99) * PI;
    let (mut pair, hinge) = hinged(HEAVY, |def| {
        def.lower_angle = FAR;
        def.upper_angle = -FAR;
        def.target_angle = FAR;
    });
    let world = &mut pair.world;
    assert_eq!(revolute_joint_get_lower_limit(world, hinge), -widest);
    assert_eq!(revolute_joint_get_upper_limit(world, hinge), widest);
    assert_eq!(revolute_joint_get_target_angle(world, hinge), PI);
    revolute_joint_set_limits(world, hinge, fix!(0.5), -Real::EPSILON);
    assert_eq!(revolute_joint_get_lower_limit(world, hinge), -Real::EPSILON);
    assert_eq!(revolute_joint_get_upper_limit(world, hinge), fix!(0.5));
    revolute_joint_set_limits(world, hinge, Real::MAX, Real::MIN);
    assert_eq!(revolute_joint_get_lower_limit(world, hinge), -widest);
    assert_eq!(revolute_joint_get_upper_limit(world, hinge), widest);

    let (mut pair, slider) = on_a_slider(HEAVY, QUAT_IDENTITY, |_| {});
    prismatic_joint_set_limits(&mut pair.world, slider, FAR, -FAR);
    assert_eq!(prismatic_joint_get_lower_limit(&pair.world, slider), -FAR);
    assert_eq!(prismatic_joint_get_upper_limit(&pair.world, slider), FAR);
}

#[test]
fn a_hinge_stops_at_both_limits() {
    for weight in [HEAVY, LIGHT] {
        for direction in [fix!(1.0), fix!(-1.0)] {
            let (mut pair, hinge) = hinged(weight, |def| {
                def.enable_limit = true;
                def.lower_angle = -fix!(0.4);
                def.upper_angle = fix!(0.6);
                def.enable_motor = true;
                def.motor_speed = direction;
                def.max_motor_torque = fix!(3.0) * weight_times_arm(weight);
            });
            step(&mut pair.world, 180);
            let angle = revolute_joint_get_angle(&pair.world, hinge);
            let wanted = if direction > Real::ZERO {
                fix!(0.6)
            } else {
                -fix!(0.4)
            };
            assert_near(angle, wanted, fix!(0.02));
        }
    }
}

#[test]
fn equal_limits_hold_a_joint_still() {
    for weight in [HEAVY, LIGHT] {
        let (mut pair, hinge) = hinged(weight, |def| def.enable_limit = true);
        let (mut lift, slider) = on_a_slider(weight, upright(), |def| def.enable_limit = true);
        for _ in 0..120 {
            step(&mut pair.world, 1);
            let angle = revolute_joint_get_angle(&pair.world, hinge);
            assert_near(angle, Real::ZERO, fix!(0.02));
            step(&mut lift.world, 1);
            let moved = prismatic_joint_get_translation(&lift.world, slider);
            assert_near(moved, Real::ZERO, fix!(0.005));
        }
    }
}

#[test]
fn limits_that_are_never_reached_change_nothing() {
    for weight in [HEAVY, LIGHT] {
        let free = slider_places(weight, |_| {});
        let limited = slider_places(weight, |def| {
            def.enable_limit = true;
            def.lower_translation = -FAR;
            def.upper_translation = FAR;
        });
        assert_eq!(limited, free);
        assert!(free[89].y < -fix!(10.0));
    }
}

#[test]
fn a_motor_without_a_limit_moves_like_a_strong_one() {
    for weight in [HEAVY, LIGHT] {
        let hinge = |torque: Real| {
            hinge_places(weight, |def| {
                def.enable_motor = true;
                def.motor_speed = fix!(1.0);
                def.max_motor_torque = torque;
            })
        };
        let strong = hinge(weight.mass * fix!(1000.0));
        assert_eq!(hinge(Real::MAX), strong);
        assert!(strong[89].y > fix!(0.98) * arm(weight));
        let slider = |force: Real| {
            slider_places(weight, |def| {
                def.enable_motor = true;
                def.motor_speed = fix!(1.0);
                def.max_motor_force = force;
            })
        };
        let strong = slider(weight.mass * fix!(1000.0));
        assert_eq!(slider(Real::MAX), strong);
        assert_near(strong[89].y, fix!(1.5), fix!(0.03));
    }
}

#[test]
fn the_smallest_motor_does_nothing() {
    for weight in [HEAVY, LIGHT] {
        let hinge = hinge_places(weight, |def| {
            def.enable_motor = true;
            def.motor_speed = fix!(1.0);
            def.max_motor_torque = Real::EPSILON;
        });
        assert_eq!(hinge, hinge_places(weight, |_| {}));
        let slider = slider_places(weight, |def| {
            def.enable_motor = true;
            def.motor_speed = fix!(1.0);
            def.max_motor_force = Real::EPSILON;
        });
        assert_eq!(slider, slider_places(weight, |_| {}));
    }
}

#[test]
fn a_motor_holds_a_weight_and_no_more_than_its_limit() {
    for weight in [HEAVY, LIGHT] {
        let load = weight.mass * GRAVITY;
        let torque = weight_times_arm(weight);
        let (mut pair, hinge) = hinged(weight, |def| {
            def.enable_motor = true;
            def.max_motor_torque = fix!(2.0) * torque;
        });
        step(&mut pair.world, 60);
        let held = revolute_joint_get_motor_torque(&pair.world, hinge);
        assert_near(held, torque, torque / fix!(20.0));
        let reported = joint_get_constraint_torque(&mut pair.world, hinge);
        assert_near(reported.z, fix!(2.0) * held, torque / fix!(100.0));
        assert_near(reported.x, Real::ZERO, torque / fix!(100.0));

        let (mut lift, slider) = on_a_slider(weight, upright(), |def| {
            def.enable_motor = true;
            def.max_motor_force = fix!(2.0) * load;
        });
        step(&mut lift.world, 60);
        let held = prismatic_joint_get_motor_force(&lift.world, slider);
        assert_near(held, load, load / fix!(50.0));
        let place = body_get_position(&lift.world, lift.body);
        assert_near(place.y, Real::ZERO, fix!(0.01));

        prismatic_joint_set_max_motor_force(&mut lift.world, slider, load / fix!(2.0));
        joint_wake_bodies(&mut lift.world, slider);
        step(&mut lift.world, 60);
        let held = prismatic_joint_get_motor_force(&lift.world, slider);
        assert_near(held, load / fix!(2.0), load / fix!(50.0));
        let speed = prismatic_joint_get_speed(&lift.world, slider);
        assert_near(speed, -GRAVITY / fix!(2.0), fix!(0.1));
    }
}

#[test]
fn a_spring_brings_a_joint_to_its_target() {
    for weight in [HEAVY, LIGHT] {
        let (mut pair, hinge) = hinged(weight, |def| {
            def.enable_spring = true;
            def.hertz = fix!(4.0);
            def.damping_ratio = fix!(1.0);
            def.target_angle = fix!(1.2);
        });
        pair.world.gravity = VEC3_ZERO;
        step(&mut pair.world, 120);
        let angle = revolute_joint_get_angle(&pair.world, hinge);
        assert_near(angle, fix!(1.2), fix!(0.01) + smallest_turn(weight));

        let (mut pair, slider) = on_a_slider(weight, QUAT_IDENTITY, |def| {
            def.enable_spring = true;
            def.hertz = fix!(4.0);
            def.damping_ratio = fix!(1.0);
            def.target_translation = -fix!(0.7);
        });
        step(&mut pair.world, 120);
        let moved = prismatic_joint_get_translation(&pair.world, slider);
        assert_near(moved, -fix!(0.7), fix!(0.01));
    }
}

#[test]
fn turning_a_part_of_a_joint_off_forgets_its_push() {
    let (mut pair, hinge) = hinged(HEAVY, |def| {
        def.enable_motor = true;
        def.max_motor_torque = Real::MAX;
    });
    step(&mut pair.world, 10);
    assert!(revolute_joint_get_motor_torque(&pair.world, hinge) > Real::ZERO);
    revolute_joint_enable_motor(&mut pair.world, hinge, true);
    assert!(revolute_joint_get_motor_torque(&pair.world, hinge) > Real::ZERO);
    revolute_joint_enable_motor(&mut pair.world, hinge, false);
    assert_eq!(
        revolute_joint_get_motor_torque(&pair.world, hinge),
        Real::ZERO
    );

    let (mut pair, slider) = on_a_slider(HEAVY, upright(), |def| def.enable_limit = true);
    step(&mut pair.world, 10);
    let carried = |pair: &Pair| joint_get_constraint_force(&pair.world, slider).z.abs();
    let before = carried(&pair);
    assert!(before > Real::ZERO);
    prismatic_joint_enable_limit(&mut pair.world, slider, false);
    assert!(carried(&pair) < before / fix!(100.0));
}

#[test]
fn a_joint_brings_a_misplaced_body_back() {
    let turn = make_quat_from_axis_angle(VEC3_AXIS_X, fix!(0.4));
    let place = at(fix!(0.2), fix!(4.1), fix!(0.1));
    for kind in [JointType::Prismatic, JointType::Revolute] {
        let mut pair = cube_over_the_ground();
        let base = joined_at_the_cube(&pair);
        let joint = add_kind(&mut pair.world, kind, base);
        put_at(&mut pair.world, pair.body, place, turn);
        assert!(joint_get_angular_separation(&pair.world, joint) > fix!(0.3));
        step(&mut pair.world, 120);
        let turned_apart = joint_get_angular_separation(&pair.world, joint);
        assert_near(turned_apart, Real::ZERO, fix!(0.01));
        let apart = joint_get_linear_separation(&pair.world, joint);
        assert_near(apart, Real::ZERO, fix!(0.005));
    }
}

#[test]
fn a_slider_never_passes_its_limits() {
    for weight in [HEAVY, LIGHT] {
        for direction in [fix!(1.0), fix!(-1.0)] {
            let (mut pair, slider) = on_a_slider(weight, QUAT_IDENTITY, |def| {
                def.enable_limit = true;
                def.lower_translation = -fix!(0.6);
                def.upper_translation = fix!(0.6);
            });
            let speed = Vec3::new(fix!(2.0) * direction, Real::ZERO, Real::ZERO);
            give_speed(&mut pair.world, pair.body, speed);
            let mut farthest = Real::ZERO;
            for _ in 0..60 {
                step(&mut pair.world, 1);
                let moved = prismatic_joint_get_translation(&pair.world, slider);
                farthest = farthest.max(moved * direction);
            }
            assert_near(farthest, fix!(0.6), fix!(0.005));
        }
    }
}

#[test]
fn a_slider_is_braked_only_in_the_last_quarter_before_a_limit() {
    let tick = fix!(0.015625);
    for (direction, start) in [(fix!(-1.0), fix!(0.375)), (fix!(1.0), fix!(0.625))] {
        let (mut pair, slider) = on_a_slider(HEAVY, QUAT_IDENTITY, |def| {
            def.enable_limit = true;
            def.lower_translation = -start;
            def.upper_translation = Real::ONE - start;
        });
        let speed = Vec3::new(fix!(32.0) * direction, Real::ZERO, Real::ZERO);
        give_speed(&mut pair.world, pair.body, speed);
        pair.world.step(tick, 1);
        let moved = prismatic_joint_get_translation(&pair.world, slider);
        assert_near(moved * direction, fix!(0.5), fix!(0.001));
    }
}

#[test]
fn a_joint_is_no_stiffer_than_the_step_allows() {
    let swing = |hertz: Real| hinge_places(HEAVY, |def| def.base.constraint_hertz = hertz);
    assert_eq!(swing(fix!(500.0)), swing(fix!(100.0)));
    assert_ne!(swing(fix!(500.0)), swing(fix!(10.0)));
}

#[test]
fn joints_hold_without_warm_starting() {
    let (mut pair, hinge) = hinged(HEAVY, |_| {});
    forget_pushes_every_tick(&mut pair.world);
    let (mut other, slider) = on_a_slider(HEAVY, QUAT_IDENTITY, |_| {});
    forget_pushes_every_tick(&mut other.world);
    for _ in 0..120 {
        step(&mut pair.world, 1);
        let apart = joint_get_linear_separation(&pair.world, hinge);
        assert!(apart < fix!(0.05), "{} apart", apart.raw());
        step(&mut other.world, 1);
        let apart = joint_get_linear_separation(&other.world, slider);
        assert!(apart < fix!(0.05), "{} apart", apart.raw());
    }
}

#[test]
fn a_slider_of_bodies_that_cannot_turn_has_no_motor_and_no_limit() {
    let (mut pair, slider) = on_a_slider(HEAVY, QUAT_IDENTITY, |def| {
        def.enable_motor = true;
        def.motor_speed = fix!(1.0);
        def.max_motor_force = Real::MAX;
        def.enable_limit = true;
    });
    stop_from_turning(&mut pair.world, pair.body);
    step(&mut pair.world, 10);
    let moved = prismatic_joint_get_translation(&pair.world, slider);
    assert_eq!(moved, Real::ZERO);
    let push = Vec3::new(HEAVY.mass, Real::ZERO, Real::ZERO);
    body_apply_linear_impulse_to_center(&mut pair.world, pair.body, push, true);
    step(&mut pair.world, 60);
    let place = body_get_position(&pair.world, pair.body);
    assert_near(place.x, fix!(1.0), fix!(0.02));
    assert_near(place.y, Real::ZERO, fix!(0.005));
}

type Matrix = [[f64; 3]; 3];

fn random_unit(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (*state >> 11) as f64 / 9007199254740992.0
}

fn random_between(state: &mut u64, low: f64, high: f64) -> f64 {
    low + (high - low) * random_unit(state)
}

fn times(a: Matrix, b: Matrix) -> Matrix {
    std::array::from_fn(|row| {
        std::array::from_fn(|column| (0..3).map(|k| a[row][k] * b[k][column]).sum())
    })
}

fn turned_diagonal(state: &mut u64) -> Matrix {
    let raw: [f64; 4] = std::array::from_fn(|_| random_between(state, -1.0, 1.0));
    let size = raw.iter().map(|part| part * part).sum::<f64>().sqrt();
    let [x, y, z, w] = raw.map(|part| part / size);
    let turn = [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
        ],
        [
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
        ],
        [
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ];
    let sizes: [f64; 3] = std::array::from_fn(|_| random_between(state, 0.0, 10.0));
    let stretched = turn.map(|row| std::array::from_fn(|column| row[column] * sizes[column]));
    let back = std::array::from_fn(|row| std::array::from_fn(|column| turn[column][row]));
    times(stretched, back)
}

fn inverse_from_f64(value: f64) -> Inverse {
    Inverse::from_raw((value * (1u64 << 40) as f64).round() as i64)
}

fn inverse_to_f64(value: Inverse) -> f64 {
    value.raw() as f64 / (1u64 << 40) as f64
}

fn inverse_matrix(m: Matrix) -> InverseMatrix3 {
    let column = |index: usize| InverseVec3 {
        x: inverse_from_f64(m[0][index]),
        y: inverse_from_f64(m[1][index]),
        z: inverse_from_f64(m[2][index]),
    };
    InverseMatrix3 {
        cx: column(0),
        cy: column(1),
        cz: column(2),
    }
}

fn matrix_to_f64(m: InverseMatrix3) -> Matrix {
    let [x, y, z] = [m.cx, m.cy, m.cz].map(|v| [v.x, v.y, v.z].map(inverse_to_f64));
    std::array::from_fn(|row| [x[row], y[row], z[row]])
}

fn cross_matrix(arm: [f64; 3]) -> Matrix {
    let [x, y, z] = arm;
    [[0.0, -z, y], [z, 0.0, -x], [-y, x, 0.0]]
}

fn determinant(m: Matrix) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

fn random_arm(state: &mut u64, size: f64) -> Vec3 {
    let mut part = || from_f64(random_between(state, -size, size));
    Vec3::new(part(), part(), part())
}

fn parts(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z].map(to_f64)
}

#[test]
fn a_point_is_held_by_the_right_mass() {
    let mut state = SEED;
    let mut worst_mass: f64 = 0.0;
    let mut worst_push: f64 = 0.0;
    let mut solved = 0;
    for case in 0..1000 {
        let mass_a = if case % 11 == 0 {
            0.0
        } else {
            random_between(&mut state, 0.0, 10.0)
        };
        let mass_a = inverse_from_f64(mass_a);
        let mass_b = inverse_from_f64(random_between(&mut state, 0.0, 10.0));
        let inertia_a = inverse_matrix(turned_diagonal(&mut state));
        let inertia_b = inverse_matrix(turned_diagonal(&mut state));
        let arm_a = random_arm(&mut state, 5.0);
        let arm_b = random_arm(&mut state, 5.0);
        let wrong_speed = random_arm(&mut state, 10.0);

        let got = scaled_point_mass(mass_a, inertia_a, arm_a, mass_b, inertia_b, arm_b);
        let mass = inverse_to_f64(mass_a) + inverse_to_f64(mass_b);
        let turning = [(inertia_a, arm_a), (inertia_b, arm_b)].map(|(inertia, arm)| {
            let arm = cross_matrix(parts(arm));
            times(times(arm, matrix_to_f64(inertia)), arm)
        });
        let wanted: Matrix = std::array::from_fn(|row| {
            std::array::from_fn(|column| {
                let straight = if row == column { mass } else { 0.0 };
                straight - turning[0][row][column] - turning[1][row][column]
            })
        });
        let found = matrix_to_f64(got);
        for row in 0..3 {
            for column in 0..3 {
                worst_mass = worst_mass.max((found[row][column] - wanted[row][column]).abs());
            }
        }

        let whole = determinant(wanted);
        if whole < 1.0 {
            continue;
        }
        solved += 1;
        let push = parts(solve3_across_scales(got, wrong_speed));
        let speed = parts(wrong_speed);
        for (axis, &part) in push.iter().enumerate() {
            let mut replaced = wanted;
            for row in 0..3 {
                replaced[row][axis] = speed[row];
            }
            worst_push = worst_push.max((part - determinant(replaced) / whole).abs());
        }
    }
    println!("{solved} solved, mass off by {worst_mass:e}, push off by {worst_push:e}");
    assert!(solved > 900);
    assert!(worst_mass < 1.0e-10);
    assert!(worst_push < 2.0 / 65536.0);
}
