mod common;
#[path = "common/joint_scene.rs"]
mod joint_scene;

use common::scene::{HEAVY, LIGHT, Weight, add_body, add_box, add_weight, assert_near, at, step};
use joint_scene::{
    add_cube_with, forget_pushes_every_tick, give_speed, give_turn, is_awake, joints_in_each_color,
    let_turn_again, longest_length, put_at, put_to_sleep, remember_pushes, shortest_length,
    stop_from_turning, switch_off, switch_on, wake_up,
};
use tickora_solver::body::{
    body_get_angular_velocity, body_get_linear_velocity, body_get_position, body_get_transform,
};
use tickora_solver::fix;
use tickora_solver::id::{BodyId, JointId};
use tickora_solver::joint::{
    create_distance_joint, create_motor_joint, create_parallel_joint, create_spherical_joint,
    create_weld_joint, destroy_joint, distance_joint_enable_limit, distance_joint_enable_motor,
    distance_joint_enable_spring, distance_joint_get_current_length, distance_joint_get_length,
    distance_joint_get_max_length, distance_joint_get_max_motor_force,
    distance_joint_get_min_length, distance_joint_get_motor_force, distance_joint_get_motor_speed,
    distance_joint_get_spring_damping_ratio, distance_joint_get_spring_force_range,
    distance_joint_get_spring_hertz, distance_joint_is_limit_enabled,
    distance_joint_is_motor_enabled, distance_joint_is_spring_enabled, distance_joint_set_length,
    distance_joint_set_length_range, distance_joint_set_max_motor_force,
    distance_joint_set_motor_speed, distance_joint_set_spring_damping_ratio,
    distance_joint_set_spring_force_range, distance_joint_set_spring_hertz, joint_get_body_a,
    joint_get_constraint_force, joint_get_constraint_torque, joint_is_valid,
    motor_joint_get_angular_damping_ratio, motor_joint_get_angular_hertz,
    motor_joint_get_angular_velocity, motor_joint_get_linear_damping_ratio,
    motor_joint_get_linear_hertz, motor_joint_get_linear_velocity,
    motor_joint_get_max_spring_force, motor_joint_get_max_spring_torque,
    motor_joint_get_max_velocity_force, motor_joint_get_max_velocity_torque,
    motor_joint_set_angular_damping_ratio, motor_joint_set_angular_hertz,
    motor_joint_set_angular_velocity, motor_joint_set_linear_damping_ratio,
    motor_joint_set_linear_hertz, motor_joint_set_linear_velocity,
    motor_joint_set_max_spring_force, motor_joint_set_max_spring_torque,
    motor_joint_set_max_velocity_force, motor_joint_set_max_velocity_torque,
    parallel_joint_get_max_torque, parallel_joint_get_spring_damping_ratio,
    parallel_joint_get_spring_hertz, parallel_joint_set_max_torque,
    parallel_joint_set_spring_damping_ratio, parallel_joint_set_spring_hertz,
    spherical_joint_enable_cone_limit, spherical_joint_enable_motor, spherical_joint_enable_spring,
    spherical_joint_enable_twist_limit, spherical_joint_get_cone_angle,
    spherical_joint_get_cone_limit, spherical_joint_get_lower_twist_limit,
    spherical_joint_get_max_motor_torque, spherical_joint_get_motor_torque,
    spherical_joint_get_motor_velocity, spherical_joint_get_spring_damping_ratio,
    spherical_joint_get_spring_hertz, spherical_joint_get_target_rotation,
    spherical_joint_get_twist_angle, spherical_joint_get_upper_twist_limit,
    spherical_joint_is_cone_limit_enabled, spherical_joint_is_motor_enabled,
    spherical_joint_is_spring_enabled, spherical_joint_is_twist_limit_enabled,
    spherical_joint_set_cone_limit, spherical_joint_set_max_motor_torque,
    spherical_joint_set_motor_velocity, spherical_joint_set_spring_damping_ratio,
    spherical_joint_set_spring_hertz, spherical_joint_set_target_rotation,
    spherical_joint_set_twist_limits, weld_joint_get_angular_damping_ratio,
    weld_joint_get_angular_hertz, weld_joint_get_linear_damping_ratio, weld_joint_get_linear_hertz,
    weld_joint_set_angular_damping_ratio, weld_joint_set_angular_hertz,
    weld_joint_set_linear_damping_ratio, weld_joint_set_linear_hertz,
};
use tickora_solver::math_functions::{
    PI, POS_ZERO, QUAT_IDENTITY, Quat, VEC3_AXIS_X, VEC3_ZERO, Vec3, add, cross, length,
    make_quat_from_axis_angle, mul_sv, negate_quat, normalize, rotate_vector,
};
use tickora_solver::real::Real;
use tickora_solver::types::{
    BodyDef, BodyType, DistanceJointDef, Filter, JointDef, MotorJointDef, ParallelJointDef,
    ShapeDef, SphericalJointDef, WeldJointDef, WorldDef,
};
use tickora_solver::world::World;

const GRAVITY: Real = fix!(10.0);
const CHAIN_LENGTH: i32 = 33;
const HASH_START: u64 = 14695981039346656037;
const HASH_PRIME: u64 = 1099511628211;
const HALF_SECOND: i32 = 30;

struct Pair {
    world: World,
    post: BodyId,
    body: BodyId,
}

impl Pair {
    fn step(&mut self, ticks: i32) {
        step(&mut self.world, ticks);
    }

    fn speed(&self) -> Vec3 {
        body_get_linear_velocity(&self.world, self.body)
    }

    fn turning(&self) -> Vec3 {
        body_get_angular_velocity(&self.world, self.body)
    }

    fn place(&self) -> Vec3 {
        let place = body_get_position(&self.world, self.body);
        Vec3::new(place.x, place.y, place.z)
    }

    fn turn(&self) -> Quat {
        body_get_transform(&self.world, self.body).q
    }
}

trait Kind: Default {
    fn base(&mut self) -> &mut JointDef;
    fn create(&self, world: &mut World) -> JointId;
}

macro_rules! kind {
    ($def:ty, $create:ident) => {
        impl Kind for $def {
            fn base(&mut self) -> &mut JointDef {
                &mut self.base
            }

            fn create(&self, world: &mut World) -> JointId {
                $create(world, self)
            }
        }
    };
}

kind!(SphericalJointDef, create_spherical_joint);
kind!(MotorJointDef, create_motor_joint);
kind!(WeldJointDef, create_weld_joint);
kind!(DistanceJointDef, create_distance_joint);
kind!(ParallelJointDef, create_parallel_joint);

fn world_without_gravity() -> World {
    World::new(&WorldDef {
        gravity: VEC3_ZERO,
        ..WorldDef::default()
    })
}

fn along_x(x: Real) -> Vec3 {
    Vec3::new(x, Real::ZERO, Real::ZERO)
}

fn along_y(y: Real) -> Vec3 {
    Vec3::new(Real::ZERO, y, Real::ZERO)
}

