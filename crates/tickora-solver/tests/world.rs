mod common;
#[path = "common/shapes.rs"]
mod shapes;

use common::scene::{SUB_STEPS, TICK, add_body, add_box, step};
use shapes::{
    EIGHT_STEPS, ball, near, near_vec, placed, quarter_turn, r, small, two_material_mesh, v,
    world_without_gravity,
};
use std::panic::{AssertUnwindSafe, catch_unwind};
use tickora_solver::body::{
    self, body_get_angular_velocity, body_get_linear_velocity, body_get_position,
    body_get_transform, body_is_awake, create_body, destroy_body,
};
use tickora_solver::constants::{self, MAX_RESTITUTION_ITERATIONS};
use tickora_solver::fix;
use tickora_solver::hull::{self, make_box_hull};
use tickora_solver::id::{BodyId, ShapeId};
use tickora_solver::joint::{self, create_filter_joint};
use tickora_solver::math_functions::{
    Aabb, POS_ZERO, Pos, VEC3_AXIS_Y, VEC3_ONE, VEC3_ZERO, Vec3, length,
};
use tickora_solver::real::Real;
use tickora_solver::shape::{
    self, create_hull_shape, create_mesh_shape, create_sphere_shape, destroy_shape,
    shape_enable_sensor_events, shape_get_sensor_capacity, shape_get_sensor_data,
};
use tickora_solver::types::{
    BodyDef, BodyType, Capacity, Counters, ExplosionDef, Filter, FilterJointDef, MotionLocks,
    ShapeDef, WorldDef, default_query_filter,
};
use tickora_solver::world::{
    Profile, World, destroy_world, world_cast_ray_closest, world_enable_continuous,
    world_enable_restitution_propagation, world_enable_sleeping, world_enable_speculative,
    world_enable_warm_starting, world_explode, world_get_awake_body_count, world_get_body_events,
    world_get_bounds, world_get_contact_events, world_get_contact_recycle_distance,
    world_get_counters, world_get_gravity, world_get_hit_event_threshold, world_get_joint_events,
    world_get_max_capacity, world_get_maximum_linear_speed, world_get_profile,
    world_get_restitution_iterations, world_get_restitution_threshold, world_get_sensor_events,
    world_get_user_data, world_is_continuous_enabled, world_is_restitution_propagation_enabled,
    world_is_sleeping_enabled, world_is_speculative_enabled, world_is_valid,
    world_is_warm_starting_enabled, world_rebuild_static_tree, world_set_contact_recycle_distance,
    world_set_contact_tuning, world_set_custom_filter_callback, world_set_friction_callback,
    world_set_gravity, world_set_hit_event_threshold, world_set_maximum_linear_speed,
    world_set_pre_solve_callback, world_set_restitution_callback, world_set_restitution_iterations,
    world_set_restitution_threshold, world_set_user_data,
};

const ONE: Real = fix!(1.0);

fn half_cube() -> Vec3 {
    v(0.5, 0.5, 0.5)
}

#[test]
fn a_box_falls_on_the_ground() {
    let mut world = World::new(&WorldDef::default());
    assert!(world_is_valid(&world));
    let ground = add_body(&mut world, BodyType::Static, v(0.0, -10.0, 0.0));
    assert!(body::body_is_valid(&world, ground));
    let hull = make_box_hull(r(50.0), r(10.0), r(50.0)).base;
    create_hull_shape(&mut world, ground, &ShapeDef::default(), &hull);
    let body = add_body(&mut world, BodyType::Dynamic, v(0.0, 4.0, 0.0));
    let mut def = ShapeDef {
        density: ONE,
        ..ShapeDef::default()
    };
    def.base_material.friction = r(0.3);
    create_hull_shape(&mut world, body, &def, &hull::make_cube_hull(ONE).base);
    step(&mut world, 90);
    let end = body_get_transform(&world, body);
    near(end.p.y, ONE, r(0.01));
    small(end.q.v.x, r(0.01));
    small(end.q.v.z, r(0.01));
    destroy_world(world);
}

#[test]
fn an_empty_world_can_step() {
    let mut world = World::new(&WorldDef::default());
    for _ in 0..60 {
        world.step(TICK, 1);
    }
    assert_eq!(world.step_index, 60);
    destroy_world(world);
}

#[test]
fn bodies_can_come_and_go_between_steps() {
    let mut world = World::new(&WorldDef::default());
    let hull = hull::make_cube_hull(r(0.5)).base;
    let mut bodies = Vec::new();
    for tick in 0..30 {
        if tick < 10 {
            let body = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
            create_hull_shape(&mut world, body, &ShapeDef::default(), &hull);
            bodies.push(body);
        } else if tick > 10 {
            if let Some(body) = bodies.pop() {
                destroy_body(&mut world, body);
            }
        }
        world.step(TICK, 3);
    }
    let counters = world_get_counters(&world);
    assert_eq!(counters.body_count, 0);
    assert_eq!(counters.shape_count, 0);
    assert_eq!(counters.contact_count, 0);
    destroy_world(world);
}

#[test]
fn a_destroyed_body_is_not_valid() {
    let mut world = World::new(&WorldDef::default());
    let bodies = [(); 2].map(|_| create_body(&mut world, &BodyDef::default()));
    for body in bodies {
        assert!(body::body_is_valid(&world, body));
        destroy_body(&mut world, body);
        assert!(!body::body_is_valid(&world, body));
    }
    assert!(!body::body_is_valid(&world, bodies[0]));
}

