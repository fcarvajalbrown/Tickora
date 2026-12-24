mod common;
#[path = "common/contact_reference.rs"]
mod contact_reference;
#[path = "common/shapes.rs"]
mod shapes;

use common::scene::{SUB_STEPS, TICK, add_box, at, step};
use common::{SEED, random_raw, to_f64};
use contact_reference::{Patch, Path, Point, Reference, raw};
use shapes::{ball, r, v};
use std::panic::{AssertUnwindSafe, catch_unwind};
use tickora_solver::bitset::BitSet;
use tickora_solver::body::{
    self, BodySim, BodyState, body_flags, body_get_angular_velocity, body_get_linear_velocity,
    body_get_mass, body_get_mass_data, body_get_position, body_get_transform, create_body,
};
use tickora_solver::constants::GRAPH_COLOR_COUNT;
use tickora_solver::contact::{Contact, ContactSpec, contact_flags};
use tickora_solver::contact_solver::{
    apply_restitution, flag_hit_events, friction_scale, prepare_contacts, push_contacts,
    rolling_scale, solve_contacts, store_impulses, warm_start_contacts,
};
use tickora_solver::core::NULL_INDEX;
use tickora_solver::fix;
use tickora_solver::hull::make_box_hull;
use tickora_solver::id::BodyId;
use tickora_solver::inverse::{
    Inverse, InverseMatrix3, inverse_mass, inverse_of_matrix, world_inverse_inertia,
};
use tickora_solver::manifold::Manifold;
use tickora_solver::math_functions::{
    Quat, VEC3_ONE, VEC3_ZERO, Vec2, Vec3, dot, inv_rotate_vector, length, make_diagonal_matrix,
    make_quat_from_axis_angle, mul_mv, mul_sv, normalize, normalize_quat,
};
use tickora_solver::mesh::create_wave_mesh;
use tickora_solver::real::Real;
use tickora_solver::shape::{create_hull_shape, create_mesh_shape, create_sphere_shape};
use tickora_solver::solver::{self, StepContext};
use tickora_solver::trig::{PI, cos, sin};
use tickora_solver::types::{BodyDef, BodyType, ShapeDef, WorldDef};
use tickora_solver::world::{World, world_get_counters, world_get_gravity};

const IMPACT_SPEED: f64 = 5.0;
const FOUR_SWEEPS: i32 = 4;
const EIGHT_STEPS: f64 = 8.0 / 65536.0;
const COEFFICIENTS: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

fn bouncing_world(gravity: f64, sweeps: i32) -> World {
    World::new(&WorldDef {
        gravity: v(0.0, gravity, 0.0),
        enable_sleep: false,
        restitution_iterations: sweeps,
        ..WorldDef::default()
    })
}

fn default_world(gravity: f64) -> World {
    bouncing_world(gravity, WorldDef::default().restitution_iterations)
}

fn surface(friction: f64, restitution: f64) -> ShapeDef {
    let mut shape = ShapeDef {
        density: fix!(1.0),
        ..ShapeDef::default()
    };
    shape.base_material.friction = r(friction);
    shape.base_material.restitution = r(restitution);
    shape
}

fn add_ground(world: &mut World, friction: f64, restitution: f64) {
    let below = at(fix!(0.0), -fix!(1.0), fix!(0.0));
    let shape = surface(friction, restitution);
    add_box(world, BodyType::Static, below, v(40.0, 1.0, 40.0), &shape);
}

fn add_ball(world: &mut World, place: Vec3, velocity: Vec3, shape: &ShapeDef) -> BodyId {
    let body = create_body(
        world,
        &BodyDef {
            type_: BodyType::Dynamic,
            position: at(place.x, place.y, place.z),
            linear_velocity: velocity,
            ..BodyDef::default()
        },
    );
    create_sphere_shape(world, body, shape, &ball(VEC3_ZERO, 0.5));
    body
}

fn up_speed(world: &World, body: BodyId) -> Real {
    body_get_linear_velocity(world, body).y
}

fn spin(world: &World, body: BodyId) -> f64 {
    to_f64(length(body_get_angular_velocity(world, body)))
}

fn height(world: &World, body: BodyId) -> f64 {
    to_f64(body_get_position(world, body).y)
}

fn half_tick_fall() -> Real {
    fix!(2.5) * TICK
}

#[test]
fn balls_meeting_head_on_part_at_the_coefficient_and_keep_momentum() {
    for (density, tolerance) in [(1.0, 0.02), (10.0, 0.02), (100.0, 0.02)] {
        for restitution in COEFFICIENTS {
            let mut world = default_world(0.0);
            let light = surface(0.0, restitution);
            let heavy = ShapeDef {
                density: r(density),
                ..light.clone()
            };
            let a = add_ball(&mut world, v(-1.0, 0.0, 0.0), v(2.5, 0.0, 0.0), &light);
            let b = add_ball(&mut world, v(1.0, 0.0, 0.0), v(-2.5, 0.0, 0.0), &heavy);
            let mass_a = to_f64(body_get_mass(&world, a));
            let mass_b = to_f64(body_get_mass(&world, b));
            step(&mut world, 120);
            let speed_a = to_f64(body_get_linear_velocity(&world, a).x);
            let speed_b = to_f64(body_get_linear_velocity(&world, b).x);
            let measured = (speed_b - speed_a) / IMPACT_SPEED;
            assert!(
                (measured - restitution).abs() <= tolerance,
                "density {density}, wanted {restitution}, got {measured}"
            );
            let before = 2.5 * (mass_a - mass_b);
            let drift = (mass_a * speed_a + mass_b * speed_b - before) / (mass_a + mass_b);
            assert!(drift.abs() <= EIGHT_STEPS, "momentum drift {drift}");
        }
    }
}

#[test]
fn the_moment_of_impact_within_a_tick_does_not_change_the_bounce() {
    for restitution in [0.25, 0.5, 0.9] {
        let ratios: Vec<f64> = (0..16)
            .map(|phase| {
                let mut world = default_world(0.0);
                add_ground(&mut world, 0.0, 0.0);
                let gap = Real::from_int(phase) * (fix!(5.0) * TICK) / fix!(16.0);
                let place = Vec3::new(fix!(0.0), fix!(0.5) + gap, fix!(0.0));
                let shape = surface(0.0, restitution);
                let ball = add_ball(&mut world, place, v(0.0, -IMPACT_SPEED, 0.0), &shape);
                step(&mut world, 60);
                to_f64(up_speed(&world, ball)) / IMPACT_SPEED
            })
            .collect();
        let low = ratios.iter().copied().fold(f64::MAX, f64::min);
        let high = ratios.iter().copied().fold(f64::MIN, f64::max);
        let mean = ratios.iter().sum::<f64>() / 16.0;
        assert!(high - low <= 0.05, "{restitution}: {low} to {high}");
        assert!((mean - restitution).abs() <= 0.05, "{restitution}: {mean}");
    }
}