fn along_z(z: Real) -> Vec3 {
    Vec3::new(Real::ZERO, Real::ZERO, z)
}

fn turn_about(axis: Vec3, angle: Real) -> Quat {
    make_quat_from_axis_angle(axis, angle)
}

fn arm(weight: Weight) -> Real {
    fix!(2.0) * weight.half
}

fn inertia(weight: Weight) -> Real {
    weight.mass * arm(weight) * arm(weight) / fix!(6.0)
}

fn smallest_turn(weight: Weight) -> Real {
    Real::EPSILON / inertia(weight)
}

fn assert_all_near(value: Vec3, wanted: Vec3, tolerance: Real) {
    assert_near(value.x, wanted.x, tolerance);
    assert_near(value.y, wanted.y, tolerance);
    assert_near(value.z, wanted.z, tolerance);
}

fn joined<D: Kind>(
    mut world: World,
    weight: Weight,
    place: Vec3,
    change: impl Fn(&mut D),
) -> (Pair, JointId) {
    let post = add_body(&mut world, BodyType::Static, POS_ZERO);
    let body = add_weight(&mut world, weight, at(place.x, place.y, place.z));
    let mut def = D::default();
    def.base().body_id_a = post;
    def.base().body_id_b = body;
    change(&mut def);
    let joint = def.create(&mut world);
    (Pair { world, post, body }, joint)
}

fn floating<D: Kind>(weight: Weight, place: Vec3, change: impl Fn(&mut D)) -> (Pair, JointId) {
    joined(world_without_gravity(), weight, place, change)
}

fn heavy_as_on_earth<D: Kind>(
    weight: Weight,
    place: Vec3,
    change: impl Fn(&mut D),
) -> (Pair, JointId) {
    joined(World::new(&WorldDef::default()), weight, place, change)
}

fn cube_over_the_ground<D: Kind>(change: impl Fn(&mut D)) -> (Pair, JointId) {
    let mut world = world_without_gravity();
    let post = add_body(&mut world, BodyType::Static, POS_ZERO);
    let shape = ShapeDef {
        density: fix!(1.0),
        ..ShapeDef::default()
    };
    let half = Vec3::new(fix!(0.5), fix!(0.5), fix!(0.5));
    let place = at(Real::ZERO, fix!(4.0), Real::ZERO);
    let body = add_box(&mut world, BodyType::Dynamic, place, half, &shape).0;
    let mut def = D::default();
    def.base().body_id_a = post;
    def.base().body_id_b = body;
    def.base().local_frame_a.p = along_y(fix!(4.0));
    change(&mut def);
    let joint = def.create(&mut world);
    (Pair { world, post, body }, joint)
}

fn step_and_destroy(mut pair: Pair, joint: JointId) {
    assert_eq!(joint_get_body_a(&pair.world, joint), pair.post);
    pair.step(8);
    destroy_joint(&mut pair.world, joint, true);
    assert!(!joint_is_valid(&pair.world, joint));
}

macro_rules! assert_kept {
    ($world:expr, $joint:expr, $($set:ident($value:expr) => $get:ident();)+) => {
        $(
            $set($world, $joint, $value);
            assert_eq!($get($world, $joint), $value, stringify!($get));
        )+
    };
}

#[test]
fn a_parallel_joint_keeps_its_settings() {
    let (mut pair, joint) = cube_over_the_ground(|def: &mut ParallelJointDef| {
        def.hertz = fix!(2.0);
        def.damping_ratio = fix!(0.5);
        def.max_torque = fix!(100.0);
    });
    let world = &mut pair.world;
    assert_eq!(parallel_joint_get_spring_hertz(world, joint), fix!(2.0));
    assert_eq!(
        parallel_joint_get_spring_damping_ratio(world, joint),
        fix!(0.5)
    );
    assert_eq!(parallel_joint_get_max_torque(world, joint), fix!(100.0));
    assert_kept!(world, joint,
        parallel_joint_set_spring_hertz(fix!(5.0)) => parallel_joint_get_spring_hertz();
        parallel_joint_set_spring_damping_ratio(fix!(0.7)) => parallel_joint_get_spring_damping_ratio();
        parallel_joint_set_max_torque(fix!(250.0)) => parallel_joint_get_max_torque();
    );
    step_and_destroy(pair, joint);
}

#[test]
fn a_distance_joint_keeps_its_settings() {
    let (mut pair, joint) =
        cube_over_the_ground(|def: &mut DistanceJointDef| def.length = fix!(2.0));
    let world = &mut pair.world;
    assert_eq!(distance_joint_get_length(world, joint), fix!(2.0));
    assert_kept!(world, joint,
        distance_joint_set_length(fix!(3.0)) => distance_joint_get_length();
        distance_joint_enable_spring(true) => distance_joint_is_spring_enabled();
        distance_joint_set_spring_hertz(fix!(4.0)) => distance_joint_get_spring_hertz();
        distance_joint_set_spring_damping_ratio(fix!(0.6)) => distance_joint_get_spring_damping_ratio();
        distance_joint_enable_limit(true) => distance_joint_is_limit_enabled();
        distance_joint_enable_motor(true) => distance_joint_is_motor_enabled();
        distance_joint_set_motor_speed(fix!(1.5)) => distance_joint_get_motor_speed();
        distance_joint_set_max_motor_force(fix!(25.0)) => distance_joint_get_max_motor_force();
    );
    distance_joint_set_spring_force_range(world, joint, -fix!(50.0), fix!(75.0));
    assert_eq!(
        distance_joint_get_spring_force_range(world, joint),
        (-fix!(50.0), fix!(75.0))
    );
    distance_joint_set_length_range(world, joint, fix!(1.0), fix!(5.0));
    assert_eq!(distance_joint_get_min_length(world, joint), fix!(1.0));
    assert_eq!(distance_joint_get_max_length(world, joint), fix!(5.0));
    assert_eq!(distance_joint_get_current_length(world, joint), Real::ZERO);
    assert_eq!(distance_joint_get_motor_force(world, joint), Real::ZERO);
    step_and_destroy(pair, joint);
}

#[test]
fn a_motor_joint_keeps_its_settings() {
    let (mut pair, joint) = cube_over_the_ground(|_: &mut MotorJointDef| {});
    let world = &mut pair.world;
    assert_kept!(world, joint,
        motor_joint_set_linear_velocity(Vec3::new(fix!(1.0), fix!(2.0), fix!(3.0))) => motor_joint_get_linear_velocity();
        motor_joint_set_angular_velocity(Vec3::new(fix!(0.1), fix!(0.2), fix!(0.3))) => motor_joint_get_angular_velocity();
        motor_joint_set_max_velocity_force(fix!(500.0)) => motor_joint_get_max_velocity_force();
        motor_joint_set_max_velocity_torque(fix!(600.0)) => motor_joint_get_max_velocity_torque();
        motor_joint_set_linear_hertz(fix!(3.0)) => motor_joint_get_linear_hertz();
        motor_joint_set_linear_damping_ratio(fix!(0.8)) => motor_joint_get_linear_damping_ratio();
        motor_joint_set_angular_hertz(fix!(4.0)) => motor_joint_get_angular_hertz();
        motor_joint_set_angular_damping_ratio(fix!(0.9)) => motor_joint_get_angular_damping_ratio();
        motor_joint_set_max_spring_force(fix!(700.0)) => motor_joint_get_max_spring_force();
        motor_joint_set_max_spring_torque(fix!(800.0)) => motor_joint_get_max_spring_torque();
    );
    motor_joint_set_max_spring_force(world, joint, -fix!(1.0));
    motor_joint_set_max_spring_torque(world, joint, -fix!(1.0));
    assert_eq!(motor_joint_get_max_spring_force(world, joint), Real::ZERO);
    assert_eq!(motor_joint_get_max_spring_torque(world, joint), Real::ZERO);
    step_and_destroy(pair, joint);
}