#[test]
fn ids_of_another_world_are_not_valid() {
    let mut world = World::new(&WorldDef::default());
    let first = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    let second = add_body(&mut world, BodyType::Dynamic, v(5.0, 0.0, 0.0));
    let shape = create_sphere_shape(
        &mut world,
        first,
        &ShapeDef::default(),
        &ball(VEC3_ZERO, 0.5),
    );
    let mut def = FilterJointDef::default();
    def.base.body_id_a = first;
    def.base.body_id_b = second;
    let joint = create_filter_joint(&mut world, &def);
    let answers = |world: &World| {
        [
            body::body_is_valid(world, first),
            shape::shape_is_valid(world, shape),
            joint::joint_is_valid(world, joint),
        ]
    };
    assert_eq!(answers(&world), [true; 3]);
    world.world_id += 1;
    assert_eq!(answers(&world), [false; 3]);
}

#[test]
fn many_worlds_live_side_by_side() {
    for _ in 0..100 {
        let mut worlds: Vec<World> = (0..64).map(|_| World::new(&WorldDef::default())).collect();
        for world in &mut worlds {
            create_body(world, &BodyDef::default());
            for _ in 0..10 {
                world.step(TICK, 1);
            }
            assert!(world_is_valid(world));
            assert_eq!(world_get_counters(world).body_count, 1);
        }
        worlds.into_iter().rev().for_each(destroy_world);
    }
}

fn never(_: &World, _: ShapeId, _: ShapeId, _: u64) -> bool {
    false
}

fn never_solve(_: ShapeId, _: ShapeId, _: Pos, _: Vec3, _: u64) -> bool {
    false
}

#[test]
fn settings_are_kept_and_clamped() {
    let mut world = World::new(&WorldDef::default());
    let below = -ONE;

    world_enable_sleeping(&mut world, false);
    assert!(!world_is_sleeping_enabled(&world));
    world_enable_continuous(&mut world, false);
    assert!(!world_is_continuous_enabled(&world));
    world_enable_warm_starting(&mut world, false);
    assert!(!world_is_warm_starting_enabled(&world));
    world_enable_speculative(&mut world, false);
    assert!(!world_is_speculative_enabled(&world));
    world_enable_restitution_propagation(&mut world, true);
    assert!(world_is_restitution_propagation_enabled(&world));

    world_set_restitution_threshold(&mut world, fix!(2.0));
    assert_eq!(world_get_restitution_threshold(&world), fix!(2.0));
    world_set_restitution_threshold(&mut world, below);
    assert_eq!(world_get_restitution_threshold(&world), Real::ZERO);
    world_set_hit_event_threshold(&mut world, fix!(100.0));
    assert_eq!(world_get_hit_event_threshold(&world), fix!(100.0));
    world_set_hit_event_threshold(&mut world, below);
    assert_eq!(world_get_hit_event_threshold(&world), Real::ZERO);
    world_set_contact_recycle_distance(&mut world, fix!(0.25));
    assert_eq!(world_get_contact_recycle_distance(&world), fix!(0.25));
    world_set_contact_recycle_distance(&mut world, below);
    assert_eq!(world_get_contact_recycle_distance(&world), Real::ZERO);
    for (given, kept) in [(-1, 0), (3, 3), (1000, MAX_RESTITUTION_ITERATIONS)] {
        world_set_restitution_iterations(&mut world, given);
        assert_eq!(world_get_restitution_iterations(&world), kept);
    }

    let gravity = v(1.0, 2.0, 0.0);
    world_set_gravity(&mut world, gravity);
    assert_eq!(world_get_gravity(&world), gravity);
    world_set_maximum_linear_speed(&mut world, fix!(10.0));
    assert_eq!(world_get_maximum_linear_speed(&world), fix!(10.0));
    world_set_user_data(&mut world, 99);
    assert_eq!(world_get_user_data(&world), 99);

    world_set_contact_tuning(&mut world, fix!(10.0), fix!(2.0), fix!(4.0));
    let tuning = |world: &World| {
        [
            world.contact_hertz,
            world.contact_damping_ratio,
            world.contact_speed,
        ]
    };
    assert_eq!(tuning(&world), [fix!(10.0), fix!(2.0), fix!(4.0)]);
    world_set_contact_tuning(&mut world, below, below, below);
    assert_eq!(tuning(&world), [Real::ZERO; 3]);

    world_set_custom_filter_callback(&mut world, Some(never), 5);
    world_set_pre_solve_callback(&mut world, Some(never_solve), 6);
    assert!(world.custom_filter_fcn.is_some() && world.custom_filter_context == 5);
    assert!(world.pre_solve_fcn.is_some() && world.pre_solve_context == 6);
    world_explode(&mut world, &ExplosionDef::default());
    assert_eq!(world_get_awake_body_count(&world), 0);
    world.step(ONE, 1);
}

fn sliding_box(world: &mut World) -> BodyId {
    let def = ShapeDef::default();
    let floor = v(0.0, -1.0, 0.0);
    add_box(world, BodyType::Static, floor, v(50.0, 1.0, 50.0), &def);
    let above = v(0.0, 0.5, 0.0);
    let (body, _) = add_box(world, BodyType::Dynamic, above, half_cube(), &def);
    body::body_set_linear_velocity(world, body, v(4.0, 0.0, 0.0));
    body
}