#[test]
fn a_ball_bounces_off_a_column_of_resting_balls() {
    for propagate in [false, true] {
        for restitution in [0.5, 0.9] {
            for supports in 0..=3 {
                let mut world = World::new(&WorldDef {
                    gravity: VEC3_ZERO,
                    enable_sleep: false,
                    enable_restitution_propagation: propagate,
                    restitution_iterations: FOUR_SWEEPS,
                    ..WorldDef::default()
                });
                add_ground(&mut world, 0.0, 0.0);
                for i in 0..supports {
                    let place = v(0.0, 0.5 + i as f64, 0.0);
                    add_ball(&mut world, place, VEC3_ZERO, &surface(0.0, 0.0));
                }
                let mut place = v(0.0, 0.5 + supports as f64, 0.0);
                place.y += half_tick_fall();
                let shape = surface(0.0, restitution);
                let ball = add_ball(&mut world, place, v(0.0, -IMPACT_SPEED, 0.0), &shape);
                step(&mut world, 60);
                let ratio = to_f64(up_speed(&world, ball)) / IMPACT_SPEED;
                let least = if propagate { 0.75 } else { 0.5 } * restitution;
                assert!(
                    (least..=restitution + 0.01).contains(&ratio),
                    "{supports} supports, propagation {propagate}, {restitution}: {ratio}"
                );
            }
        }
    }
}

fn add_flat_box(world: &mut World, restitution: f64, spin: f64) -> BodyId {
    let body = create_body(
        world,
        &BodyDef {
            type_: BodyType::Dynamic,
            position: at(fix!(0.0), fix!(0.25) + half_tick_fall(), fix!(0.0)),
            linear_velocity: v(0.0, -IMPACT_SPEED, 0.0),
            angular_velocity: v(0.0, 0.0, spin),
            ..BodyDef::default()
        },
    );
    let hull = make_box_hull(fix!(1.0), fix!(0.25), fix!(1.0));
    create_hull_shape(world, body, &surface(0.0, restitution), &hull.base);
    body
}

#[test]
fn a_box_landing_flat_bounces_without_spinning() {
    for restitution in [0.5, 0.9] {
        let mut world = bouncing_world(0.0, FOUR_SWEEPS);
        add_ground(&mut world, 0.0, 0.0);
        let body = add_flat_box(&mut world, restitution, 0.0);
        step(&mut world, 60);
        let ratio = to_f64(up_speed(&world, body)) / IMPACT_SPEED;
        assert!((ratio - restitution).abs() <= 0.01, "{ratio}");
        assert!(spin(&world, body) <= 0.03, "{}", spin(&world, body));
    }
}

#[test]
fn an_elastic_box_leaves_with_its_spin_reversed() {
    for spin in [0.0, 0.5, 1.0, 2.0] {
        let mut world = bouncing_world(0.0, FOUR_SWEEPS);
        add_ground(&mut world, 0.0, 0.0);
        let body = add_flat_box(&mut world, 1.0, spin);
        step(&mut world, 60);
        let rise = to_f64(up_speed(&world, body));
        let turn = to_f64(body_get_angular_velocity(&world, body).z);
        assert!((4.95..=5.05).contains(&rise), "spin {spin}: rises {rise}");
        assert!((turn + spin).abs() <= 0.05, "spin {spin}: turns {turn}");
    }
}

fn apexes(world: &mut World, body: BodyId, ticks: i32, wanted: usize) -> Vec<f64> {
    let mut found = Vec::new();
    let mut before = Real::ZERO;
    for _ in 0..ticks {
        if found.len() == wanted {
            break;
        }
        step(world, 1);
        let speed = up_speed(world, body);
        if before > Real::ZERO && speed <= Real::ZERO {
            found.push(height(world, body));
        }
        before = speed;
    }
    found
}

#[test]
fn an_elastic_ball_keeps_its_height_and_never_gains_any() {
    for drop in [40.0, 20.0, 10.0] {
        let mut world = default_world(-10.0);
        add_ground(&mut world, 0.0, 0.0);
        let shape = surface(0.0, 1.0);
        let ball = add_ball(&mut world, v(0.0, drop, 0.0), VEC3_ZERO, &shape);
        let apexes = apexes(&mut world, ball, 4000, 6);
        assert_eq!(apexes.len(), 6);
        let highest = apexes.iter().copied().fold(f64::MIN, f64::max);
        assert!(highest <= 1.001 * apexes[0], "{apexes:?}");
        assert!(apexes[0] <= 1.001 * drop, "{apexes:?}");
        assert!(apexes[5] >= 0.8 * apexes[0], "{apexes:?}");
    }
}

#[test]
fn an_elastic_box_dropped_flat_keeps_its_height() {
    let mut world = bouncing_world(-10.0, FOUR_SWEEPS);
    add_ground(&mut world, 0.0, 0.0);
    let body = create_body(
        &mut world,
        &BodyDef {
            type_: BodyType::Dynamic,
            position: at(fix!(0.0), fix!(10.0), fix!(0.0)),
            safety_factor: fix!(0.01),
            ..BodyDef::default()
        },
    );
    let hull = make_box_hull(fix!(0.5), fix!(0.5), fix!(0.5));
    create_hull_shape(&mut world, body, &surface(0.0, 1.0), &hull.base);
    let mut ticks = 0;
    while up_speed(&world, body) <= Real::ZERO {
        step(&mut world, 1);
        ticks += 1;
        assert!(ticks < 1200);
    }
    assert!(spin(&world, body) <= 0.01, "{}", spin(&world, body));
    let apexes = apexes(&mut world, body, 1200 - ticks, 4);
    assert_eq!(apexes.len(), 4);
    assert!(
        apexes.iter().all(|apex| (9.5..=10.01).contains(apex)),
        "{apexes:?}"
    );
}