#[test]
fn a_ball_joint_keeps_its_settings() {
    let (mut pair, joint) = cube_over_the_ground(|_: &mut SphericalJointDef| {});
    let world = &mut pair.world;
    let quarter_turn = Quat {
        v: along_z(fix!(0.7071068)),
        s: fix!(0.7071068),
    };
    assert_kept!(world, joint,
        spherical_joint_enable_cone_limit(true) => spherical_joint_is_cone_limit_enabled();
        spherical_joint_set_cone_limit(fix!(0.5)) => spherical_joint_get_cone_limit();
        spherical_joint_enable_twist_limit(true) => spherical_joint_is_twist_limit_enabled();
        spherical_joint_enable_spring(true) => spherical_joint_is_spring_enabled();
        spherical_joint_set_spring_hertz(fix!(5.0)) => spherical_joint_get_spring_hertz();
        spherical_joint_set_spring_damping_ratio(fix!(0.5)) => spherical_joint_get_spring_damping_ratio();
        spherical_joint_set_target_rotation(quarter_turn) => spherical_joint_get_target_rotation();
        spherical_joint_enable_motor(true) => spherical_joint_is_motor_enabled();
        spherical_joint_set_motor_velocity(Vec3::new(fix!(0.1), fix!(0.2), fix!(0.3))) => spherical_joint_get_motor_velocity();
        spherical_joint_set_max_motor_torque(fix!(50.0)) => spherical_joint_get_max_motor_torque();
    );
    spherical_joint_set_twist_limits(world, joint, -fix!(0.5), fix!(0.4));
    assert_eq!(
        spherical_joint_get_lower_twist_limit(world, joint),
        -fix!(0.5)
    );
    assert_eq!(
        spherical_joint_get_upper_twist_limit(world, joint),
        fix!(0.4)
    );
    assert_eq!(spherical_joint_get_cone_angle(world, joint), Real::ZERO);
    assert_eq!(spherical_joint_get_twist_angle(world, joint), Real::ZERO);
    assert_eq!(spherical_joint_get_motor_torque(world, joint), VEC3_ZERO);
    step_and_destroy(pair, joint);
}

#[test]
fn a_weld_keeps_its_settings() {
    let (mut pair, joint) = cube_over_the_ground(|_: &mut WeldJointDef| {});
    assert_kept!(&mut pair.world, joint,
        weld_joint_set_linear_hertz(fix!(3.0)) => weld_joint_get_linear_hertz();
        weld_joint_set_linear_damping_ratio(fix!(0.5)) => weld_joint_get_linear_damping_ratio();
        weld_joint_set_angular_hertz(fix!(4.0)) => weld_joint_get_angular_hertz();
        weld_joint_set_angular_damping_ratio(fix!(0.7)) => weld_joint_get_angular_damping_ratio();
    );
    step_and_destroy(pair, joint);
}

#[test]
fn a_parallel_joint_corrects_a_wrong_turn() {
    let (mut pair, joint) =
        cube_over_the_ground(|def: &mut ParallelJointDef| def.hertz = fix!(5.0));
    let wrong = Vec3::new(fix!(0.5), -fix!(0.25), Real::ZERO);
    give_turn(&mut pair.world, pair.body, wrong);
    pair.step(30);
    let left = pair.turning();
    assert!(left.x.abs() < fix!(0.025) && left.y.abs() < fix!(0.025));
    step_and_destroy(pair, joint);
}

#[test]
fn a_parallel_joint_without_a_torque_limit_stays_calm() {
    let (mut pair, joint) = cube_over_the_ground(|_: &mut ParallelJointDef| {});
    let turning = Vec3::new(fix!(0.5), Real::ZERO, fix!(0.25));
    give_turn(&mut pair.world, pair.body, turning);
    pair.step(10);
    assert!(length(pair.turning()) < fix!(10.0));
    assert_near(pair.turning().z, fix!(0.25), fix!(0.001));
    step_and_destroy(pair, joint);
}

#[test]
fn a_ball_spring_turns_a_body_to_its_target() {
    let target = turn_about(
        normalize(Vec3::new(fix!(1.0), fix!(2.0), fix!(-2.0))),
        fix!(0.6),
    );
    for weight in [HEAVY, LIGHT] {
        let (mut pair, _) = floating(weight, VEC3_ZERO, |def: &mut SphericalJointDef| {
            def.enable_spring = true;
            def.hertz = fix!(4.0);
            def.damping_ratio = fix!(1.0);
            def.target_rotation = target;
        });
        pair.step(120);
        let tolerance = fix!(0.005) + smallest_turn(weight) / fix!(4.0);
        assert_all_near(pair.turn().v, target.v, tolerance);
    }
}

#[test]
fn a_ball_motor_turns_at_its_speed_in_every_direction() {
    let wanted = Vec3::new(fix!(0.3), fix!(0.5), fix!(-0.7));
    for weight in [HEAVY, LIGHT] {
        let (mut pair, _) = floating(weight, VEC3_ZERO, |def: &mut SphericalJointDef| {
            def.enable_motor = true;
            def.motor_velocity = wanted;
            def.max_motor_torque = weight.mass * fix!(1000.0);
        });
        pair.step(HALF_SECOND);
        let tolerance = fix!(0.001) + smallest_turn(weight);
        assert_all_near(pair.turning(), wanted, tolerance);
    }
}

#[test]
fn a_ball_motor_pushes_no_harder_than_its_limit() {
    let (mut pair, joint) = floating(HEAVY, VEC3_ZERO, |def: &mut SphericalJointDef| {
        def.enable_motor = true;
        def.motor_velocity = Vec3::new(fix!(3.0), Real::ZERO, fix!(4.0));
        def.max_motor_torque = inertia(HEAVY);
    });
    pair.step(HALF_SECOND);
    let half = Vec3::new(fix!(0.3), Real::ZERO, fix!(0.4));
    assert_all_near(pair.turning(), half, fix!(0.005));
    let torque = spherical_joint_get_motor_torque(&pair.world, joint);
    assert_near(length(torque), inertia(HEAVY), fix!(2.0));
    let reported = joint_get_constraint_torque(&mut pair.world, joint);
    assert_eq!(reported, torque);
    spherical_joint_enable_motor(&mut pair.world, joint, false);
    let torque = spherical_joint_get_motor_torque(&pair.world, joint);
    assert_eq!(torque, VEC3_ZERO);
}