#[test]
fn the_friction_and_bounce_of_a_contact_can_be_replaced() {
    let mut speeds = Vec::new();
    for slippery in [false, true] {
        let mut world = World::new(&WorldDef::default());
        if slippery {
            world_set_friction_callback(&mut world, Some(|_, _, _, _| Real::ZERO));
        }
        let body = sliding_box(&mut world);
        step(&mut world, 30);
        speeds.push(body_get_linear_velocity(&world, body).x);
        world_set_friction_callback(&mut world, None);
        step(&mut world, 60);
        small(body_get_linear_velocity(&world, body).x, r(0.01));
    }
    assert!(speeds[0] < fix!(2.0));
    near(speeds[1], fix!(4.0), r(0.01));

    let mut world = World::new(&WorldDef::default());
    world_set_restitution_callback(&mut world, Some(|_, _, _, _| fix!(1.0)));
    let body = sliding_box(&mut world);
    body::body_set_transform(&mut world, body, v(0.0, 2.0, 0.0), placed(VEC3_ZERO).q);
    let mut highest_speed = Real::ZERO;
    for _ in 0..60 {
        step(&mut world, 1);
        highest_speed = highest_speed.max(body_get_linear_velocity(&world, body).y);
    }
    assert!(highest_speed > fix!(3.0));
}

fn refuses_when_locked<T: PartialEq>(
    world: &mut World,
    call: impl Fn(&mut World) -> T,
    refusal: T,
) {
    world.locked = true;
    let answer = catch_unwind(AssertUnwindSafe(|| call(world)));
    world.locked = false;
    assert_eq!(answer.is_err(), cfg!(debug_assertions));
    assert!(answer.map_or(true, |answer| answer == refusal));
}

#[test]
fn a_locked_world_answers_nothing_and_changes_nothing() {
    let mut world = World::new(&WorldDef::default());
    let def = ShapeDef::default();
    let (body, _) = add_box(&mut world, BodyType::Dynamic, POS_ZERO, half_cube(), &def);
    step(&mut world, 1);
    let world = &mut world;
    refuses_when_locked(world, |world| world_get_awake_body_count(world), 0);
    refuses_when_locked(
        world,
        |world| world_get_counters(world),
        Counters::default(),
    );
    refuses_when_locked(
        world,
        |world| world_get_max_capacity(world),
        Capacity::default(),
    );
    refuses_when_locked(world, |world| world_get_profile(world), Profile::default());
    refuses_when_locked(world, |world| world_get_body_events(world).len(), 0);
    refuses_when_locked(world, |world| world_get_joint_events(world).len(), 0);
    refuses_when_locked(
        world,
        |world| world_set_custom_filter_callback(world, Some(never), 1),
        (),
    );
    refuses_when_locked(
        world,
        |world| world_set_pre_solve_callback(world, Some(never_solve), 1),
        (),
    );
    refuses_when_locked(
        world,
        |world| world_set_restitution_threshold(world, ONE + ONE),
        (),
    );
    refuses_when_locked(world, |world| step(world, 1), ());
    assert!(world.custom_filter_fcn.is_none() && world.pre_solve_fcn.is_none());
    assert_eq!(world_get_restitution_threshold(world), ONE);
    assert_eq!(world.step_index, 1);
    assert_eq!(world_get_awake_body_count(world), 1);
    assert_eq!(world_get_profile(world), Profile::default());
    assert!(body::body_is_valid(world, body));
}

#[test]
fn a_step_of_no_time_finds_contacts_but_moves_nothing() {
    let mut world = world_without_gravity();
    let def = ShapeDef {
        enable_contact_events: true,
        density: ONE,
        ..ShapeDef::default()
    };
    let sphere = ball(VEC3_ZERO, 0.5);
    let fixed = add_body(&mut world, BodyType::Static, POS_ZERO);
    create_sphere_shape(&mut world, fixed, &def, &sphere);
    let body = add_body(&mut world, BodyType::Dynamic, v(0.0, 0.75, 0.0));
    body::body_set_linear_velocity(&mut world, body, v(0.0, -1.0, 0.0));
    create_sphere_shape(&mut world, body, &def, &sphere);
    let before = body_get_transform(&world, body);
    world.step(Real::ZERO, 4);
    assert_eq!(world_get_contact_events(&world).begin_events.len(), 1);
    assert_eq!(body_get_transform(&world, body), before);
    assert_eq!(body_get_linear_velocity(&world, body), v(0.0, -1.0, 0.0));
    assert_eq!(world.step_index, 0);
    step(&mut world, 1);
    assert_eq!(world.step_index, 1);
}