#[test]
fn only_impacts_faster_than_the_threshold_bounce() {
    let threshold = WorldDef::default().restitution_threshold;
    for scale in [0.5, 0.9, 1.5, 4.0] {
        let speed = r(scale) * threshold;
        let mut world = default_world(0.0);
        add_ground(&mut world, 0.0, 0.0);
        let start = fix!(0.5) * speed + fix!(0.5) * TICK;
        let place = Vec3::new(fix!(0.0), start, fix!(0.0));
        let velocity = Vec3::new(fix!(0.0), -speed, fix!(0.0));
        let ball = add_ball(&mut world, place, velocity, &surface(0.0, 1.0));
        step(&mut world, 60);
        let ratio = to_f64(up_speed(&world, ball) / speed);
        if scale < 1.0 {
            assert!(ratio <= 0.05, "{scale}: {ratio}");
        } else {
            assert!(ratio >= 0.9, "{scale}: {ratio}");
        }
    }
}

#[test]
fn a_bouncy_stack_stays_at_rest() {
    let mut world = default_world(-10.0);
    add_ground(&mut world, 0.0, 0.9);
    let bodies: Vec<BodyId> = (0..10)
        .map(|i| {
            let position = at(fix!(0.0), fix!(0.5) + Real::from_int(i), fix!(0.0));
            let shape = surface(0.6, 0.9);
            add_box(
                &mut world,
                BodyType::Dynamic,
                position,
                v(0.5, 0.5, 0.5),
                &shape,
            )
            .0
        })
        .collect();
    step(&mut world, 240);
    let settled = height(&world, bodies[9]);
    let mut drift: f64 = 0.0;
    let mut peak: f64 = 0.0;
    for _ in 0..300 {
        step(&mut world, 1);
        drift = drift.max((height(&world, bodies[9]) - settled).abs());
        for &body in &bodies {
            peak = peak.max(to_f64(length(body_get_linear_velocity(&world, body))));
        }
    }
    assert!(drift < 0.01, "drift {drift}");
    assert!(peak < 0.05, "speed {peak}");
}

fn first_touch_speed(enable_hit_events: bool) -> Real {
    let mut world = default_world(0.0);
    add_ground(&mut world, 0.0, 0.0);
    let shape = ShapeDef {
        enable_hit_events,
        ..surface(0.0, 0.0)
    };
    let ball = add_ball(&mut world, v(0.0, 0.6, 0.0), VEC3_ZERO, &shape);
    for _ in 0..20 {
        body::body_set_linear_velocity(&mut world, ball, v(0.0, -IMPACT_SPEED, 0.0));
        step(&mut world, 1);
        for contact in body::body_get_contact_data(&world, ball, 1) {
            if let Some(manifold) = contact.manifolds.first() {
                return manifold.points[0].normal_velocity;
            }
        }
    }
    panic!("the ball never touched the ground");
}

#[test]
fn the_speed_of_a_touch_is_published_only_with_hit_events() {
    assert_eq!(first_touch_speed(false), Real::ZERO);
    assert!(first_touch_speed(true) <= -fix!(4.0));
}

fn energy(world: &World, body: BodyId) -> f64 {
    let mass_data = body_get_mass_data(world, body);
    let velocity = body_get_linear_velocity(world, body);
    let gravity = mul_sv(
        body::body_get_gravity_scale(world, body),
        world_get_gravity(world),
    );
    let turn = inv_rotate_vector(
        body_get_transform(world, body).q,
        body_get_angular_velocity(world, body),
    );
    let mass = to_f64(mass_data.mass);
    let center = body::body_get_world_center(world, body);
    let center = Vec3::new(center.x, center.y, center.z);
    let sub_tick = to_f64(TICK) / SUB_STEPS as f64;
    0.5 * mass * to_f64(dot(velocity, velocity))
        + 0.5 * to_f64(dot(turn, mul_mv(mass_data.inertia, turn)))
        - mass * to_f64(dot(gravity, center))
        + 0.5 * sub_tick * mass * to_f64(dot(velocity, gravity))
}

struct Overshoot {
    first_apex: f64,
    first_energy: f64,
    peak_energy: f64,
    speed_ratio: f64,
    bounces: i32,
}

fn measure_overshoot(safety_factor: Real) -> Overshoot {
    let mut world = bouncing_world(-10.0, FOUR_SWEEPS);
    let below = at(fix!(0.0), -fix!(0.25), fix!(0.0));
    let floor = ShapeDef::default();
    add_box(
        &mut world,
        BodyType::Static,
        below,
        v(0.375, 0.25, 0.375),
        &floor,
    );
    let body = create_body(
        &mut world,
        &BodyDef {
            type_: BodyType::Dynamic,
            position: at(fix!(0.0), fix!(10.0), fix!(0.0)),
            safety_factor,
            ..BodyDef::default()
        },
    );
    let mut shape = ShapeDef::default();
    shape.base_material.restitution = fix!(1.0);
    let hull = make_box_hull(fix!(0.5), fix!(0.5), fix!(0.5));
    create_hull_shape(&mut world, body, &shape, &hull.base);

    let start = energy(&world, body);
    let mut result = Overshoot {
        first_apex: 0.0,
        first_energy: 0.0,
        peak_energy: 0.0,
        speed_ratio: 0.0,
        bounces: 0,
    };
    let mut previous = Real::ZERO;
    for _ in 0..600 {
        if result.bounces == 2 {
            break;
        }
        let before = up_speed(&world, body);
        step(&mut world, 1);
        let speed = up_speed(&world, body);
        if result.speed_ratio == 0.0 {
            if before >= Real::ZERO || speed <= Real::ZERO {
                continue;
            }
            result.speed_ratio = to_f64(speed) / -to_f64(before);
        }
        let ratio = energy(&world, body) / start;
        result.peak_energy = result.peak_energy.max(ratio);
        if previous > Real::ZERO && speed <= Real::ZERO {
            if result.bounces == 0 {
                result.first_apex = height(&world, body);
                result.first_energy = ratio;
            }
            result.bounces += 1;
        }
        previous = speed;
    }
    result
}

#[test]
fn a_box_on_a_small_floor_does_not_overshoot() {
    let discrete = measure_overshoot(BodyDef::default().safety_factor);
    assert!(discrete.speed_ratio <= 1.0 + EIGHT_STEPS);
    assert!(discrete.first_apex <= 10.15, "{}", discrete.first_apex);
    assert!(discrete.first_energy <= 1.02, "{}", discrete.first_energy);
    assert_eq!(discrete.bounces, 2);

    let continuous = measure_overshoot(fix!(0.1));
    assert!(continuous.speed_ratio <= 1.0 + EIGHT_STEPS);
    assert!(continuous.first_apex <= 10.0, "{}", continuous.first_apex);
    assert!(
        continuous.peak_energy <= 1.001,
        "{}",
        continuous.peak_energy
    );
    assert!(continuous.bounces >= 1);
}