fn turned_against_its_limits(weight: Weight, turning: Vec3) -> (Pair, JointId) {
    let (mut pair, joint) = floating(weight, VEC3_ZERO, |def: &mut SphericalJointDef| {
        def.enable_cone_limit = true;
        def.cone_angle = fix!(0.5);
        def.enable_twist_limit = true;
        def.lower_twist_angle = fix!(-0.2);
        def.upper_twist_angle = fix!(0.4);
    });
    give_turn(&mut pair.world, pair.body, turning);
    for _ in 0..60 {
        pair.step(1);
        let twist = spherical_joint_get_twist_angle(&pair.world, joint);
        let cone = spherical_joint_get_cone_angle(&pair.world, joint);
        assert!(twist > fix!(-0.21) && twist < fix!(0.41) && cone < fix!(0.51));
    }
    (pair, joint)
}

#[test]
fn a_ball_joint_stops_at_both_ends_of_its_twist() {
    for weight in [HEAVY, LIGHT] {
        for (speed, end) in [(fix!(2.0), fix!(0.4)), (fix!(-2.0), fix!(-0.2))] {
            let (pair, joint) = turned_against_its_limits(weight, along_z(speed));
            let twist = spherical_joint_get_twist_angle(&pair.world, joint);
            assert_near(twist, end, fix!(0.01));
            assert!(length(pair.turning()) < fix!(0.01) + smallest_turn(weight));
        }
    }
}

#[test]
fn a_ball_joint_stops_at_its_cone_on_every_side() {
    for weight in [HEAVY, LIGHT] {
        for turning in [
            along_x(fix!(2.0)),
            along_x(fix!(-2.0)),
            along_y(fix!(2.0)),
            Vec3::new(fix!(1.2), fix!(-1.6), Real::ZERO),
        ] {
            let (pair, joint) = turned_against_its_limits(weight, turning);
            let cone = spherical_joint_get_cone_angle(&pair.world, joint);
            assert_near(
                cone,
                fix!(0.5),
                fix!(0.01) + smallest_turn(weight) / fix!(2.0),
            );
        }
    }
}

#[test]
fn a_ball_joint_measures_its_twist_when_it_leans() {
    let lean = turn_about(VEC3_AXIS_X, fix!(0.4));
    let (mut pair, joint) = floating(HEAVY, VEC3_ZERO, |def: &mut SphericalJointDef| {
        def.enable_twist_limit = true;
        def.lower_twist_angle = fix!(-0.2);
        def.upper_twist_angle = fix!(0.3);
    });
    put_at(&mut pair.world, pair.body, POS_ZERO, lean);
    let along_the_body = rotate_vector(lean, along_z(fix!(1.0)));
    give_turn(&mut pair.world, pair.body, along_the_body);
    pair.step(60);
    let twist = spherical_joint_get_twist_angle(&pair.world, joint);
    assert_near(twist, fix!(0.3), fix!(0.01));
}

#[test]
fn twist_limits_are_put_in_order_and_kept_under_half_a_turn() {
    let (mut pair, joint) = floating(HEAVY, VEC3_ZERO, |_: &mut SphericalJointDef| {});
    let world = &mut pair.world;
    spherical_joint_set_twist_limits(world, joint, fix!(0.3), fix!(-0.1));
    assert_eq!(
        spherical_joint_get_lower_twist_limit(world, joint),
        fix!(-0.1)
    );
    assert_eq!(
        spherical_joint_get_upper_twist_limit(world, joint),
        fix!(0.3)
    );
    spherical_joint_set_twist_limits(world, joint, fix!(-9.0), fix!(9.0));
    let most = fix!(0.99) * PI;
    assert_eq!(spherical_joint_get_lower_twist_limit(world, joint), -most);
    assert_eq!(spherical_joint_get_upper_twist_limit(world, joint), most);
}

#[test]
fn turning_a_part_of_a_ball_joint_off_forgets_its_push() {
    let far = turn_about(VEC3_AXIS_X, fix!(1.0));
    let (mut pair, joint) = floating(HEAVY, VEC3_ZERO, |def: &mut SphericalJointDef| {
        def.enable_spring = true;
        def.hertz = fix!(1.0);
        def.target_rotation = far;
    });
    pair.step(2);
    assert!(length(joint_get_constraint_torque(&mut pair.world, joint)) > fix!(100.0));
    spherical_joint_enable_spring(&mut pair.world, joint, false);
    assert_eq!(
        joint_get_constraint_torque(&mut pair.world, joint),
        VEC3_ZERO
    );

    let load = HEAVY.mass * GRAVITY * arm(HEAVY);
    let beside = along_x(arm(HEAVY));
    let half_turned = turn_about(along_y(fix!(1.0)), fix!(1.5707963));
    for twisting in [true, false] {
        let (mut pair, joint) = heavy_as_on_earth(HEAVY, beside, |def: &mut SphericalJointDef| {
            def.base.local_frame_b.p = along_x(-arm(HEAVY));
            if !twisting {
                def.base.local_frame_a.q = half_turned;
                def.base.local_frame_b.q = half_turned;
            }
            def.enable_twist_limit = twisting;
            def.enable_cone_limit = !twisting;
            def.cone_angle = fix!(0.1);
            def.lower_twist_angle = fix!(-0.1);
            def.upper_twist_angle = fix!(0.1);
        });
        pair.step(120);
        let torque = joint_get_constraint_torque(&mut pair.world, joint);
        assert_near(length(torque), load, load / fix!(50.0));
        spherical_joint_enable_twist_limit(&mut pair.world, joint, false);
        spherical_joint_enable_cone_limit(&mut pair.world, joint, false);
        let torque = joint_get_constraint_torque(&mut pair.world, joint);
        assert_eq!(torque, VEC3_ZERO);
    }
}

#[test]
fn a_motor_joint_spring_pushes_no_harder_than_its_limit() {
    let (mut pair, joint) = floating(HEAVY, along_x(fix!(3.0)), |def: &mut MotorJointDef| {
        def.linear_hertz = fix!(4.0);
        def.linear_damping_ratio = fix!(1.0);
        def.max_spring_force = HEAVY.mass;
    });
    pair.step(HALF_SECOND);
    assert_all_near(pair.speed(), along_x(fix!(-0.5)), fix!(0.005));
    let force = joint_get_constraint_force(&mut pair.world, joint);
    assert_all_near(force, along_x(-HEAVY.mass), fix!(2.0));

    let turned = turn_about(VEC3_AXIS_X, fix!(1.0));
    let (mut pair, joint) = floating(HEAVY, VEC3_ZERO, |def: &mut MotorJointDef| {
        def.base.local_frame_a.q = turned;
        def.angular_hertz = fix!(4.0);
        def.angular_damping_ratio = fix!(1.0);
        def.max_spring_torque = inertia(HEAVY);
    });
    pair.step(HALF_SECOND);
    assert_all_near(pair.turning(), along_x(fix!(0.5)), fix!(0.005));
    let torque = joint_get_constraint_torque(&mut pair.world, joint);
    assert_all_near(torque, along_x(inertia(HEAVY)), fix!(0.5));
}