#[test]
fn sleep_and_bullet_switches_stay_as_set() {
    let mut world = World::new(&WorldDef::default());
    let body = create_body(
        &mut world,
        &BodyDef {
            type_: BodyType::Dynamic,
            enable_sleep: false,
            ..BodyDef::default()
        },
    );
    assert!(!body::body_is_sleep_enabled(&world, body));
    for flag in [true, true, false] {
        body::body_enable_sleep(&mut world, body, flag);
        assert!(!world.locked);
        assert_eq!(body::body_is_sleep_enabled(&world, body), flag);
    }
    body::body_enable_sleep(&mut world, body, true);
    step(&mut world, 1);

    for is_bullet in [false, true] {
        let body = create_body(
            &mut world,
            &BodyDef {
                type_: BodyType::Dynamic,
                is_bullet,
                ..BodyDef::default()
            },
        );
        assert_eq!(body::body_is_bullet(&world, body), is_bullet);
        body::body_set_bullet(&mut world, body, !is_bullet);
        assert_eq!(body::body_is_bullet(&world, body), !is_bullet);
        let locks = MotionLocks {
            linear_x: true,
            ..MotionLocks::default()
        };
        body::body_set_motion_locks(&mut world, body, locks);
        assert_eq!(body::body_is_bullet(&world, body), !is_bullet);
    }
}

#[test]
fn a_move_event_carries_the_pose_of_a_stopped_fast_body() {
    let mut world = World::new(&WorldDef::default());
    let wall = v(0.1, 5.0, 5.0);
    let def = ShapeDef::default();
    add_box(&mut world, BodyType::Static, POS_ZERO, wall, &def);
    let body = create_body(
        &mut world,
        &BodyDef {
            type_: BodyType::Dynamic,
            gravity_scale: Real::ZERO,
            position: v(3.0, 0.0, 0.0),
            linear_velocity: v(-30.0, 0.0, 0.0),
            user_data: 42,
            ..BodyDef::default()
        },
    );
    let light = ShapeDef {
        density: ONE,
        ..ShapeDef::default()
    };
    create_sphere_shape(&mut world, body, &light, &ball(VEC3_ZERO, 0.25));
    let mut moves = 0;
    for _ in 0..30 {
        step(&mut world, 1);
        for event in world_get_body_events(&world) {
            assert_eq!(event.body_id, body);
            assert_eq!(event.user_data, 42);
            assert_eq!(event.transform, body_get_transform(&world, body));
            moves += 1;
        }
    }
    assert!(moves > 0);
    let x = body_get_position(&world, body).x;
    assert!(r(0.2) < x && x < r(0.8), "{}", x.raw());
}

fn moved_nodes(world: &World) -> usize {
    let tree = &world.broad_phase.trees[BodyType::Dynamic as usize];
    let nodes = tree.node_views();
    let moved = nodes.iter().filter(|node| !node.is_empty && node.is_moved);
    moved.count()
}

#[test]
fn a_tree_forgets_a_moved_proxy_that_was_destroyed() {
    let mut world = world_without_gravity();
    let def = ShapeDef::default();
    let sphere = ball(VEC3_ZERO, 0.25);
    for index in 0..8 {
        let position = v(2.0 * index as f64, 0.0, 0.0);
        let resting = add_body(&mut world, BodyType::Dynamic, position);
        create_sphere_shape(&mut world, resting, &def, &sphere);
    }
    let mover = add_body(&mut world, BodyType::Dynamic, v(7.0, 1.0, 0.0));
    body::body_set_linear_velocity(&mut world, mover, v(6.0, 0.0, 0.0));
    create_sphere_shape(&mut world, mover, &def, &sphere);
    step(&mut world, 1);
    assert!(moved_nodes(&world) > 0);
    destroy_body(&mut world, mover);
    let tree = BodyType::Dynamic as usize;
    world.broad_phase.trees[tree].validate();
    assert_eq!(moved_nodes(&world), 0);
    step(&mut world, 1);
    assert_eq!(moved_nodes(&world), 0);
    assert!(world.broad_phase.trees[tree].dfs_ordered());
}

fn watcher() -> ShapeDef {
    ShapeDef {
        is_sensor: true,
        enable_sensor_events: true,
        ..ShapeDef::default()
    }
}

fn watched() -> ShapeDef {
    ShapeDef {
        enable_sensor_events: true,
        ..ShapeDef::default()
    }
}

fn sensor_events(world: &World) -> (Vec<ShapeId>, Vec<ShapeId>) {
    let events = world_get_sensor_events(world);
    let begins = events.begin_events.iter();
    let ends = events.end_events.iter();
    (
        begins.map(|event| event.visitor_shape_id).collect(),
        ends.map(|event| event.visitor_shape_id).collect(),
    )
}

#[test]
fn a_sensor_bullet_sees_the_wall_it_flies_through() {
    let mut world = World::new(&WorldDef::default());
    let half = v(0.5, 10.0, 1.0);
    let place = v(1.5, 11.0, 0.0);
    let (_, wall) = add_box(&mut world, BodyType::Static, place, half, &watched());
    let bullet = create_body(
        &mut world,
        &BodyDef {
            type_: BodyType::Dynamic,
            is_bullet: true,
            gravity_scale: Real::ZERO,
            position: v(7.39814, 4.0, 0.0),
            linear_velocity: v(-20.0, 0.0, 0.0),
            ..BodyDef::default()
        },
    );
    let sphere = ball(VEC3_ZERO, 0.1);
    let sensor = create_sphere_shape(&mut world, bullet, &watcher(), &sphere);
    let (mut begins, mut ends) = (Vec::new(), Vec::new());
    while body_get_position(&world, bullet).x >= -ONE {
        step(&mut world, 1);
        let events = world_get_sensor_events(&world);
        assert!(
            events
                .begin_events
                .iter()
                .all(|event| event.sensor_shape_id == sensor)
        );
        assert!(
            events
                .end_events
                .iter()
                .all(|event| event.sensor_shape_id == sensor)
        );
        let (begun, ended) = sensor_events(&world);
        begins.extend(begun);
        ends.extend(ended);
    }
    assert_eq!(begins, [wall]);
    assert_eq!(ends, [wall]);
}

