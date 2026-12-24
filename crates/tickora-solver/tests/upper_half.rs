use tickora_solver::body::{
    body_apply_linear_impulse_to_center, body_get_linear_velocity, body_get_mass,
    body_get_position, body_get_transform, body_is_awake, create_body, destroy_body,
};
use tickora_solver::fix;
use tickora_solver::geometry::Sphere;
use tickora_solver::hull::make_box_hull;
use tickora_solver::id::{BodyId, ShapeId};
use tickora_solver::joint::{create_filter_joint, destroy_joint};
use tickora_solver::math_functions::{POS_ZERO, Pos, VEC3_ONE, VEC3_ZERO, Vec3, WorldTransform};
use tickora_solver::mesh::create_box_mesh;
use tickora_solver::real::Real;
use tickora_solver::shape::{
    create_hull_shape, create_mesh_shape, create_sphere_shape, shape_get_sensor_overlaps,
};
use tickora_solver::types::{
    BodyDef, BodyType, FilterJointDef, ShapeDef, WorldDef, default_query_filter,
};
use tickora_solver::world::{
    World, destroy_world, world_cast_ray_closest, world_get_awake_body_count,
    world_get_contact_events,
};

const TICK: Real = fix!(0.016666667);
const SUB_STEPS: i32 = 4;
const TICKS_TO_SLEEP: i32 = 300;

fn at(x: Real, y: Real, z: Real) -> Pos {
    Pos { x, y, z }
}

fn add_body(world: &mut World, type_: BodyType, position: Pos) -> BodyId {
    let def = BodyDef {
        type_,
        position,
        ..BodyDef::default()
    };
    create_body(world, &def)
}

fn add_box(
    world: &mut World,
    type_: BodyType,
    position: Pos,
    half: Vec3,
    shape: &ShapeDef,
) -> (BodyId, ShapeId) {
    let body = add_body(world, type_, position);
    let hull = make_box_hull(half.x, half.y, half.z);
    let shape = create_hull_shape(world, body, shape, &hull.base);
    (body, shape)
}

fn half_cube() -> Vec3 {
    Vec3::new(fix!(0.5), fix!(0.5), fix!(0.5))
}

fn world_with_floor() -> World {
    let mut world = World::new(&WorldDef::default());
    let half = Vec3::new(fix!(10.0), fix!(1.0), fix!(10.0));
    let below = at(fix!(0.0), -fix!(1.0), fix!(0.0));
    add_box(
        &mut world,
        BodyType::Static,
        below,
        half,
        &ShapeDef::default(),
    );
    world
}

fn add_cube(world: &mut World, height: Real) -> BodyId {
    let position = at(fix!(0.0), height, fix!(0.0));
    add_box(
        world,
        BodyType::Dynamic,
        position,
        half_cube(),
        &ShapeDef::default(),
    )
    .0
}

fn step(world: &mut World, ticks: i32) {
    for _ in 0..ticks {
        world.step(TICK, SUB_STEPS);
    }
}

fn ticks_until_asleep(world: &mut World) -> i32 {
    for tick in 1..=TICKS_TO_SLEEP {
        step(world, 1);
        if world_get_awake_body_count(world) == 0 {
            return tick;
        }
    }
    panic!("still awake after {TICKS_TO_SLEEP} ticks");
}

fn assert_near(value: Real, wanted: Real, tolerance: Real) {
    assert!(
        (value - wanted).abs() <= tolerance,
        "{} is not near {}",
        value.raw(),
        wanted.raw()
    );
}

fn assert_at_rest(world: &World, body: BodyId, height: Real) {
    let transform = body_get_transform(world, body);
    assert_near(transform.p.x, fix!(0.0), fix!(0.01));
    assert_near(transform.p.y, height, fix!(0.01));
    assert_near(transform.p.z, fix!(0.0), fix!(0.01));
    assert_near(transform.q.s, fix!(1.0), fix!(0.001));
    assert_eq!(body_get_linear_velocity(world, body), VEC3_ZERO);
    assert!(!body_is_awake(world, body));
}

fn drop_a_box_on_a_box() -> (i32, WorldTransform, WorldTransform) {
    let mut world = world_with_floor();
    let lower = add_cube(&mut world, fix!(0.5));
    let upper = add_cube(&mut world, fix!(3.0));
    let ticks = ticks_until_asleep(&mut world);
    assert_at_rest(&world, lower, fix!(0.5));
    assert_at_rest(&world, upper, fix!(1.5));
    let result = (
        ticks,
        body_get_transform(&world, lower),
        body_get_transform(&world, upper),
    );
    destroy_world(world);
    result
}