#[test]
fn a_motor_joint_turns_no_harder_than_its_limit() {
    let (mut pair, _) = floating(HEAVY, VEC3_ZERO, |def: &mut MotorJointDef| {
        def.angular_velocity = along_y(fix!(50.0));
        def.max_velocity_torque = inertia(HEAVY);
    });
    pair.step(HALF_SECOND);
    assert_all_near(pair.turning(), along_y(fix!(0.5)), fix!(0.005));
}

#[test]
fn a_motor_joint_starts_a_part_that_is_given_strength_later() {
    let (mut pair, joint) = floating(HEAVY, VEC3_ZERO, |def: &mut MotorJointDef| {
        def.angular_velocity = along_y(fix!(0.5));
        def.linear_velocity = along_z(fix!(0.25));
        def.base.local_frame_a.q = turn_about(VEC3_AXIS_X, fix!(0.5));
    });
    pair.step(10);
    assert_eq!((pair.speed(), pair.turning()), (VEC3_ZERO, VEC3_ZERO));
    let world = &mut pair.world;
    motor_joint_set_max_velocity_torque(world, joint, Real::MAX);
    motor_joint_set_max_velocity_force(world, joint, Real::MAX);
    pair.step(10);
    assert_all_near(pair.turning(), along_y(fix!(0.5)), fix!(0.001));
    assert_all_near(pair.speed(), along_z(fix!(0.25)), fix!(0.001));
}

#[test]
fn a_motor_joint_without_strength_keeps_its_last_push() {
    let (mut pair, joint) = floating(HEAVY, VEC3_ZERO, |def: &mut MotorJointDef| {
        def.linear_velocity = along_x(fix!(100.0));
        def.max_velocity_force = HEAVY.mass;
    });
    pair.step(HALF_SECOND);
    assert_near(pair.speed().x, fix!(0.5), fix!(0.005));
    motor_joint_set_max_velocity_force(&mut pair.world, joint, Real::ZERO);
    pair.step(HALF_SECOND);
    assert_near(pair.speed().x, fix!(1.0), fix!(0.01));
}

#[test]
fn a_weld_brings_a_misplaced_body_back() {
    for weight in [HEAVY, LIGHT] {
        let away = Vec3::new(weight.half, -weight.half, Real::ZERO);
        let wanted = turn_about(VEC3_AXIS_X, fix!(0.5));
        let (mut pair, _) = floating(weight, away, |def: &mut WeldJointDef| {
            def.base.local_frame_a.q = wanted;
        });
        pair.step(120);
        assert_all_near(pair.place(), VEC3_ZERO, fix!(0.002));
        let tolerance = fix!(0.005) + smallest_turn(weight) / fix!(4.0);
        assert_all_near(pair.turn().v, wanted.v, tolerance);
    }
}

#[test]
fn a_soft_weld_sags_as_a_spring_does() {
    let (mut pair, joint) = heavy_as_on_earth(HEAVY, VEC3_ZERO, |def: &mut WeldJointDef| {
        def.linear_hertz = fix!(2.0);
        def.linear_damping_ratio = fix!(1.0);
    });
    pair.step(240);
    assert_near(pair.place().y, fix!(-0.0633), fix!(0.001));
    let force = joint_get_constraint_force(&mut pair.world, joint);
    assert_all_near(force, along_y(HEAVY.mass * GRAVITY), fix!(20.0));

    let (mut pair, _) = heavy_as_on_earth(HEAVY, along_x(fix!(1.0)), |def: &mut WeldJointDef| {
        def.base.local_frame_b.p = along_x(fix!(-1.0));
        def.angular_hertz = fix!(5.0);
        def.angular_damping_ratio = fix!(1.0);
    });
    pair.step(240);
    assert_near(fix!(-2.0) * pair.turn().v.z, fix!(0.0608), fix!(0.002));
}

fn hanging_below(change: impl Fn(&mut DistanceJointDef)) -> (Pair, JointId) {
    heavy_as_on_earth(HEAVY, along_y(fix!(-1.0)), change)
}

fn floating_beside(weight: Weight, change: impl Fn(&mut DistanceJointDef)) -> (Pair, JointId) {
    floating(weight, along_x(fix!(1.0)), |def: &mut DistanceJointDef| {
        def.enable_spring = true;
        change(def);
    })
}

#[test]
fn a_rod_carries_the_weight_below_it() {
    let (mut pair, joint) = hanging_below(|_| {});
    pair.step(120);
    assert_near(pair.place().y, fix!(-1.0), fix!(0.005));
    let force = joint_get_constraint_force(&mut pair.world, joint);
    assert_all_near(force, along_y(HEAVY.mass * GRAVITY), fix!(20.0));
}

#[test]
fn a_distance_spring_sags_and_pulls_no_harder_than_its_range() {
    let (mut pair, _) = hanging_below(|def| {
        def.enable_spring = true;
        def.hertz = fix!(2.0);
        def.damping_ratio = fix!(1.0);
    });
    pair.step(240);
    assert_near(pair.place().y, fix!(-1.0633), fix!(0.001));

    let (mut pair, _) = hanging_below(|def| {
        def.enable_spring = true;
        def.hertz = fix!(8.0);
        def.damping_ratio = fix!(1.0);
        def.lower_spring_force = -HEAVY.mass * GRAVITY / fix!(2.0);
        def.upper_spring_force = Real::ZERO;
    });
    pair.step(60);
    let after_20_ticks = pair.speed().y;
    pair.step(HALF_SECOND);
    let gained = pair.speed().y - after_20_ticks;
    assert_near(gained, -GRAVITY / fix!(4.0), fix!(0.01));

    let (mut pair, _) = floating_beside(HEAVY, |def| {
        def.length = fix!(3.0);
        def.hertz = fix!(4.0);
        def.damping_ratio = fix!(1.0);
        def.lower_spring_force = Real::ZERO;
        def.upper_spring_force = HEAVY.mass;
    });
    pair.step(HALF_SECOND);
    assert_all_near(pair.speed(), along_x(fix!(0.5)), fix!(0.005));
}

#[test]
fn a_distance_joint_stops_at_both_limits() {
    for weight in [HEAVY, LIGHT] {
        for (speed, end) in [(fix!(2.0), fix!(1.5)), (fix!(-2.0), fix!(0.5))] {
            let (mut pair, joint) = floating_beside(weight, |def| {
                def.enable_limit = true;
                def.min_length = fix!(0.5);
                def.max_length = fix!(1.5);
            });
            give_speed(&mut pair.world, pair.body, along_x(speed));
            for _ in 0..60 {
                pair.step(1);
                let length = distance_joint_get_current_length(&pair.world, joint);
                assert!(length > fix!(0.495) && length < fix!(1.505));
            }
            let length = distance_joint_get_current_length(&pair.world, joint);
            assert_near(length, end, fix!(0.005));
            assert_all_near(pair.speed(), VEC3_ZERO, fix!(0.005));
        }
    }
}