fn times_seen(add_visitor: impl Fn(&mut World, BodyId, &ShapeDef)) -> usize {
    let mut world = world_without_gravity();
    let visitor = add_body(&mut world, BodyType::Static, POS_ZERO);
    add_visitor(&mut world, visitor, &watched());
    let sensor = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    create_sphere_shape(&mut world, sensor, &watcher(), &ball(VEC3_ZERO, 0.5));
    (0..4)
        .map(|_| {
            step(&mut world, 1);
            sensor_events(&world).0.len()
        })
        .sum()
}

#[test]
fn a_sensor_sees_convex_visitors_only() {
    let by_hull = times_seen(|world, body, def| {
        create_hull_shape(world, body, def, &hull::make_cube_hull(ONE).base);
    });
    assert_eq!(by_hull, 1);
    let by_mesh = times_seen(|world, body, def| {
        create_mesh_shape(world, body, def, &two_material_mesh(), v(5.0, 1.0, 5.0));
    });
    assert_eq!(by_mesh, 0);
}

struct Zone {
    world: World,
    zone: ShapeId,
    visitor_body: BodyId,
    visitor: ShapeId,
}

fn visited_zone(zone_def: &ShapeDef, visitor_def: &ShapeDef) -> Zone {
    let mut world = world_without_gravity();
    let size = v(1.0, 1.0, 1.0);
    let (_, zone) = add_box(&mut world, BodyType::Static, POS_ZERO, size, zone_def);
    let visitor_body = add_body(&mut world, BodyType::Dynamic, v(0.9, 0.0, 0.0));
    let sphere = ball(VEC3_ZERO, 0.25);
    let visitor = create_sphere_shape(&mut world, visitor_body, visitor_def, &sphere);
    step(&mut world, 1);
    Zone {
        world,
        zone,
        visitor_body,
        visitor,
    }
}

fn move_visitor(zone: &mut Zone, x: f64) -> (Vec<ShapeId>, Vec<ShapeId>) {
    let turn = quarter_turn(VEC3_AXIS_Y);
    body::body_set_transform(&mut zone.world, zone.visitor_body, v(x, 0.0, 0.0), turn);
    step(&mut zone.world, 1);
    sensor_events(&zone.world)
}

#[test]
fn a_sensor_reports_coming_staying_and_leaving() {
    let mut zone = visited_zone(&watcher(), &watched());
    let visitor = zone.visitor;
    assert_eq!(sensor_events(&zone.world), (vec![visitor], vec![]));
    assert_eq!(shape_get_sensor_capacity(&zone.world, zone.zone), 1);
    assert_eq!(shape_get_sensor_data(&zone.world, zone.zone, 4), [visitor]);
    assert!(shape_get_sensor_data(&zone.world, zone.zone, 0).is_empty());
    assert!(shape_get_sensor_data(&zone.world, visitor, 4).is_empty());
    assert_eq!(move_visitor(&mut zone, 0.5), (vec![], vec![]));
    assert_eq!(move_visitor(&mut zone, 1.3), (vec![], vec![visitor]));
    assert_eq!(shape_get_sensor_capacity(&zone.world, zone.zone), 0);
    assert_eq!(move_visitor(&mut zone, 0.9), (vec![visitor], vec![]));
}

#[test]
fn a_sensor_forgets_a_destroyed_visitor_and_tells_one_shape_from_the_next() {
    let mut zone = visited_zone(&watcher(), &watched());
    let old = zone.visitor;
    destroy_shape(&mut zone.world, old, true);
    let sphere = ball(VEC3_ZERO, 0.25);
    let new = create_sphere_shape(&mut zone.world, zone.visitor_body, &watched(), &sphere);
    assert_eq!(new.index1, old.index1);
    step(&mut zone.world, 1);
    assert_eq!(sensor_events(&zone.world), (vec![new], vec![old]));
    destroy_body(&mut zone.world, zone.visitor_body);
    step(&mut zone.world, 1);
    assert_eq!(sensor_events(&zone.world), (vec![], vec![new]));
}

#[test]
fn a_destroyed_sensor_ends_its_overlaps_and_leaves_the_others_working() {
    let mut zone = visited_zone(&watcher(), &watched());
    let (_, other) = add_box(
        &mut zone.world,
        BodyType::Static,
        POS_ZERO,
        v(1.0, 1.0, 1.0),
        &watcher(),
    );
    step(&mut zone.world, 1);
    assert_eq!(zone.world.sensors.len(), 2);
    destroy_shape(&mut zone.world, zone.zone, true);
    assert_eq!(zone.world.sensors.len(), 1);
    step(&mut zone.world, 1);
    let events = world_get_sensor_events(&zone.world);
    let mut ended: Vec<_> = events
        .end_events
        .iter()
        .map(|event| (event.sensor_shape_id, event.visitor_shape_id))
        .collect();
    ended.sort_by_key(|(sensor, visitor)| (sensor.index1, visitor.index1));
    let wanted = [
        (zone.zone, zone.visitor),
        (zone.zone, other),
        (other, zone.zone),
    ];
    assert_eq!(ended, wanted);
    assert_eq!(shape_get_sensor_data(&zone.world, other, 4), [zone.visitor]);
    let visitor = zone.visitor;
    assert_eq!(move_visitor(&mut zone, 9.0), (vec![], vec![visitor]));
}