struct EnergyScene {
    name: &'static str,
    safety_factor: f64,
    friction: f64,
    angle: f64,
    spin: f64,
    height: f64,
    velocity: f64,
    half_width: f64,
    half_height: f64,
    is_bullet: bool,
    on_a_box: bool,
    ticks: i32,
}

const fn scene(name: &'static str, start: [f64; 8], stack: [bool; 2], ticks: i32) -> EnergyScene {
    EnergyScene {
        name,
        safety_factor: start[0],
        friction: start[1],
        angle: start[2],
        spin: start[3],
        height: start[4],
        velocity: start[5],
        half_width: start[6],
        half_height: start[7],
        is_bullet: stack[0],
        on_a_box: stack[1],
        ticks,
    }
}

const ALONE: [bool; 2] = [false, false];

const ENERGY_SCENES: [EnergyScene; 13] = [
    scene(
        "spinning edge",
        [0.01, 0.6, -1.43, 7.9, 0.7, -1.9, 0.5, 0.5],
        ALONE,
        300,
    ),
    scene(
        "spinning edge fast",
        [0.01, 0.6, -0.8, 12.0, 3.0, -8.0, 0.5, 0.5],
        ALONE,
        300,
    ),
    scene(
        "tumble",
        [0.01, 0.6, -0.3, 3.0, 8.0, 0.0, 0.5, 0.5],
        ALONE,
        600,
    ),
    scene(
        "tumble discrete",
        [0.5, 0.6, -0.3, 3.0, 8.0, 0.0, 0.5, 0.5],
        ALONE,
        600,
    ),
    scene(
        "flat with spin",
        [0.01, 0.6, 0.0, 2.0, 2.0, -5.0, 0.5, 0.5],
        ALONE,
        300,
    ),
    scene(
        "flat frictionless",
        [0.01, 0.0, 0.0, 0.0, 10.0, 0.0, 0.5, 0.5],
        ALONE,
        1200,
    ),
    scene(
        "edge",
        [0.01, 0.6, -0.2, 0.0, 5.0, 0.0, 0.5, 0.5],
        ALONE,
        600,
    ),
    scene(
        "two box",
        [0.02, 0.6, 0.0, 0.0, 4.0, 0.0, 0.5, 0.5],
        [true, true],
        1500,
    ),
    scene(
        "two box discrete",
        [0.5, 0.6, 0.0, 0.0, 4.0, 0.0, 0.5, 0.5],
        [false, true],
        1500,
    ),
    scene(
        "tall flat frictionless",
        [0.01, 0.0, 0.0, 0.0, 10.0, 0.0, 0.5, 1.0],
        ALONE,
        1200,
    ),
    scene(
        "tall flat friction",
        [0.01, 0.6, 0.0, 0.0, 10.0, 0.0, 0.5, 1.0],
        ALONE,
        1200,
    ),
    scene(
        "narrow flat frictionless",
        [0.01, 0.0, 0.0, 0.0, 10.0, 0.0, 0.25, 1.0],
        ALONE,
        1200,
    ),
    scene(
        "narrow flat friction",
        [0.01, 0.6, 0.0, 0.0, 10.0, 0.0, 0.25, 1.0],
        ALONE,
        1200,
    ),
];

struct EnergyRun {
    world: World,
    bodies: Vec<BodyId>,
    start: f64,
}

impl EnergyRun {
    fn new(scene: &EnergyScene, restitution: f64, sweeps: i32) -> EnergyRun {
        let mut world = bouncing_world(-10.0, sweeps);
        add_ground(&mut world, scene.friction, 0.0);
        let shape = surface(scene.friction, restitution);
        let half = v(scene.half_width, scene.half_height, scene.half_width);
        let hull = make_box_hull(half.x, half.y, half.z);
        let mut bodies = Vec::new();
        let mut add = |def: &BodyDef| {
            let body = create_body(&mut world, def);
            create_hull_shape(&mut world, body, &shape, &hull.base);
            bodies.push(body);
        };
        if scene.on_a_box {
            add(&BodyDef {
                type_: BodyType::Dynamic,
                position: at(fix!(0.0), half.y, fix!(0.0)),
                safety_factor: r(scene.safety_factor),
                ..BodyDef::default()
            });
        }
        add(&BodyDef {
            type_: BodyType::Dynamic,
            position: at(fix!(0.0), r(scene.height), fix!(0.0)),
            rotation: make_quat_from_axis_angle(v(0.0, 0.0, 1.0), r(scene.angle)),
            linear_velocity: v(0.0, scene.velocity, 0.0),
            angular_velocity: v(0.0, 0.0, scene.spin),
            safety_factor: r(scene.safety_factor),
            is_bullet: scene.is_bullet,
            ..BodyDef::default()
        });
        let mut run = EnergyRun {
            world,
            bodies,
            start: 1.0,
        };
        run.start = run.energy_ratio();
        run
    }

    fn energy_ratio(&self) -> f64 {
        let energies = self.bodies.iter().map(|&body| energy(&self.world, body));
        energies.sum::<f64>() / self.start
    }

    fn peak(mut self, ticks: i32) -> f64 {
        let mut peak: f64 = 1.0;
        for _ in 0..ticks {
            step(&mut self.world, 1);
            peak = peak.max(self.energy_ratio());
        }
        peak
    }
}