#[test]
fn a_box_dropped_on_a_box_comes_to_rest_and_sleeps() {
    let first = drop_a_box_on_a_box();
    assert!(first.0 > 60, "asleep after only {} ticks", first.0);
    assert_eq!(first, drop_a_box_on_a_box());
}

#[test]
fn every_build_gives_the_same_bits() {
    let (ticks, lower, upper) = drop_a_box_on_a_box();
    let raw = |p: Pos| [p.x.raw(), p.y.raw(), p.z.raw()];
    assert_eq!(ticks, 76);
    assert_eq!(raw(lower.p), [-27, 32760, 15]);
    assert_eq!(raw(upper.p), [-333, 98274, 237]);
}

#[test]
fn a_sleeping_stack_wakes_when_pushed_and_sleeps_again() {
    let mut world = world_with_floor();
    let lower = add_cube(&mut world, fix!(0.5));
    let upper = add_cube(&mut world, fix!(1.5));
    ticks_until_asleep(&mut world);
    let push = Vec3::new(body_get_mass(&world, upper), Real::ZERO, Real::ZERO);
    body_apply_linear_impulse_to_center(&mut world, upper, push, true);
    assert!(body_is_awake(&world, lower) && body_is_awake(&world, upper));
    step(&mut world, 1);
    assert!(body_get_position(&world, upper).x > Real::ZERO);
    ticks_until_asleep(&mut world);
}

#[test]
fn removing_the_lower_box_drops_the_upper_one() {
    let mut world = world_with_floor();
    let lower = add_cube(&mut world, fix!(0.5));
    let upper = add_cube(&mut world, fix!(1.5));
    ticks_until_asleep(&mut world);
    destroy_body(&mut world, lower);
    assert!(body_is_awake(&world, upper));
    ticks_until_asleep(&mut world);
    assert_at_rest(&world, upper, fix!(0.5));
}

#[test]
fn a_free_body_gains_the_speed_of_gravity() {
    let mut world = World::new(&WorldDef::default());
    let body = add_cube(&mut world, fix!(0.0));
    step(&mut world, 60);
    assert_near(
        body_get_linear_velocity(&world, body).y,
        -fix!(10.0),
        fix!(0.01),
    );
    assert_near(body_get_position(&world, body).y, -fix!(5.0), fix!(0.05));
}

#[test]
fn a_box_rests_on_a_level_mesh() {
    let mut world = World::new(&WorldDef::default());
    let ground = add_body(&mut world, BodyType::Static, POS_ZERO);
    let half = Vec3::new(fix!(10.0), fix!(1.0), fix!(10.0));
    let below = Vec3::new(Real::ZERO, -fix!(1.0), Real::ZERO);
    let mesh = create_box_mesh(below, half, true).unwrap();
    create_mesh_shape(&mut world, ground, &ShapeDef::default(), &mesh, VEC3_ONE);
    let body = add_cube(&mut world, fix!(2.0));
    ticks_until_asleep(&mut world);
    assert_at_rest(&world, body, fix!(0.5));
}

#[test]
fn a_fast_ball_does_not_pass_through_a_thin_wall() {
    let mut world = World::new(&WorldDef {
        gravity: VEC3_ZERO,
        ..WorldDef::default()
    });
    let wall = Vec3::new(fix!(0.05), fix!(5.0), fix!(5.0));
    add_box(
        &mut world,
        BodyType::Static,
        POS_ZERO,
        wall,
        &ShapeDef::default(),
    );
    let ball = create_body(
        &mut world,
        &BodyDef {
            type_: BodyType::Dynamic,
            position: at(-fix!(2.0), fix!(0.0), fix!(0.0)),
            linear_velocity: Vec3::new(fix!(300.0), Real::ZERO, Real::ZERO),
            ..BodyDef::default()
        },
    );
    let sphere = Sphere {
        center: VEC3_ZERO,
        radius: fix!(0.1),
    };
    create_sphere_shape(&mut world, ball, &ShapeDef::default(), &sphere);
    step(&mut world, 10);
    assert!(body_get_position(&world, ball).x < Real::ZERO);
}

#[test]
fn a_filter_joint_stops_two_boxes_from_touching() {
    let mut world = world_with_floor();
    let lower = add_cube(&mut world, fix!(0.5));
    let upper = add_cube(&mut world, fix!(2.0));
    let mut def = FilterJointDef::default();
    def.base.body_id_a = lower;
    def.base.body_id_b = upper;
    let joint = create_filter_joint(&mut world, &def);
    ticks_until_asleep(&mut world);
    assert_at_rest(&world, upper, fix!(0.5));
    destroy_joint(&mut world, joint, true);
    assert!(body_is_awake(&world, lower) && body_is_awake(&world, upper));
}