#[test]
fn a_sensor_with_its_events_off_ends_what_it_saw() {
    let mut zone = visited_zone(&watcher(), &watched());
    shape_enable_sensor_events(&mut zone.world, zone.zone, false);
    step(&mut zone.world, 1);
    assert_eq!(sensor_events(&zone.world), (vec![], vec![zone.visitor]));
    step(&mut zone.world, 1);
    assert_eq!(sensor_events(&zone.world), (vec![], vec![]));
}

#[test]
fn a_sensor_leaves_out_what_the_filters_leave_out() {
    let seen = |zone_def: &ShapeDef, visitor_def: &ShapeDef| {
        let zone = visited_zone(zone_def, visitor_def);
        !sensor_events(&zone.world).0.is_empty()
    };
    let nothing = Filter {
        mask_bits: 0,
        ..Filter::default()
    };
    assert!(seen(&watcher(), &watched()));
    assert!(!seen(&watcher(), &ShapeDef::default()));
    for (zone_filter, visitor_filter) in
        [(nothing, Filter::default()), (Filter::default(), nothing)]
    {
        let zone = ShapeDef {
            filter: zone_filter,
            ..watcher()
        };
        let visitor = ShapeDef {
            filter: visitor_filter,
            ..watched()
        };
        assert!(!seen(&zone, &visitor));
    }
}

fn zone_first(world: &World, first: ShapeId, second: ShapeId, context: u64) -> bool {
    assert!(world.shapes[first.index1 as usize - 1].sensor_index >= 0);
    assert!(world.shapes[second.index1 as usize - 1].sensor_index < 0);
    context == 1
}

#[test]
fn a_custom_filter_decides_what_a_sensor_sees() {
    for (context, asks, wanted) in [(1, true, 1), (0, true, 0), (0, false, 1)] {
        let mut zone = visited_zone(&watcher(), &watched());
        move_visitor(&mut zone, 9.0);
        world_set_custom_filter_callback(&mut zone.world, Some(zone_first), context);
        let def = ShapeDef {
            enable_custom_filtering: asks,
            ..watched()
        };
        let body = add_body(&mut zone.world, BodyType::Dynamic, POS_ZERO);
        create_sphere_shape(&mut zone.world, body, &def, &ball(VEC3_ZERO, 0.25));
        step(&mut zone.world, 1);
        let overlaps = shape_get_sensor_data(&zone.world, zone.zone, 4);
        assert_eq!(overlaps.len(), wanted);
    }
}

#[test]
fn a_sensor_ignores_the_shapes_of_its_own_body() {
    let mut world = world_without_gravity();
    let body = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    let sphere = ball(VEC3_ZERO, 0.5);
    let sensor = create_sphere_shape(&mut world, body, &watcher(), &sphere);
    create_sphere_shape(&mut world, body, &watched(), &sphere);
    step(&mut world, 2);
    assert!(shape_get_sensor_data(&world, sensor, 4).is_empty());
}

fn blast(position: Pos) -> ExplosionDef {
    ExplosionDef {
        position,
        radius: fix!(5.0),
        falloff: Real::ZERO,
        impulse_per_area: fix!(10.0),
        ..ExplosionDef::default()
    }
}

fn blown_ball(base: Pos, scale: Real, def: &ExplosionDef) -> (Vec3, Vec3) {
    let mut world = world_without_gravity();
    let body = add_body(&mut world, BodyType::Dynamic, base);
    let shape = ShapeDef {
        explosion_scale: scale,
        ..ShapeDef::default()
    };
    create_sphere_shape(&mut world, body, &shape, &ball(VEC3_ZERO, 1.0));
    world_explode(&mut world, def);
    (
        body_get_linear_velocity(&world, body),
        body_get_angular_velocity(&world, body),
    )
}

#[test]
fn an_explosion_pushes_away_from_its_center() {
    let beside = v(3.0, 0.0, 0.0);
    let (velocity, spin) = blown_ball(POS_ZERO, ONE, &blast(beside));
    near(velocity.x, r(-10.0 * 3.0 / 4000.0), EIGHT_STEPS);
    small(velocity.y, EIGHT_STEPS);
    small(velocity.z, EIGHT_STEPS);
    small(length(spin), EIGHT_STEPS);

    let far = v(1.0e7, 1.0e7, 1.0e7);
    let (far_velocity, _) = blown_ball(far, ONE, &blast(far + beside));
    near_vec(far_velocity, velocity, EIGHT_STEPS);

    let inside = blown_ball(POS_ZERO, ONE, &blast(POS_ZERO)).0;
    assert!(inside.x > Real::ZERO);
}