#[test]
fn a_distance_spring_with_equal_limits_is_a_rod() {
    let (mut pair, joint) = hanging_below(|def| {
        def.enable_spring = true;
        def.enable_limit = true;
        def.hertz = fix!(0.5);
        def.min_length = fix!(1.0);
        def.max_length = fix!(1.0);
    });
    pair.step(120);
    let length = distance_joint_get_current_length(&pair.world, joint);
    assert_near(length, fix!(1.0), fix!(0.005));

    let (mut pair, joint) = floating_beside(HEAVY, |def| {
        def.length = fix!(1.2);
        def.enable_limit = true;
        def.min_length = fix!(1.0);
        def.max_length = fix!(1.0);
    });
    pair.step(120);
    let length = distance_joint_get_current_length(&pair.world, joint);
    assert_near(length, fix!(1.2), fix!(0.005));
}

#[test]
fn a_rod_at_the_end_of_an_arm_stays_calm() {
    let (mut pair, joint) = floating(HEAVY, along_x(fix!(1.0)), |def: &mut DistanceJointDef| {
        def.base.local_frame_a.p = along_y(fix!(1.0));
        def.base.local_frame_b.p = along_y(fix!(1.0));
    });
    give_speed(&mut pair.world, pair.body, along_x(fix!(0.5)));
    for _ in 0..60 {
        pair.step(1);
        let length = distance_joint_get_current_length(&pair.world, joint);
        assert_near(length, fix!(1.0), fix!(0.005));
        assert!(pair.speed().x.abs() < fix!(0.51));
    }
}

#[test]
fn a_motor_joint_drives_the_point_it_holds() {
    let hold = along_x(fix!(0.5));
    let (mut pair, _) = floating(HEAVY, VEC3_ZERO, |def: &mut MotorJointDef| {
        def.base.local_frame_b.p = hold;
        def.linear_velocity = along_z(fix!(0.1));
        def.max_velocity_force = Real::MAX;
    });
    pair.step(1);
    assert!(pair.turning().y < fix!(-0.05));
    let at_the_hold = add(pair.speed(), cross(pair.turning(), hold));
    assert_all_near(at_the_hold, along_z(fix!(0.1)), fix!(0.001));
}

#[test]
fn a_parallel_joint_turns_a_body_upright_from_every_side() {
    for side in [
        Vec3::new(fix!(1.0), Real::ZERO, Real::ZERO),
        Vec3::new(Real::ZERO, fix!(1.0), Real::ZERO),
        Vec3::new(fix!(0.6), fix!(-0.8), Real::ZERO),
    ] {
        let wanted = turn_about(side, fix!(0.5));
        let (mut pair, _) = floating(HEAVY, VEC3_ZERO, |def: &mut ParallelJointDef| {
            def.base.local_frame_a.q = wanted;
            def.hertz = fix!(4.0);
        });
        pair.step(120);
        let up = along_z(fix!(1.0));
        let axis = rotate_vector(pair.turn(), up);
        assert_all_near(axis, rotate_vector(wanted, up), fix!(0.005));
    }
}

#[test]
fn a_distance_motor_moves_at_its_speed_and_no_harder_than_its_limit() {
    for weight in [HEAVY, LIGHT] {
        let (mut pair, _) = floating_beside(weight, |def| {
            def.enable_motor = true;
            def.motor_speed = fix!(0.5);
            def.max_motor_force = weight.mass * fix!(1000.0);
        });
        pair.step(HALF_SECOND);
        assert_all_near(pair.speed(), along_x(fix!(0.5)), fix!(0.001));
    }
    let (mut pair, joint) = floating_beside(HEAVY, |def| {
        def.enable_motor = true;
        def.motor_speed = fix!(-50.0);
        def.max_motor_force = HEAVY.mass;
    });
    pair.step(15);
    assert_all_near(pair.speed(), along_x(fix!(-0.25)), fix!(0.005));
    let force = distance_joint_get_motor_force(&pair.world, joint);
    assert_near(force, -HEAVY.mass, fix!(2.0));
    distance_joint_enable_motor(&mut pair.world, joint, true);
    assert_eq!(distance_joint_get_motor_force(&pair.world, joint), force);
    distance_joint_enable_motor(&mut pair.world, joint, false);
    assert_eq!(
        distance_joint_get_motor_force(&pair.world, joint),
        Real::ZERO
    );
}

#[test]
fn a_new_length_is_kept_in_range_and_forgets_the_push() {
    let (mut pair, joint) = hanging_below(|_| {});
    pair.step(30);
    let world = &mut pair.world;
    assert_ne!(joint_get_constraint_force(world, joint), VEC3_ZERO);
    distance_joint_set_length(world, joint, Real::ZERO);
    assert_eq!(joint_get_constraint_force(world, joint), VEC3_ZERO);
    assert_eq!(distance_joint_get_length(world, joint), shortest_length());
    distance_joint_set_length(world, joint, Real::MAX);
    assert_eq!(distance_joint_get_length(world, joint), longest_length());
    distance_joint_set_length(world, joint, fix!(1.0));
    step(world, 30);
    assert_ne!(joint_get_constraint_force(world, joint), VEC3_ZERO);
    distance_joint_set_length_range(world, joint, Real::MAX, Real::ZERO);
    assert_eq!(joint_get_constraint_force(world, joint), VEC3_ZERO);
    assert_eq!(
        distance_joint_get_min_length(world, joint),
        shortest_length()
    );
    assert_eq!(
        distance_joint_get_max_length(world, joint),
        longest_length()
    );
}

#[test]
fn a_rod_between_two_equal_points_has_no_direction() {
    let (mut pair, joint) = floating(HEAVY, VEC3_ZERO, |_: &mut DistanceJointDef| {});
    pair.step(30);
    assert_eq!((pair.place(), pair.speed()), (VEC3_ZERO, VEC3_ZERO));
    let force = joint_get_constraint_force(&mut pair.world, joint);
    assert_eq!(force, VEC3_ZERO);
}

#[test]
fn a_parallel_joint_turns_with_half_the_torque_it_is_given() {
    let (mut pair, joint) = floating(HEAVY, VEC3_ZERO, |def: &mut ParallelJointDef| {
        def.base.local_frame_a.q = turn_about(VEC3_AXIS_X, fix!(0.3));
        def.hertz = fix!(4.0);
        def.max_torque = fix!(2.0) * inertia(HEAVY);
    });
    pair.step(HALF_SECOND);
    assert_all_near(pair.turning(), along_x(fix!(0.5)), fix!(0.01));
    let torque = joint_get_constraint_torque(&mut pair.world, joint);
    assert_near(torque.x, inertia(HEAVY), fix!(3.0));
}