#[test]
fn touching_is_reported_once() {
    let mut world = world_with_floor();
    let shape = ShapeDef {
        enable_contact_events: true,
        ..ShapeDef::default()
    };
    let position = at(fix!(0.0), fix!(1.0), fix!(0.0));
    add_box(&mut world, BodyType::Dynamic, position, half_cube(), &shape);
    let mut begins = 0;
    for _ in 0..120 {
        step(&mut world, 1);
        begins += world_get_contact_events(&world).begin_events.len();
    }
    assert_eq!(begins, 1);
}

#[test]
fn a_sensor_sees_the_box_inside_it() {
    let mut world = world_with_floor();
    let sensor = ShapeDef {
        is_sensor: true,
        enable_sensor_events: true,
        ..ShapeDef::default()
    };
    let watched = ShapeDef {
        enable_sensor_events: true,
        ..ShapeDef::default()
    };
    let above = at(fix!(0.0), fix!(1.0), fix!(0.0));
    let half = Vec3::new(fix!(1.0), fix!(1.0), fix!(1.0));
    let (_, zone) = add_box(&mut world, BodyType::Static, above, half, &sensor);
    let (_, visitor) = add_box(&mut world, BodyType::Dynamic, above, half_cube(), &watched);
    step(&mut world, 2);
    assert_eq!(shape_get_sensor_overlaps(&world, zone, 8), vec![visitor]);
}

#[test]
fn a_ray_stops_at_the_top_of_the_box() {
    let mut world = world_with_floor();
    add_cube(&mut world, fix!(0.5));
    let origin = at(fix!(0.1), fix!(5.0), fix!(0.1));
    let down = Vec3::new(Real::ZERO, -fix!(8.0), Real::ZERO);
    let hit = world_cast_ray_closest(&world, origin, down, &default_query_filter());
    assert!(hit.hit);
    assert_near(hit.point.y, fix!(1.0), fix!(0.001));
    assert_near(hit.normal.y, fix!(1.0), fix!(0.001));
}

fn add_ball(world: &mut World, height: Real, shape: &ShapeDef) -> BodyId {
    let ball = add_body(world, BodyType::Dynamic, at(Real::ZERO, height, Real::ZERO));
    let sphere = Sphere {
        center: VEC3_ZERO,
        radius: fix!(0.5),
    };
    create_sphere_shape(world, ball, shape, &sphere);
    ball
}

#[test]
fn a_bouncy_ball_comes_back_up_and_a_dull_one_does_not() {
    let highest_after_landing = |restitution: Real| {
        let mut world = world_with_floor();
        let mut shape = ShapeDef::default();
        shape.base_material.restitution = restitution;
        let ball = add_ball(&mut world, fix!(2.5), &shape);
        step(&mut world, 45);
        let mut highest = Real::ZERO;
        for _ in 0..60 {
            step(&mut world, 1);
            highest = highest.max(body_get_position(&world, ball).y);
        }
        highest
    };
    assert_near(highest_after_landing(fix!(0.8)), fix!(1.8), fix!(0.2));
    assert_near(highest_after_landing(fix!(0.0)), fix!(0.5), fix!(0.02));
}

#[test]
fn a_hard_landing_is_reported_once_with_its_speed() {
    let mut world = world_with_floor();
    let shape = ShapeDef {
        enable_hit_events: true,
        ..ShapeDef::default()
    };
    add_ball(&mut world, fix!(2.5), &shape);
    let mut speeds = Vec::new();
    for _ in 0..120 {
        step(&mut world, 1);
        let events = world_get_contact_events(&world);
        speeds.extend(events.hit_events.iter().map(|event| event.approach_speed));
    }
    assert_eq!(speeds.len(), 1);
    assert_near(speeds[0], fix!(6.3), fix!(0.3));
}

#[test]
fn a_grid_of_boxes_all_lands_on_the_floor() {
    let mut world = world_with_floor();
    let mut boxes = Vec::new();
    for x in -4..4 {
        for z in -4..4 {
            let position = at(
                Real::from_int(2 * x + 1),
                fix!(1.0),
                Real::from_int(2 * z + 1),
            );
            let shape = ShapeDef::default();
            boxes.push(add_box(&mut world, BodyType::Dynamic, position, half_cube(), &shape).0);
        }
    }
    ticks_until_asleep(&mut world);
    for body in boxes {
        assert_near(body_get_position(&world, body).y, fix!(0.5), fix!(0.01));
    }
}