#[test]
fn an_explosion_fades_with_distance_scale_and_mask() {
    let strong = ExplosionDef {
        impulse_per_area: fix!(10000.0),
        ..blast(v(3.0, 0.0, 0.0))
    };
    let speed = |scale, def: &ExplosionDef| -blown_ball(POS_ZERO, scale, def).0.x;
    let full = speed(ONE, &strong);
    near(full, r(7.5), r(0.01));
    let fading = ExplosionDef {
        radius: ONE,
        falloff: fix!(4.0),
        ..strong
    };
    near(speed(ONE, &fading), r(7.5 * 0.75), r(0.01));
    near(speed(fix!(0.5), &strong), r(3.75), r(0.01));
    assert_eq!(speed(Real::ZERO, &strong), Real::ZERO);
    let short = ExplosionDef {
        radius: ONE,
        ..strong
    };
    assert_eq!(speed(ONE, &short), Real::ZERO);
    let masked = ExplosionDef {
        mask_bits: 0,
        ..strong
    };
    assert_eq!(speed(ONE, &masked), Real::ZERO);
}

#[test]
fn an_explosion_beside_the_center_turns_and_wakes_a_body() {
    let mut world = world_without_gravity();
    let def = ShapeDef::default();
    let (body, _) = add_box(
        &mut world,
        BodyType::Dynamic,
        POS_ZERO,
        v(1.0, 0.2, 0.2),
        &def,
    );
    step(&mut world, 1);
    body::body_set_awake(&mut world, body, false);
    assert_eq!(world_get_awake_body_count(&world), 0);
    let beside = ExplosionDef {
        impulse_per_area: fix!(1000.0),
        ..blast(v(1.5, 2.0, 0.0))
    };
    world_explode(&mut world, &beside);
    assert!(body_is_awake(&world, body));
    assert!(body_get_linear_velocity(&world, body).y < Real::ZERO);
    assert!(body_get_angular_velocity(&world, body).z < Real::ZERO);
}

#[test]
fn the_bounds_hold_every_shape() {
    let mut world = world_without_gravity();
    let nothing = Aabb {
        lower_bound: VEC3_ZERO,
        upper_bound: VEC3_ZERO,
    };
    assert_eq!(world_get_bounds(&world), nothing);
    let def = ShapeDef::default();
    let half = v(1.0, 2.0, 1.0);
    add_box(&mut world, BodyType::Static, v(-5.0, 0.0, 0.0), half, &def);
    add_box(
        &mut world,
        BodyType::Kinematic,
        v(0.0, 9.0, 0.0),
        half,
        &def,
    );
    add_box(&mut world, BodyType::Dynamic, v(5.0, 0.0, -7.0), half, &def);
    let bounds = world_get_bounds(&world);
    let margin = r(0.05) + fix!(2.0) * constants::speculative_distance();
    near_vec(bounds.lower_bound, v(-6.0, -2.0, -8.0), margin);
    near_vec(bounds.upper_bound, v(6.0, 11.0, 1.0), margin);
    assert!(bounds.lower_bound.x < r(-6.0) && bounds.upper_bound.y > r(11.0));
}

fn pile() -> World {
    let mut world = World::new(&WorldDef::default());
    let def = ShapeDef::default();
    let floor = v(0.0, -1.0, 0.0);
    add_box(
        &mut world,
        BodyType::Static,
        floor,
        v(20.0, 1.0, 20.0),
        &def,
    );
    let ground = add_body(&mut world, BodyType::Static, POS_ZERO);
    let mesh = two_material_mesh();
    create_mesh_shape(&mut world, ground, &def, &mesh, VEC3_ONE);
    let mut bodies = Vec::new();
    for index in 0..12 {
        let place = v(
            -2.0 + (index % 3) as f64 * 2.0,
            0.5 + (index / 3) as f64,
            0.0,
        );
        bodies.push(add_box(&mut world, BodyType::Dynamic, place, half_cube(), &def).0);
    }
    let mut joint = FilterJointDef::default();
    joint.base.body_id_a = bodies[0];
    joint.base.body_id_b = bodies[11];
    create_filter_joint(&mut world, &joint);
    world
}

fn validate(world: &World) {
    world.validate_solver_sets();
    world.validate_contacts();
    world.validate_connectivity();
}

#[test]
fn a_pile_stays_consistent_awake_asleep_and_while_it_changes() {
    let mut world = pile();
    let mut ticks = 0;
    while world_get_awake_body_count(&world) > 0 {
        step(&mut world, 1);
        validate(&world);
        ticks += 1;
        assert!(ticks < 600);
    }
    assert!(world_get_contact_events(&world).begin_events.is_empty());
    let counters = world_get_counters(&world);
    assert_eq!(counters.awake_contact_count, 0);
    assert!(counters.contact_count >= 12);
    let ray = world_cast_ray_closest(
        &world,
        v(0.0, 9.0, 0.0),
        v(0.0, -9.0, 0.0),
        &default_query_filter(),
    );
    destroy_shape(&mut world, ray.shape_id, true);
    validate(&world);
    step(&mut world, 5);
    validate(&world);
    destroy_world(world);
}