#[test]
fn a_parallel_joint_takes_the_short_way_round() {
    let (mut pair, _) = floating(HEAVY, VEC3_ZERO, |def: &mut ParallelJointDef| {
        let turn = turn_about(VEC3_AXIS_X, fix!(0.5));
        def.base.local_frame_a.q = negate_quat(turn);
        def.hertz = fix!(4.0);
    });
    pair.step(120);
    let axis = rotate_vector(pair.turn(), along_z(fix!(1.0)));
    assert_near(axis.y, fix!(-0.4794), fix!(0.005));
    assert_near(axis.z, fix!(0.8776), fix!(0.005));
}

#[test]
fn a_body_that_cannot_turn_is_still_held_at_its_point() {
    fn held<D: Kind>(change: impl Fn(&mut D)) {
        let (mut pair, _) = heavy_as_on_earth(HEAVY, along_x(fix!(1.0)), |def: &mut D| {
            def.base().local_frame_b.p = along_x(fix!(-1.0));
            def.base().local_frame_a.q = turn_about(VEC3_AXIS_X, fix!(0.5));
            change(def);
        });
        stop_from_turning(&mut pair.world, pair.body);
        pair.step(60);
        assert_eq!(pair.turn(), QUAT_IDENTITY);
        assert_all_near(pair.place(), along_x(fix!(1.0)), fix!(0.005));
    }
    held(|def: &mut SphericalJointDef| {
        def.enable_spring = true;
        def.enable_motor = true;
        def.enable_cone_limit = true;
        def.enable_twist_limit = true;
        def.hertz = fix!(4.0);
        def.motor_velocity = along_z(fix!(1.0));
        def.max_motor_torque = fix!(1000.0);
    });
    held(|_: &mut WeldJointDef| {});
    held(|def: &mut MotorJointDef| {
        def.max_velocity_force = Real::MAX;
        def.max_velocity_torque = Real::MAX;
        def.angular_velocity = along_z(fix!(1.0));
        def.angular_hertz = fix!(4.0);
        def.max_spring_torque = Real::MAX;
    });
}

fn momentum_of_a_loose_pair<D: Kind>(change: impl Fn(&mut D)) -> [Vec3; 4] {
    let mut world = world_without_gravity();
    let one = add_weight(&mut world, HEAVY, POS_ZERO);
    let other = add_weight(&mut world, HEAVY, at(fix!(2.0), Real::ZERO, Real::ZERO));
    let mut def = D::default();
    def.base().body_id_a = one;
    def.base().body_id_b = other;
    def.base().local_frame_a.p = along_x(fix!(1.0));
    def.base().local_frame_b.p = along_x(fix!(-1.0));
    change(&mut def);
    def.create(&mut world);
    give_speed(&mut world, one, Vec3::new(fix!(0.3), fix!(0.5), fix!(-0.2)));
    give_turn(&mut world, one, Vec3::new(fix!(0.4), fix!(-0.6), fix!(0.5)));
    give_turn(&mut world, other, along_y(fix!(0.7)));
    let turning_part = inertia(HEAVY) / HEAVY.mass;
    let measure = |world: &World| {
        let mut push = VEC3_ZERO;
        let mut turn = VEC3_ZERO;
        for body in [one, other] {
            let place = body_get_position(world, body);
            let speed = body_get_linear_velocity(world, body);
            let spin = body_get_angular_velocity(world, body);
            push = add(push, speed);
            turn = add(turn, cross(Vec3::new(place.x, place.y, place.z), speed));
            turn = add(turn, mul_sv(turning_part, spin));
        }
        (push, turn)
    };
    let before = measure(&world);
    step(&mut world, 60);
    let after = measure(&world);
    [before.0, after.0, before.1, after.1]
}

fn assert_push_kept<D: Kind>(change: impl Fn(&mut D)) {
    let [before, after, _, _] = momentum_of_a_loose_pair(change);
    assert_all_near(after, before, fix!(0.01));
}

fn assert_push_and_turn_kept<D: Kind>(change: impl Fn(&mut D)) {
    let [push, push_after, turn, turn_after] = momentum_of_a_loose_pair(change);
    assert_all_near(push_after, push, fix!(0.01));
    assert_all_near(turn_after, turn, fix!(0.02));
}

#[test]
fn a_joint_between_loose_bodies_pushes_both_the_same() {
    assert_push_and_turn_kept(|_: &mut SphericalJointDef| {});
    assert_push_and_turn_kept(|def: &mut SphericalJointDef| {
        def.enable_spring = true;
        def.hertz = fix!(2.0);
        def.target_rotation = turn_about(VEC3_AXIS_X, fix!(0.5));
    });
    assert_push_and_turn_kept(|def: &mut SphericalJointDef| {
        def.enable_motor = true;
        def.motor_velocity = along_z(fix!(1.0));
        def.max_motor_torque = fix!(500.0);
        def.enable_cone_limit = true;
        def.cone_angle = fix!(0.1);
        def.enable_twist_limit = true;
        def.lower_twist_angle = fix!(-0.05);
        def.upper_twist_angle = fix!(0.05);
    });
    assert_push_and_turn_kept(|_: &mut WeldJointDef| {});
    assert_push_and_turn_kept(|def: &mut ParallelJointDef| def.hertz = fix!(3.0));
    assert_push_and_turn_kept(|def: &mut DistanceJointDef| {
        def.base.local_frame_b.p = along_y(fix!(0.5));
    });
    assert_push_and_turn_kept(|def: &mut DistanceJointDef| {
        def.base.local_frame_b.p = along_y(fix!(0.5));
        def.enable_spring = true;
        def.hertz = fix!(3.0);
        def.enable_limit = true;
        def.min_length = fix!(1.1);
        def.max_length = fix!(1.2);
        def.enable_motor = true;
        def.motor_speed = fix!(1.0);
        def.max_motor_force = fix!(500.0);
    });
    assert_push_and_turn_kept(|def: &mut MotorJointDef| {
        def.angular_hertz = fix!(3.0);
        def.max_spring_torque = Real::MAX;
        def.angular_velocity = along_x(fix!(0.5));
        def.max_velocity_torque = fix!(500.0);
    });
    assert_push_kept(|def: &mut MotorJointDef| {
        def.linear_hertz = fix!(3.0);
        def.max_spring_force = Real::MAX;
        def.linear_velocity = along_x(fix!(0.5));
        def.max_velocity_force = fix!(500.0);
    });
}

#[test]
fn joints_hold_a_weight_without_warm_starting() {
    fn held<D: Kind>(change: impl Fn(&mut D)) {
        let (mut pair, _) = heavy_as_on_earth(HEAVY, along_y(fix!(-1.0)), change);
        forget_pushes_every_tick(&mut pair.world);
        pair.step(120);
        assert_all_near(pair.place(), along_y(fix!(-1.0)), fix!(0.02));
    }
    let up = along_y(fix!(1.0));
    held(|def: &mut SphericalJointDef| def.base.local_frame_b.p = up);
    held(|def: &mut WeldJointDef| def.base.local_frame_b.p = up);
    held(|_: &mut DistanceJointDef| {});
    held(|def: &mut MotorJointDef| {
        def.base.local_frame_b.p = up;
        def.max_velocity_force = Real::MAX;
    });
}