#[test]
fn elastic_boxes_gain_no_energy() {
    let mut failures = Vec::new();
    for scene in &ENERGY_SCENES {
        let peak = EnergyRun::new(scene, 1.0, FOUR_SWEEPS).peak(scene.ticks);
        let limit = if scene.safety_factor < 0.1 {
            0.005
        } else {
            0.02
        };
        if peak > 1.0 + limit {
            failures.push((scene.name, peak));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn boxes_without_restitution_gain_no_more_energy_than_the_stored_results() {
    let stored = [
        1.01079, 1.00232, 1.00198, 1.00000, 1.00001, 1.00972, 1.02509, 1.01935, 1.00000, 1.01412,
        1.01412, 1.01412, 1.01412,
    ];
    let mut failures = Vec::new();
    for (scene, stored) in ENERGY_SCENES.iter().zip(stored) {
        let peak = EnergyRun::new(scene, 0.0, FOUR_SWEEPS).peak(scene.ticks);
        if peak > stored + EIGHT_STEPS {
            failures.push((scene.name, peak, stored));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

const ELASTIC_BASELINE: [(usize, f64); 5] = [
    (5, 2.05140),
    (9, 1.97161),
    (10, 1.40277),
    (11, 1.32737),
    (12, 1.40940),
];

#[test]
fn elastic_boxes_beat_the_stored_results_of_the_old_method() {
    for (index, baseline) in ELASTIC_BASELINE {
        let scene = &ENERGY_SCENES[index];
        let four_sweeps = EnergyRun::new(scene, 1.0, FOUR_SWEEPS).peak(scene.ticks);
        assert!(
            four_sweeps < baseline - 0.01,
            "{}: {four_sweeps}",
            scene.name
        );
        let default_sweeps = WorldDef::default().restitution_iterations;
        let usual = EnergyRun::new(scene, 1.0, default_sweeps).peak(scene.ticks);
        assert!(usual <= baseline + EIGHT_STEPS, "{}: {usual}", scene.name);
    }
}

#[test]
fn a_spinning_narrow_box_bounces_with_its_current_inertia() {
    let sweeps = WorldDef::default().restitution_iterations;
    let mut run = EnergyRun::new(&ENERGY_SCENES[11], 1.0, sweeps);
    step(&mut run.world, 257);
    let before = run.energy_ratio();
    let turning = spin(&run.world, run.bodies[0]);
    step(&mut run.world, 1);
    let after = run.energy_ratio();
    assert!(turning >= 10.0, "turning at {turning}");
    assert!(after <= before + 0.10, "{before} to {after}");
}

#[derive(Default)]
struct DropImpulse {
    worst_error: f64,
    approach_speed: f64,
    bounce_impulse: f64,
    contact_ticks: i32,
    sweep_ticks: i32,
    sweep_impulse_ticks: i32,
}

fn measure_drop_impulse(restitution: f64, drop: f64) -> DropImpulse {
    let mut world = default_world(-10.0);
    add_ground(&mut world, 0.0, 0.0);
    let shape = surface(0.0, restitution);
    let ball = add_ball(&mut world, v(0.0, 0.5 + drop, 0.0), VEC3_ZERO, &shape);
    let mass = to_f64(body_get_mass(&world, ball));
    let mut result = DropImpulse::default();
    let mut touched = false;
    let mut bouncing = false;
    for _ in 0..240 {
        let before = to_f64(up_speed(&world, ball));
        step(&mut world, 1);
        let after = to_f64(up_speed(&world, ball));
        let contacts = body::body_get_contact_data(&world, ball, 4);
        let measured: f64 = contacts
            .iter()
            .flat_map(|contact| &contact.manifolds)
            .flat_map(|manifold| &manifold.points[..manifold.point_count as usize])
            .map(|point| to_f64(point.total_normal_impulse))
            .sum();
        let sim = body::get_body_sim(&world, body::get_body_full_id(&world, ball));
        if (sim.flags & body_flags::HAD_TIME_OF_IMPACT) != 0 {
            result.sweep_ticks += 1;
            result.sweep_impulse_ticks += (measured != 0.0) as i32;
            continue;
        }
        let expected = mass * (after - before) + mass * 10.0 * to_f64(TICK);
        result.worst_error = result.worst_error.max((measured - expected).abs());
        if contacts.is_empty() {
            bouncing = false;
            continue;
        }
        if !touched {
            touched = true;
            bouncing = true;
            result.approach_speed = -before;
        }
        if bouncing {
            result.bounce_impulse += measured;
            result.contact_ticks += 1;
        }
    }
    result
}

#[test]
fn the_stored_impulse_is_the_change_of_momentum() {
    let mut world = default_world(-10.0);
    let place = v(0.0, 0.5, 0.0);
    let ball = add_ball(&mut world, place, VEC3_ZERO, &surface(0.0, 0.0));
    let mass = to_f64(body_get_mass(&world, ball));
    let safety_factor = to_f64(body::body_get_safety_factor(&world, ball));
    let fast = safety_factor * to_f64(body::body_get_min_extent(&world, ball)) / to_f64(TICK);
    let weight = mass * 10.0 * to_f64(TICK);
    for drop in [1.0, 5.0, 20.0, 45.0] {
        let impact = f64::sqrt(20.0 * drop);
        let tolerance = EIGHT_STEPS * mass * (10.0 + impact);
        for restitution in COEFFICIENTS {
            let run = measure_drop_impulse(restitution, drop);
            let name = format!("drop {drop}, restitution {restitution}");
            assert!(run.worst_error <= tolerance, "{name}: {}", run.worst_error);
            assert!(run.contact_ticks > 0, "{name}");
            assert_eq!(run.sweep_impulse_ticks, 0, "{name}");
            assert_eq!(run.sweep_ticks > 0, impact > fast, "{name}");
            let reversal = (1.0 + restitution) * mass * run.approach_speed;
            let ticks = run.contact_ticks as f64;
            let least = reversal - weight - ticks * tolerance;
            let most = reversal + (weight + tolerance) * ticks;
            assert!(
                (least..=most).contains(&run.bounce_impulse),
                "{name}: {} is not in {least} to {most}",
                run.bounce_impulse
            );
        }
    }
}

fn slide_a_heavy_box(on_a_mesh: bool) {
    let mut world = World::new(&WorldDef::default());
    let mut ground = ShapeDef::default();
    ground.base_material.friction = fix!(3.0);
    if on_a_mesh {
        let body = create_body(&mut world, &BodyDef::default());
        let zero = Real::ZERO;
        let mesh = create_wave_mesh(20, 20, fix!(4.0), zero, zero, zero).unwrap();
        create_mesh_shape(&mut world, body, &ground, &mesh, VEC3_ONE);
    } else {
        let below = at(fix!(0.0), -fix!(1.0), fix!(0.0));
        add_box(
            &mut world,
            BodyType::Static,
            below,
            v(100.0, 1.0, 100.0),
            &ground,
        );
    }

    let velocity = v(3.0, -70.0, 1.0);
    let body = create_body(
        &mut world,
        &BodyDef {
            type_: BodyType::Dynamic,
            position: at(fix!(0.0), fix!(0.51), fix!(0.0)),
            linear_velocity: velocity,
            ..BodyDef::default()
        },
    );
    let mut shape = ShapeDef {
        density: fix!(65536.0),
        ..ShapeDef::default()
    };
    shape.base_material.friction = fix!(3.0);
    shape.base_material.rolling_resistance = fix!(1.0);
    let hull = make_box_hull(fix!(0.5), fix!(0.5), fix!(0.5));
    create_hull_shape(&mut world, body, &shape, &hull.base);

    let mut fastest = length(velocity);
    for _ in 0..120 {
        step(&mut world, 1);
        fastest = fastest.max(length(body_get_linear_velocity(&world, body)));
    }
    assert!(fastest <= length(velocity) + fix!(1.0));
    assert!(length(body_get_linear_velocity(&world, body)) < fix!(1.0));
    assert!(spin(&world, body) < 1.0);
    assert!((-1.0..5.0).contains(&height(&world, body)));
}

#[test]
fn friction_past_the_range_of_a_square_only_slows_a_box_on_a_hull() {
    slide_a_heavy_box(false);
}

#[test]
fn friction_past_the_range_of_a_square_only_slows_a_box_on_a_mesh() {
    slide_a_heavy_box(true);
}

fn overflow_pile() -> World {
    let mut world = World::new(&WorldDef::default());
    let below = at(fix!(0.0), -fix!(1.0), fix!(0.0));
    let plain = ShapeDef::default();
    add_box(
        &mut world,
        BodyType::Static,
        below,
        v(20.0, 1.0, 20.0),
        &plain,
    );
    let heavy = ShapeDef {
        density: fix!(50.0),
        ..ShapeDef::default()
    };
    let middle = at(fix!(0.0), fix!(2.5), fix!(0.0));
    add_box(
        &mut world,
        BodyType::Dynamic,
        middle,
        v(0.5, 2.5, 0.5),
        &heavy,
    );

    let half = fix!(0.2);
    let radius = fix!(0.5) + half - fix!(0.03);
    let fifth = |angle: Real| Real::from_raw(angle.raw() / 5);
    for ring in 0..5 {
        let up = half + fix!(0.05) + fix!(0.5) * Real::from_int(ring);
        let offset = if ring % 2 == 1 { fifth(PI) } else { Real::ZERO };
        for slot in 0..5 {
            let angle = offset + fifth(fix!(2.0) * PI * Real::from_int(slot));
            let place = at(radius * cos(angle), up, radius * sin(angle));
            let size = Vec3::new(half, half, half);
            add_box(&mut world, BodyType::Dynamic, place, size, &plain);
        }
    }
    world
}

#[test]
fn a_hub_with_too_many_neighbours_uses_the_overflow_color() {
    let mut world = overflow_pile();
    step(&mut world, 10);
    let overflow = GRAPH_COLOR_COUNT as usize - 1;
    assert!(world_get_counters(&world).color_counts[overflow] > 0);
    world.validate_solver_sets();
}

const SPEED_LIMIT: f64 = 10.0;

struct Random(u64);

impl Random {
    fn real(&mut self, low: f64, high: f64) -> Real {
        Real::from_raw(random_raw(&mut self.0, r(low).raw(), r(high).raw()))
    }

    fn vector(&mut self, size: f64) -> Vec3 {
        Vec3::new(
            self.real(-size, size),
            self.real(-size, size),
            self.real(-size, size),
        )
    }

    fn one_in(&mut self, count: i64) -> bool {
        random_raw(&mut self.0, 0, count - 1) == 0
    }

    fn body(&mut self) -> BodySim {
        let mass = self.real(0.1, 100.0);
        let size = self.real(0.05, 1.0);
        let turning = (mass * size * size).max(Real::EPSILON);
        let inertia = Vec3::new(
            turning * self.real(0.5, 2.0) + Real::EPSILON,
            turning * self.real(0.5, 2.0) + Real::EPSILON,
            turning * self.real(0.5, 2.0) + Real::EPSILON,
        );
        let local = inverse_of_matrix(make_diagonal_matrix(inertia.x, inertia.y, inertia.z));
        let rotation = normalize_quat(Quat::new(self.vector(1.0), self.real(0.1, 1.0)));
        let mut world = world_inverse_inertia(rotation, local);
        world.cx.y += Inverse::from_raw(random_raw(&mut self.0, -900_000, 900_000));
        world.cx.z += Inverse::from_raw(random_raw(&mut self.0, -900_000, 900_000));
        world.cy.z += Inverse::from_raw(random_raw(&mut self.0, -900_000, 900_000));
        let mut sim = BodySim {
            inv_mass: inverse_mass(mass),
            inv_inertia_local: local,
            inv_inertia_world: world,
            ..BodySim::default()
        };
        sim.transform.q = rotation;
        sim
    }

    fn state(&mut self) -> BodyState {
        BodyState {
            linear_velocity: self.vector(SPEED_LIMIT),
            angular_velocity: self.vector(SPEED_LIMIT),
            flags: body_flags::DYNAMIC_FLAG,
            ..BodyState::default()
        }
    }

    fn movement(&mut self, state: &mut BodyState) {
        state.delta_position = self.vector(0.02);
        state.delta_rotation = normalize_quat(Quat::new(self.vector(0.1), fix!(1.0)));
    }

    fn manifold(&mut self) -> Manifold {
        let mut manifold = Manifold {
            normal: normalize(self.vector(1.0)),
            twist_impulse: self.real(-1.0, 1.0),
            friction_impulse: self.vector(1.0),
            rolling_impulse: self.vector(0.1),
            point_count: random_raw(&mut self.0, 1, 4) as i32,
            ..Manifold::default()
        };
        for point in &mut manifold.points[..manifold.point_count as usize] {
            point.anchor_a = self.vector(1.0);
            point.anchor_b = self.vector(1.0);
            point.separation = self.real(-0.02, 0.05);
            point.normal_impulse = self.real(0.0, 5.0);
        }
        manifold
    }
}

fn step_context() -> StepContext {
    let h = TICK / fix!(4.0);
    StepContext {
        dt: TICK,
        h,
        inv_h: fix!(1.0) / h,
        sub_step_count: SUB_STEPS,
        contact_softness: solver::make_soft(fix!(30.0), fix!(10.0), h),
        static_softness: solver::make_soft(fix!(60.0), fix!(5.0), h),
        contact_speed: fix!(3.0),
        enable_warm_starting: true,
        ..StepContext::default()
    }
}

struct Scene {
    contacts: Vec<Contact>,
    specs: Vec<ContactSpec>,
    sims: Vec<BodySim>,
    states: Vec<BodyState>,
}

impl Scene {
    fn random(random: &mut Random, kind: Kind) -> Scene {
        let mut scene = Scene {
            contacts: Vec::new(),
            specs: Vec::new(),
            sims: Vec::new(),
            states: Vec::new(),
        };
        let some_roll = random.one_in(2);
        for contact_id in 0..6 {
            let first = scene.sims.len() as i32;
            for _ in 0..2 {
                scene.sims.push(random.body());
                scene.states.push(random.state());
            }
            let on_the_ground = random.one_in(4);
            let manifold_count = if kind == Kind::Convex {
                1
            } else {
                random_raw(&mut random.0, 1, 3)
            };
            let rolls = some_roll && random.one_in(2);
            scene.contacts.push(Contact {
                contact_id,
                color_index: if kind == Kind::Overflow {
                    GRAPH_COLOR_COUNT - 1
                } else {
                    0
                },
                encoded_body_sim_a: if on_the_ground { NULL_INDEX } else { first },
                encoded_body_sim_b: first + 1,
                flags: if kind == Kind::Mesh {
                    contact_flags::SIM_MESH_CONTACT
                } else {
                    0
                } | if on_the_ground {
                    contact_flags::STATIC_FLAG
                } else {
                    0
                } | contact_flags::SIM_ENABLE_HIT_EVENT,
                manifolds: (0..manifold_count).map(|_| random.manifold()).collect(),
                friction: random.real(0.0, 1.0),
                restitution: if random.one_in(3) {
                    fix!(0.0)
                } else {
                    random.real(0.0, 1.0)
                },
                rolling_resistance: if rolls {
                    random.real(0.001, 0.2)
                } else {
                    fix!(0.0)
                },
                tangent_velocity: random.vector(1.0),
                ..Contact::default()
            });
            scene.specs.push(ContactSpec {
                contact_id,
                manifold_start: 0,
                manifold_count: manifold_count as u16,
            });
        }
        scene
    }

    fn pair<T: Copy>(&self, contact: &Contact, bodies: &[T], still: T) -> [T; 2] {
        let get = |index: i32| match index {
            NULL_INDEX => still,
            index => bodies[index as usize],
        };
        [
            get(contact.encoded_body_sim_a),
            get(contact.encoded_body_sim_b),
        ]
    }

    fn sims_of(&self, contact: &Contact) -> [BodySim; 2] {
        self.pair(contact, &self.sims, BodySim::default())
    }

    fn states_of(&self, contact: &Contact) -> [BodyState; 2] {
        self.pair(contact, &self.states, BodyState::default())
    }

    fn references(&self, kind: Kind, context: &StepContext) -> Vec<Reference> {
        self.contacts
            .chunks(4)
            .flat_map(|group| {
                let group_rolls = group.iter().any(|c| c.rolling_resistance > fix!(0.0));
                group.iter().map(move |contact| (contact, group_rolls))
            })
            .map(|(contact, group_rolls)| {
                let path = if kind == Kind::Convex {
                    Path::Convex { group_rolls }
                } else {
                    Path::Mesh
                };
                let softness = if contact.encoded_body_sim_a == NULL_INDEX {
                    context.static_softness
                } else {
                    context.contact_softness
                };
                let patches = contact.manifolds.iter().map(patch_of).collect();
                let mut reference = Reference::new(path, patches, softness);
                reference.friction = contact.friction.raw();
                reference.restitution = contact.restitution.raw();
                reference.rolling_resistance = contact.rolling_resistance.raw();
                reference.tangent_velocity = raw(contact.tangent_velocity);
                reference.prepare(&self.sims_of(contact), &self.states_of(contact));
                reference
            })
            .collect()
    }

    fn assert_velocities(&self, references: &[Reference], stage: &str) {
        for (contact, reference) in self.contacts.iter().zip(references) {
            let states = self.states_of(contact);
            let wanted = reference.velocities();
            for side in 0..2 {
                if side == 0 && contact.encoded_body_sim_a == NULL_INDEX {
                    continue;
                }
                let state = states[side];
                let got = [state.linear_velocity, state.angular_velocity].map(raw);
                assert_eq!(got, wanted[side], "{stage}, contact {}", contact.contact_id);
            }
        }
    }

    fn assert_impulses(&self, references: &[Reference]) {
        for (contact, reference) in self.contacts.iter().zip(references) {
            for (index, manifold) in contact.manifolds.iter().enumerate() {
                let patch = &reference.patches[index];
                assert_eq!(manifold.twist_impulse.raw(), patch.twist);
                assert_eq!(raw(manifold.rolling_impulse), patch.rolling);
                assert_eq!(
                    raw(manifold.friction_impulse),
                    reference.stored_friction(index)
                );
                for (got, wanted) in manifold.points.iter().zip(&patch.points) {
                    assert_eq!(got.normal_impulse.raw(), wanted.normal_impulse);
                    assert_eq!(got.total_normal_impulse.raw(), wanted.total);
                    assert_eq!(got.normal_velocity.raw(), wanted.approach);
                }
            }
        }
    }
}

fn patch_of(manifold: &Manifold) -> Patch {
    let points = manifold.points[..manifold.point_count as usize]
        .iter()
        .map(|point| Point {
            r_a: raw(point.anchor_a),
            r_b: raw(point.anchor_b),
            separation: point.separation.raw(),
            normal_impulse: point.normal_impulse.raw(),
            ..Point::default()
        })
        .collect();
    Patch::new(
        raw(manifold.normal),
        points,
        raw(manifold.friction_impulse),
        manifold.twist_impulse.raw(),
        raw(manifold.rolling_impulse),
    )
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Convex,
    Mesh,
    Overflow,
}

#[test]
fn anchors_beyond_32_km_stop_debug_builds_and_are_clamped_in_release() {
    let mut scene = Scene::random(&mut Random(SEED), Kind::Convex);
    let manifold = &mut scene.contacts[0].manifolds[0];
    manifold.normal = v(1.0, 0.0, 0.0);
    manifold.points[0].anchor_a = v(40000.0, 0.0, 0.0);
    for sim in &mut scene.sims {
        sim.inv_inertia_world = InverseMatrix3::ZERO;
    }
    let prepared = catch_unwind(AssertUnwindSafe(|| {
        let mut constraints = Vec::new();
        prepare_contacts(
            &mut constraints,
            &scene.specs,
            &mut scene.contacts,
            &scene.sims,
            &scene.states,
            &step_context(),
        );
        constraints[0].constraints[0].points[0].r_a.x.raw()
    }));
    if cfg!(debug_assertions) {
        assert!(prepared.is_err());
    } else {
        assert_eq!(prepared.unwrap(), i32::MAX as i64);
    }
}

fn compare_with_the_formulas(kind: Kind) {
    let mut random = Random(SEED);
    for _ in 0..500 {
        let mut context = step_context();
        let mut scene = Scene::random(&mut random, kind);
        let mut references = scene.references(kind, &context);
        let mut constraints = Vec::new();
        prepare_contacts(
            &mut constraints,
            &scene.specs,
            &mut scene.contacts,
            &scene.sims,
            &scene.states,
            &context,
        );

        for _ in 0..2 {
            for (contact, reference) in scene.contacts.iter().zip(&mut references) {
                reference.warm_start(&scene.states_of(contact));
            }
            warm_start_contacts(&mut constraints, &mut scene.states);
            scene.assert_velocities(&references, "warm start");

            for (contact, reference) in scene.contacts.iter().zip(&mut references) {
                reference.solve(&scene.states_of(contact), &context, true);
            }
            push_contacts(&mut constraints, &mut scene.states, &context);
            scene.assert_velocities(&references, "push");

            for state in &mut scene.states {
                random.movement(state);
            }
            context.position_generation += 1;
            for (contact, reference) in scene.contacts.iter().zip(&mut references) {
                reference.solve(&scene.states_of(contact), &context, false);
            }
            solve_contacts(&mut constraints, &mut scene.states, &context);
            scene.assert_velocities(&references, "solve");
        }

        let threshold = fix!(1.0);
        for propagate in [false, true] {
            for (contact, reference) in scene.contacts.iter().zip(&mut references) {
                if propagate || contact.restitution > fix!(0.0) {
                    let sims = scene.sims_of(contact);
                    let states = scene.states_of(contact);
                    reference.restitute(&sims, &states, &context, threshold);
                }
            }
            let states = &mut scene.states;
            apply_restitution(&mut constraints, states, &context, threshold, propagate);
            scene.assert_velocities(&references, "restitution");
        }

        store_impulses(&constraints, &mut scene.contacts);
        scene.assert_impulses(&references);
    }
}

#[test]
fn convex_contacts_give_the_bits_of_the_formulas() {
    compare_with_the_formulas(Kind::Convex);
}

#[test]
fn mesh_contacts_give_the_bits_of_the_formulas() {
    compare_with_the_formulas(Kind::Mesh);
}

#[test]
fn overflow_contacts_give_the_bits_of_the_mesh_formulas() {
    compare_with_the_formulas(Kind::Overflow);
}

#[test]
fn a_cap_is_compared_exactly_when_its_square_leaves_the_range() {
    let one_million = Real::from_int(1 << 20);
    for size in [fix!(3.0), one_million, Real::from_int(1 << 27)] {
        let slide = Vec2::new(fix!(3.0) * size, fix!(4.0) * size);
        let roll = Vec3::new(fix!(2.0) * size, fix!(3.0) * size, fix!(6.0) * size);
        assert_eq!(friction_scale(slide, fix!(5.0) * size, Real::ZERO), None);
        assert_eq!(rolling_scale(roll, fix!(7.0) * size, Real::ZERO), None);
        let half = Some(fix!(0.5));
        assert_eq!(friction_scale(slide, fix!(2.5) * size, Real::ZERO), half);
        assert_eq!(rolling_scale(roll, fix!(3.5) * size, Real::ZERO), half);
    }
    let least = Vec2::new(Real::from_raw(256), Real::ZERO);
    let zero = Real::ZERO;
    assert_eq!(friction_scale(least, zero, Real::EPSILON), Some(zero));
    let rolling = |size: i64| Vec3::new(Real::from_raw(size), zero, zero);
    assert_eq!(rolling_scale(rolling(256), zero, Real::EPSILON), None);
    assert_eq!(rolling_scale(rolling(363), zero, Real::EPSILON), Some(zero));
}

#[test]
fn a_length_of_one_step_more_changes_only_the_convex_scale() {
    let slide = Vec2::new(fix!(3.0), fix!(4.0));
    let cap = fix!(2.5);
    assert_eq!(friction_scale(slide, cap, Real::ZERO), Some(fix!(0.5)));
    let shorter = friction_scale(slide, cap, Real::EPSILON).unwrap();
    assert_eq!(shorter.raw(), (cap.raw() << 16) / (fix!(5.0).raw() + 1));
}

#[test]
fn only_fast_loaded_points_flag_a_hit() {
    let contact = |flags: u32, speed: f64, impulse: f64| {
        let mut manifold = Manifold {
            point_count: 2,
            ..Manifold::default()
        };
        manifold.points[1].normal_velocity = r(speed);
        manifold.points[1].total_normal_impulse = r(impulse);
        Contact {
            contact_id: 0,
            encoded_body_sim_b: 0,
            flags,
            manifolds: vec![manifold],
            ..Contact::default()
        }
    };
    let reports = contact_flags::SIM_ENABLE_HIT_EVENT;
    for (flags, speed, impulse, is_hit) in [
        (reports, -2.0, 1.0, true),
        (reports, -1.0, 1.0, false),
        (reports, -2.0, 0.0, false),
        (0, -2.0, 1.0, false),
    ] {
        let mut contacts = vec![contact(flags, speed, impulse)];
        let specs = [ContactSpec {
            contact_id: 0,
            manifold_start: 0,
            manifold_count: 1,
        }];
        let mut constraints = Vec::new();
        prepare_contacts(
            &mut constraints,
            &specs,
            &mut contacts,
            &[Random(SEED).body()],
            &[BodyState::default()],
            &step_context(),
        );
        let mut hits = BitSet::default();
        hits.set_bit_count_and_clear(1);
        let mut has_hits = false;
        let threshold = -fix!(1.0);
        flag_hit_events(&constraints, &contacts, &mut hits, &mut has_hits, threshold);
        assert_eq!((has_hits, hits.get_bit(0)), (is_hit, is_hit));
    }
}