#[cfg(debug_assertions)]
type Break = (&'static str, fn(&mut World));

#[test]
#[cfg(debug_assertions)]
fn the_checks_notice_a_broken_world() {
    let breaks: [Break; 6] = [
        ("a contact without its touching flag", |world| {
            let touching = tickora_solver::contact::contact_flags::TOUCHING;
            for contact in &mut world.contacts {
                contact.flags &= !touching;
            }
        }),
        ("a contact in the wrong island", |world| {
            for contact in &mut world.contacts {
                contact.island_id += 1;
            }
        }),
        ("a joint in the wrong island", |world| {
            world.joints[0].island_id += 1;
        }),
        ("a contact with the wrong place", |world| {
            let contact = world.contacts.iter_mut().find(|c| c.color_index >= 0);
            contact.unwrap().local_index += 1;
        }),
        ("a triangle that the mesh lacks", |world| {
            use tickora_solver::contact::ContactGeometry;
            for contact in &mut world.contacts {
                if let ContactGeometry::Mesh(mesh) = &mut contact.geometry {
                    mesh.triangle_cache[0].triangle_index = 2;
                    return;
                }
            }
            panic!("no mesh contact");
        }),
        ("a body in the wrong set", |world| {
            world.solver_sets[tickora_solver::solver_set::AWAKE_SET as usize].body_sims[0]
                .body_id += 1;
        }),
    ];
    for (name, break_world) in breaks {
        let mut world = pile();
        step(&mut world, 3);
        validate(&world);
        break_world(&mut world);
        let noticed = catch_unwind(AssertUnwindSafe(|| validate(&world))).is_err();
        assert!(noticed, "{name}");
    }
}

#[test]
fn the_counters_and_the_capacity_follow_the_world() {
    let mut world = pile();
    step(&mut world, 1);
    assert!(world_get_counters(&world).sat_call_count > 0);
    step(&mut world, 2);
    let counters = world_get_counters(&world);
    assert_eq!(counters.body_count, 14);
    assert_eq!(counters.shape_count, 14);
    assert_eq!(counters.joint_count, 1);
    assert_eq!(counters.contact_count, world.contact_id_pool.id_count());
    assert!(counters.awake_contact_count >= 12);
    assert!(counters.island_count >= 1);
    assert!(counters.static_tree_height >= 1 && counters.tree_height >= 3);
    let in_colors: i32 = counters.color_counts.iter().sum();
    assert!(in_colors >= 12);
    let capacity = world_get_max_capacity(&world);
    assert_eq!(capacity.static_shape_count, 2);
    assert_eq!(capacity.dynamic_shape_count, 12);
    assert_eq!(capacity.static_body_count, 2);
    assert_eq!(capacity.dynamic_body_count, 12);
    assert!(capacity.contact_count >= 12);
}

#[test]
fn a_rebuilt_static_tree_answers_the_same() {
    let mut world = world_without_gravity();
    let def = ShapeDef::default();
    for index in 0..40 {
        let place = v(index as f64, (index * 7 % 5) as f64, (index * 3 % 7) as f64);
        add_box(&mut world, BodyType::Static, place, half_cube(), &def);
    }
    let answers = |world: &World| -> Vec<_> {
        (0..40)
            .map(|index| {
                let origin = v(index as f64 + 0.1, 9.0, (index % 7) as f64);
                let down = v(0.0, -20.0, 0.0);
                let hit = world_cast_ray_closest(world, origin, down, &default_query_filter());
                (hit.hit, hit.shape_id, hit.fraction)
            })
            .collect()
    };
    let before = answers(&world);
    assert!(before.iter().any(|answer| answer.0));
    world_rebuild_static_tree(&mut world);
    world.broad_phase.trees[BodyType::Static as usize].validate();
    assert_eq!(answers(&world), before);
}

#[test]
fn a_world_without_sleep_or_continuous_motion_behaves_so() {
    let def = ShapeDef::default();
    let mut world = World::new(&WorldDef::default());
    sliding_box(&mut world);
    world_enable_sleeping(&mut world, false);
    step(&mut world, 300);
    assert_eq!(world_get_awake_body_count(&world), 1);
    world_enable_sleeping(&mut world, true);
    step(&mut world, 120);
    assert_eq!(world_get_awake_body_count(&world), 0);
    world_enable_sleeping(&mut world, false);
    assert_eq!(world_get_awake_body_count(&world), 1);

    for continuous in [true, false] {
        let mut world = world_without_gravity();
        world_enable_continuous(&mut world, continuous);
        let wall = v(0.05, 5.0, 5.0);
        add_box(&mut world, BodyType::Static, POS_ZERO, wall, &def);
        let bullet = add_body(&mut world, BodyType::Dynamic, v(-2.0, 0.0, 0.0));
        body::body_set_linear_velocity(&mut world, bullet, v(200.0, 0.0, 0.0));
        create_sphere_shape(&mut world, bullet, &def, &ball(VEC3_ZERO, 0.1));
        for _ in 0..5 {
            world.step(TICK, SUB_STEPS);
        }
        let stopped = body_get_position(&world, bullet).x < Real::ZERO;
        assert_eq!(stopped, continuous);
    }
}

#[test]
fn a_faster_body_is_held_to_the_highest_speed() {
    let mut world = world_without_gravity();
    world_set_maximum_linear_speed(&mut world, fix!(10.0));
    let def = ShapeDef::default();
    let (body, _) = add_box(&mut world, BodyType::Dynamic, POS_ZERO, half_cube(), &def);
    body::body_set_linear_velocity(&mut world, body, v(30.0, 0.0, 40.0));
    step(&mut world, 1);
    let speed = length(body_get_linear_velocity(&world, body));
    near(speed, fix!(10.0), r(0.01));
}