#[test]
#[cfg_attr(debug_assertions, should_panic)]
fn a_length_is_not_measured_during_a_step() {
    let (mut pair, joint) = hanging_below(|_| {});
    pair.world.locked = true;
    let length = distance_joint_get_current_length(&pair.world, joint);
    assert_eq!(length, Real::ZERO);
}

fn hash_number(hash: u64, value: u64) -> u64 {
    let mix = |hash: u64, byte: u8| (hash ^ byte as u64).wrapping_mul(HASH_PRIME);
    value.to_le_bytes().into_iter().fold(hash, mix)
}

fn hash_vector(hash: u64, v: Vec3) -> u64 {
    [v.x, v.y, v.z]
        .into_iter()
        .fold(hash, |hash, part| hash_number(hash, part.raw() as u64))
}

struct Chains {
    world: World,
    bodies: Vec<BodyId>,
    joints: Vec<JointId>,
    size: Real,
}

fn two_chains_and_a_star(size: Real) -> Chains {
    let mut world = world_without_gravity();
    let shape = ShapeDef {
        density: Real::ONE,
        filter: Filter {
            mask_bits: 0,
            ..ShapeDef::default().filter
        },
        ..ShapeDef::default()
    };
    let half = size / fix!(2.0);
    let mut bodies = Vec::new();
    let mut joints = Vec::new();
    for group in 0..3 {
        for i in 0..CHAIN_LENGTH {
            let star = group == 2;
            let offset = if star && i > 0 {
                let along = |divisor: i32| size * Real::from_int((i / divisor % 3 - 1) as i64);
                Vec3::new(along(1), along(3), along(9))
            } else {
                Vec3::new(size * Real::from_int(i as i64), Real::ZERO, Real::ZERO)
            };
            let height = size * Real::from_int(group as i64 * 4);
            let def = BodyDef {
                type_: if i == 0 && !star {
                    BodyType::Static
                } else {
                    BodyType::Dynamic
                },
                position: at(offset.x, offset.y + height, offset.z),
                angular_velocity: Vec3::new(
                    fix!(0.01),
                    if i % 2 == 1 { fix!(0.02) } else { Real::ZERO },
                    fix!(-0.01),
                ),
                linear_velocity: Vec3::new(Real::ZERO, size / fix!(100.0), Real::ZERO),
                rotation: Quat {
                    v: VEC3_ZERO,
                    s: if i % 3 == 0 { -Real::ONE } else { Real::ONE },
                },
                ..BodyDef::default()
            };
            let body = add_cube_with(&mut world, &def, &shape, half);
            bodies.push(body);
            if i == 0 {
                continue;
            }
            let index = bodies.len() - 1;
            let mut def = SphericalJointDef {
                enable_spring: group == 1,
                enable_motor: group == 1,
                hertz: fix!(2.0),
                max_motor_torque: fix!(100.0),
                motor_velocity: Vec3::new(Real::ZERO, fix!(0.01), Real::ZERO),
                cone_angle: fix!(0.3),
                lower_twist_angle: fix!(-0.2),
                upper_twist_angle: fix!(0.2),
                ..SphericalJointDef::default()
            };
            def.base.body_id_a = bodies[if star { index - i as usize } else { index - 1 }];
            def.base.body_id_b = body;
            if star {
                def.base.local_frame_a.p = offset;
            } else {
                def.base.local_frame_a.p.x = half;
                def.base.local_frame_b.p.x = -half;
            }
            joints.push(create_spherical_joint(&mut world, &def));
        }
    }
    Chains {
        world,
        bodies,
        joints,
        size,
    }
}

fn disturb(chains: &mut Chains, frame: usize) {
    let world = &mut chains.world;
    let bodies = &chains.bodies;
    match frame {
        15 => forget_pushes_every_tick(world),
        25 => remember_pushes(world),
        30 | 50 | 70 => {
            for &joint in &chains.joints {
                spherical_joint_enable_spring(world, joint, frame == 30);
                spherical_joint_enable_motor(world, joint, frame == 70);
                spherical_joint_enable_cone_limit(world, joint, frame == 50);
                spherical_joint_enable_twist_limit(world, joint, frame == 50);
            }
        }
        80 => switch_off(world, bodies[16]),
        82 => switch_on(world, bodies[16]),
        84 => put_to_sleep(world, bodies[8]),
        86 => wake_up(world, bodies[8]),
        90 | 100 => {
            for &body in &bodies[1..CHAIN_LENGTH as usize] {
                if frame == 90 {
                    stop_from_turning(world, body);
                } else {
                    let_turn_again(world, body);
                }
            }
        }
        110 => {
            let mut place = body_get_position(world, bodies[12]);
            place.y += chains.size / fix!(10.0);
            put_at(world, bodies[12], place, QUAT_IDENTITY);
        }
        _ => {}
    }
}

fn hash_chains(chains: &mut Chains) -> u64 {
    let mut hash = HASH_START;
    let world = &mut chains.world;
    for &body in &chains.bodies {
        let place = body_get_transform(world, body);
        hash = hash_vector(hash, Vec3::new(place.p.x, place.p.y, place.p.z));
        hash = hash_vector(hash, place.q.v);
        hash = hash_number(hash, place.q.s.raw() as u64);
        hash = hash_vector(hash, body_get_linear_velocity(world, body));
        hash = hash_vector(hash, body_get_angular_velocity(world, body));
        hash = hash_number(hash, is_awake(world, body) as u64);
    }
    for &joint in &chains.joints {
        hash = hash_vector(hash, joint_get_constraint_force(world, joint));
        hash = hash_vector(hash, joint_get_constraint_torque(world, joint));
    }
    hash
}

#[test]
fn chains_of_ball_joints_give_the_stored_hash() {
    let stored = [
        (fix!(1.0), 0xccf165f88a73ebb7),
        (fix!(250.0), 0x2add50ab7852c3ce),
    ];
    let mut found = Vec::new();
    for (size, _) in stored {
        let mut chains = two_chains_and_a_star(size);
        let mut hash = HASH_START;
        for frame in 0..120 {
            disturb(&mut chains, frame);
            let time = if frame == 10 {
                Real::ZERO
            } else {
                Real::ONE / fix!(60.0)
            };
            chains.world.step(time, [1, 2, 4, 8][frame % 4]);
            if frame == 0 {
                let counts = joints_in_each_color(&chains.world);
                assert!(counts[counts.len() - 1] > 0 && counts[0] >= 32);
            }
            hash = hash_number(hash, hash_chains(&mut chains));
        }
        found.push((size, hash));
    }
    assert_eq!(found, stored, "found {found:x?}");
}
