mod common;

use common::scene::{SUB_STEPS, TICK, add_body, add_box, assert_near, at, step};
use common::to_f64;
use tickora_solver::body::{
    Body, BodyCastResult, BodyPlaneResult, BodySim, BodyToiResult, body_allow_fast_rotation,
    body_apply_angular_impulse, body_apply_force, body_apply_force_to_center,
    body_apply_linear_impulse, body_apply_linear_impulse_to_center, body_apply_mass_from_shapes,
    body_apply_torque, body_cast_ray, body_cast_shape, body_collide_mover, body_compute_aabb,
    body_disable, body_enable, body_enable_contact_recycling, body_enable_hit_events,
    body_enable_sleep, body_flags, body_get_angular_damping, body_get_angular_velocity,
    body_get_closest_point, body_get_contact_capacity, body_get_contact_data,
    body_get_gravity_scale, body_get_inverse_mass, body_get_inverse_mass_precise,
    body_get_joint_count, body_get_joints, body_get_linear_damping, body_get_linear_velocity,
    body_get_local_center, body_get_local_point, body_get_local_point_velocity,
    body_get_local_rotational_inertia, body_get_local_vector, body_get_mass, body_get_mass_data,
    body_get_max_extent, body_get_max_extent_origin, body_get_min_extent, body_get_motion_locks,
    body_get_name, body_get_position, body_get_rotation, body_get_safety_factor,
    body_get_shape_count, body_get_shapes, body_get_sleep_threshold, body_get_transform,
    body_get_type, body_get_user_data, body_get_world_center,
    body_get_world_inverse_rotational_inertia, body_get_world_inverse_rotational_inertia_precise,
    body_get_world_point, body_get_world_point_velocity, body_get_world_vector, body_is_awake,
    body_is_bullet, body_is_contact_recycling_enabled, body_is_enabled,
    body_is_fast_rotation_allowed, body_is_sleep_enabled, body_is_valid, body_overlap_shape,
    body_set_angular_damping, body_set_angular_velocity, body_set_awake, body_set_bullet,
    body_set_gravity_scale, body_set_linear_damping, body_set_linear_velocity, body_set_mass_data,
    body_set_motion_locks, body_set_name, body_set_safety_factor, body_set_sleep_threshold,
    body_set_target_transform, body_set_transform, body_set_type, body_set_user_data,
    body_time_of_impact_mover, create_body, destroy_body, should_bodies_collide,
};
use tickora_solver::constants::{self, GRAPH_COLOR_COUNT};
use tickora_solver::contact::contact_flags;
use tickora_solver::core::NULL_INDEX;
use tickora_solver::fix;
use tickora_solver::geometry::{Capsule, MassData, Sphere};
use tickora_solver::hull;
use tickora_solver::id::{BodyId, ShapeId};
use tickora_solver::inverse::{INVERSE_FRACTION_BITS, Inverse};
use tickora_solver::math_functions::{
    MAT3_ZERO, Matrix3, PI, POS_ZERO, Pos, QUAT_IDENTITY, Quat, VEC3_AXIS_X, VEC3_AXIS_Y,
    VEC3_AXIS_Z, VEC3_ONE, VEC3_ZERO, Vec3, WorldTransform, add, inv_mul_quat, length,
    make_diagonal_matrix, make_quat_from_axis_angle, mul_sv, normalize, rotate_vector, sub_pos,
};
use tickora_solver::real::Real;
use tickora_solver::shape::{create_hull_shape, create_sphere_shape};
use tickora_solver::solver::{Softness, make_soft};
use tickora_solver::types::{
    BodyDef, BodyType, FilterJointDef, MotionLocks, ShapeDef, SphericalJointDef, WorldDef,
    default_body_def, default_distance_joint_def, default_explosion_def, default_filter,
    default_filter_joint_def, default_motor_joint_def, default_parallel_joint_def,
    default_prismatic_joint_def, default_query_filter, default_revolute_joint_def,
    default_shape_def, default_spherical_joint_def, default_weld_joint_def, default_world_def,
};
use tickora_solver::world::{self, World};
use tickora_solver::{distance, joint, mesh, shape};

const FEW_STEPS: Real = Real::from_raw(8);
const PATIENCE: i32 = 300;

fn still_world() -> World {
    World::new(&WorldDef {
        gravity: VEC3_ZERO,
        ..WorldDef::default()
    })
}

fn world_with_gravity() -> World {
    World::new(&WorldDef::default())
}

fn principal() -> Matrix3 {
    make_diagonal_matrix(fix!(2.0), fix!(4.0), fix!(8.0))
}

fn mass_data(mass: Real, center: Vec3, inertia: Matrix3) -> MassData {
    MassData {
        mass,
        center,
        inertia,
    }
}

fn weightless_def() -> ShapeDef {
    ShapeDef {
        density: fix!(1.0),
        ..ShapeDef::default()
    }
}

fn ball(center: Vec3, radius: Real) -> Sphere {
    Sphere { center, radius }
}

fn along_x(x: Real) -> Vec3 {
    Vec3::new(x, Real::ZERO, Real::ZERO)
}

fn slot(id: BodyId) -> usize {
    (id.index1 - 1) as usize
}

fn organised(world: &World, id: BodyId) -> &Body {
    &world.bodies[slot(id)]
}

fn simulated(world: &World, id: BodyId) -> &BodySim {
    let body = organised(world, id);
    &world.solver_sets[body.set_index as usize].body_sims[body.local_index as usize]
}

fn assert_vec_near(value: Vec3, wanted: Vec3, tolerance: Real) {
    assert_near(value.x, wanted.x, tolerance);
    assert_near(value.y, wanted.y, tolerance);
    assert_near(value.z, wanted.z, tolerance);
}

fn assert_matrix_near(value: Matrix3, wanted: Matrix3, tolerance: Real) {
    assert_vec_near(value.cx, wanted.cx, tolerance);
    assert_vec_near(value.cy, wanted.cy, tolerance);
    assert_vec_near(value.cz, wanted.cz, tolerance);
}

fn unturned(position: Pos) -> WorldTransform {
    WorldTransform {
        p: position,
        q: tickora_solver::math_functions::QUAT_IDENTITY,
    }
}

fn quarter_turn(axis: Vec3) -> WorldTransform {
    WorldTransform {
        p: POS_ZERO,
        q: make_quat_from_axis_angle(axis, fix!(0.5) * PI),
    }
}

fn mass_of_spheres(centers: &[Vec3], radius: Real, density: Real) -> MassData {
    let mut world = world_with_gravity();
    let id = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    let def = ShapeDef {
        density,
        ..ShapeDef::default()
    };
    for &center in centers {
        create_sphere_shape(&mut world, id, &def, &ball(center, radius));
    }
    body_apply_mass_from_shapes(&mut world, id);
    body_get_mass_data(&world, id)
}

fn sphere_mass(radius: Real, density: Real) -> Real {
    density * (fix!(4.0) / fix!(3.0)) * PI * radius * radius * radius
}

#[test]
fn a_single_far_sphere_keeps_its_own_inertia() {
    let radius = fix!(0.5);
    let center = Vec3::new(fix!(100.0), -fix!(50.0), fix!(75.0));
    let data = mass_of_spheres(&[center], radius, fix!(1.0));
    let mass = sphere_mass(radius, fix!(1.0));
    let central = fix!(0.4) * mass * radius * radius;
    assert_near(data.mass, mass, fix!(0.0001));
    assert_vec_near(data.center, center, fix!(0.001));
    let wanted = make_diagonal_matrix(central, central, central);
    assert_matrix_near(data.inertia, wanted, fix!(0.001));
}

#[test]
fn a_far_cube_of_spheres_has_a_diagonal_inertia() {
    let radius = fix!(0.5);
    let half = fix!(1.0);
    let middle = Vec3::new(fix!(100.0), fix!(100.0), fix!(100.0));
    let mut centers = Vec::new();
    for x in [-half, half] {
        for y in [-half, half] {
            for z in [-half, half] {
                centers.push(add(middle, Vec3::new(x, y, z)));
            }
        }
    }
    let data = mass_of_spheres(&centers, radius, fix!(1.0));
    let mass = sphere_mass(radius, fix!(1.0));
    let diagonal = fix!(8.0) * fix!(0.4) * mass * radius * radius + fix!(16.0) * mass * half * half;
    assert_near(data.mass, fix!(8.0) * mass, fix!(0.001));
    assert_vec_near(data.center, middle, fix!(0.01));
    let wanted = make_diagonal_matrix(diagonal, diagonal, diagonal);
    assert_matrix_near(data.inertia, wanted, fix!(0.01));
}

#[test]
fn a_put_off_mass_leaves_the_extents_open_until_it_is_worked_out() {
    let mut world = world_with_gravity();
    let def = ShapeDef {
        update_body_mass: false,
        ..weightless_def()
    };
    let sphere = ball(VEC3_ZERO, fix!(0.5));
    let is_dirty = |world: &World, id| organised(world, id).flags & body_flags::DIRTY_MASS != 0;

    let applied = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    create_sphere_shape(&mut world, applied, &def, &sphere);
    assert!(is_dirty(&world, applied));
    assert_eq!(body_get_min_extent(&world, applied), constants::huge());
    body_apply_mass_from_shapes(&mut world, applied);
    assert!(!is_dirty(&world, applied));
    assert!(body_get_min_extent(&world, applied) < constants::huge());

    let given = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    create_sphere_shape(&mut world, given, &def, &sphere);
    assert!(is_dirty(&world, given));
    let inertia = make_diagonal_matrix(fix!(0.2), fix!(0.2), fix!(0.2));
    let data = mass_data(fix!(2.0), VEC3_ZERO, inertia);
    body_set_mass_data(&mut world, given, data);
    assert!(!is_dirty(&world, given));
    assert!(body_get_min_extent(&world, given) < constants::huge());
}

#[test]
fn given_mass_data_comes_back() {
    let mut world = world_with_gravity();
    let position = at(fix!(5.0), -fix!(3.0), fix!(2.0));
    let id = add_body(&mut world, BodyType::Dynamic, position);
    let center = Vec3::new(fix!(0.1), fix!(0.2), fix!(0.3));
    body_set_mass_data(&mut world, id, mass_data(fix!(3.0), center, principal()));

    assert_near(body_get_mass(&world, id), fix!(3.0), FEW_STEPS);
    let inverse_mass = body_get_inverse_mass(&world, id);
    assert_near(inverse_mass, fix!(1.0) / fix!(3.0), FEW_STEPS);
    let data = body_get_mass_data(&world, id);
    assert_near(data.mass, fix!(3.0), FEW_STEPS);
    assert_vec_near(data.center, center, FEW_STEPS);
    assert_matrix_near(data.inertia, principal(), FEW_STEPS);
    let local_center = body_get_local_center(&world, id);
    assert_vec_near(local_center, center, FEW_STEPS);
    let inertia = body_get_local_rotational_inertia(&world, id);
    assert_matrix_near(inertia, principal(), FEW_STEPS);
    let inverse = body_get_world_inverse_rotational_inertia(&world, id);
    let wanted = make_diagonal_matrix(fix!(0.5), fix!(0.25), fix!(0.125));
    assert_matrix_near(inverse, wanted, FEW_STEPS);
    let world_center = body_get_world_center(&world, id);
    assert_vec_near(world_center, add(position, center), FEW_STEPS);
}

#[test]
fn the_inverse_inertia_turns_with_the_body() {
    let mut world = world_with_gravity();
    let def = BodyDef {
        type_: BodyType::Dynamic,
        rotation: quarter_turn(VEC3_AXIS_Z).q,
        ..BodyDef::default()
    };
    let id = create_body(&mut world, &def);
    body_set_mass_data(&mut world, id, mass_data(fix!(1.0), VEC3_ZERO, principal()));
    let inertia = body_get_local_rotational_inertia(&world, id);
    assert_matrix_near(inertia, principal(), FEW_STEPS);
    let inverse = body_get_world_inverse_rotational_inertia(&world, id);
    let wanted = make_diagonal_matrix(fix!(0.25), fix!(0.5), fix!(0.125));
    assert_matrix_near(inverse, wanted, fix!(0.0001));
}

#[test]
fn a_body_that_may_not_turn_has_mass_but_no_inertia() {
    let mut world = world_with_gravity();
    let def = BodyDef {
        type_: BodyType::Dynamic,
        motion_locks: MotionLocks {
            angular_x: true,
            angular_y: true,
            angular_z: true,
            ..MotionLocks::default()
        },
        ..BodyDef::default()
    };
    let id = create_body(&mut world, &def);
    body_set_mass_data(&mut world, id, mass_data(fix!(5.0), VEC3_ZERO, principal()));
    assert_near(body_get_mass(&world, id), fix!(5.0), FEW_STEPS);
    assert_near(body_get_inverse_mass(&world, id), fix!(0.2), FEW_STEPS);
    let inertia = body_get_local_rotational_inertia(&world, id);
    assert_eq!(inertia, MAT3_ZERO);
    let inverse = body_get_world_inverse_rotational_inertia(&world, id);
    assert_eq!(inverse, MAT3_ZERO);
    assert_eq!(body_get_mass_data(&world, id).inertia, MAT3_ZERO);

    body_set_motion_locks(&mut world, id, MotionLocks::default());
    create_hull_shape(
        &mut world,
        id,
        &ShapeDef::default(),
        &hull::make_cube_hull(fix!(0.5)).base,
    );
    assert!(body_get_mass_data(&world, id).inertia.cx.x > Real::ZERO);
    body_set_motion_locks(&mut world, id, def.motion_locks);
    assert_eq!(body_get_mass_data(&world, id).inertia, MAT3_ZERO);
}

#[test]
fn no_mass_gives_no_inverse() {
    let mut world = world_with_gravity();
    let id = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    body_set_mass_data(&mut world, id, mass_data(Real::ZERO, VEC3_ZERO, MAT3_ZERO));
    let precise = body_get_inverse_mass_precise(&world, id);
    assert_eq!(precise, Inverse::ZERO);
    let inertia = body_get_local_rotational_inertia(&world, id);
    assert_eq!(inertia, MAT3_ZERO);
    let inverse = body_get_world_inverse_rotational_inertia(&world, id);
    assert_eq!(inverse, MAT3_ZERO);
}

#[test]
fn moving_the_centre_of_a_spinning_body_changes_its_speed() {
    let mut world = world_with_gravity();
    let position = at(fix!(7.0), fix!(1.0), -fix!(4.0));
    let id = add_body(&mut world, BodyType::Dynamic, position);
    let turning = Vec3::new(fix!(1.0), fix!(2.0), fix!(4.0));
    let speed = Vec3::new(fix!(1.0), -fix!(2.0), fix!(3.0));
    body_set_linear_velocity(&mut world, id, speed);
    body_set_angular_velocity(&mut world, id, turning);
    let center = Vec3::new(fix!(0.5), fix!(0.25), fix!(0.125));
    body_set_mass_data(&mut world, id, mass_data(fix!(3.0), center, principal()));
    let wanted = add(speed, Vec3::new(-fix!(0.75), fix!(1.875), -fix!(0.75)));
    assert_vec_near(body_get_linear_velocity(&world, id), wanted, FEW_STEPS);
    assert_vec_near(body_get_angular_velocity(&world, id), turning, FEW_STEPS);
}

#[test]
fn a_new_shape_on_a_spinning_body_changes_its_speed() {
    let mut world = still_world();
    let def = weightless_def();
    let (id, _) = add_box(&mut world, BodyType::Dynamic, POS_ZERO, half_cube(), &def);
    let turning = Vec3::new(Real::ZERO, Real::ZERO, fix!(2.0));
    body_set_angular_velocity(&mut world, id, turning);
    create_sphere_shape(&mut world, id, &def, &ball(along_x(fix!(1.0)), fix!(0.5)));
    let shift = body_get_local_center(&world, id).x;
    assert!(shift > fix!(0.2));
    let wanted = Vec3::new(Real::ZERO, fix!(2.0) * shift, Real::ZERO);
    assert_vec_near(body_get_linear_velocity(&world, id), wanted, FEW_STEPS);
}

fn inverses_of_mass(mass: Real) -> (i64, Real) {
    let mut world = world_with_gravity();
    let id = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    body_set_mass_data(&mut world, id, mass_data(mass, VEC3_ZERO, principal()));
    (
        body_get_inverse_mass_precise(&world, id).raw(),
        body_get_inverse_mass(&world, id),
    )
}

#[test]
fn a_huge_mass_never_becomes_a_static_body() {
    assert_eq!(inverses_of_mass(fix!(65536.0)), (1i64 << 24, Real::EPSILON));
    let (precise, coarse) = inverses_of_mass(fix!(65537.0));
    assert!(0 < precise && precise < 1i64 << 24);
    assert_eq!(coarse, Real::ZERO);
    assert!(inverses_of_mass(fix!(10000000.0)).0 > 0);
    assert_eq!(inverses_of_mass(fix!(4.0)).1, fix!(0.25));

    let mut world = world_with_gravity();
    let fixed = add_body(&mut world, BodyType::Static, POS_ZERO);
    let precise = body_get_inverse_mass_precise(&world, fixed);
    assert_eq!(precise, Inverse::ZERO);
}

#[test]
fn a_huge_mass_from_shapes_never_becomes_a_static_body() {
    let mut world = world_with_gravity();
    let def = ShapeDef {
        density: fix!(10.0),
        ..ShapeDef::default()
    };
    let half = Vec3::new(fix!(20.0), fix!(20.0), fix!(20.0));
    let (id, _) = add_box(&mut world, BodyType::Dynamic, POS_ZERO, half, &def);
    assert!(body_get_mass(&world, id) > fix!(65536.0));
    assert!(body_get_inverse_mass_precise(&world, id) > Inverse::ZERO);
}

#[test]
fn cubes_from_one_to_250_metres_answer_a_push_beside_the_centre() {
    for side in [1i64, 10, 250] {
        let size = side as f64;
        let mass = size * size * size;
        let inertia = mass * size * size / 6.0;
        let mut world = World::new(&WorldDef {
            gravity: VEC3_ZERO,
            enable_sleep: false,
            ..WorldDef::default()
        });
        let half = Real::from_raw(side * 32768);
        let (id, _) = add_box(
            &mut world,
            BodyType::Dynamic,
            POS_ZERO,
            Vec3::new(half, half, half),
            &weightless_def(),
        );
        assert!(body_get_inverse_mass_precise(&world, id) > Inverse::ZERO);
        let inverse = body_get_world_inverse_rotational_inertia_precise(&world, id);
        assert!(inverse.cx.x > Inverse::ZERO);
        assert!(inverse.cy.y > Inverse::ZERO);
        assert!(inverse.cz.z > Inverse::ZERO);
        let push = Vec3::new(Real::ZERO, Real::ZERO, -body_get_mass(&world, id));
        let point = at(half / fix!(2.0), half / fix!(4.0), half);
        body_apply_linear_impulse(&mut world, id, push, point, false);
        let speed = body_get_linear_velocity(&world, id);
        let turning = body_get_angular_velocity(&world, id);
        let quantum = 1.0 / 65536.0;
        let inverse_scale = 1099511627776.0;
        assert!((to_f64(speed.z) + 1.0).abs() <= mass / inverse_scale + quantum);
        assert_eq!((speed.x, speed.y), (Real::ZERO, Real::ZERO));
        assert_eq!(turning.z, Real::ZERO);
        for (value, twist) in [
            (turning.x, -mass * size / 8.0),
            (turning.y, mass * size / 4.0),
        ] {
            let bound = twist.abs() / inverse_scale + 16.0 * quantum;
            assert!((to_f64(value) - twist / inertia).abs() <= bound);
        }
        assert!(turning.x < Real::ZERO && turning.y > Real::ZERO);
    }
}

#[test]
fn the_inverse_inertia_shrinks_with_size_and_stays_zero_past_the_end() {
    let mut world = world_with_gravity();
    let mut previous = Inverse::MAX;
    for half_side in [2i64, 10, 22, 26, 27, 40, 75, 88, 160, 240, 500, 734, 1000] {
        let mass = Real::from_raw(half_side.pow(3) * 65536 / 8);
        let raw = half_side.pow(4) / 3 * half_side * 1024;
        let entry = Real::from_raw(raw);
        let id = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
        let inertia = make_diagonal_matrix(entry, entry, entry);
        body_set_mass_data(&mut world, id, mass_data(mass, VEC3_ZERO, inertia));

        let local = body_get_world_inverse_rotational_inertia_precise(&world, id);
        let expected = Inverse::from_raw((1i64 << (16 + INVERSE_FRACTION_BITS)) / raw);
        assert_eq!(
            [local.cx.x, local.cy.y, local.cz.z],
            [expected, expected, expected]
        );
        let beside = [
            local.cx.y, local.cx.z, local.cy.x, local.cy.z, local.cz.x, local.cz.y,
        ];
        assert_eq!(beside, [Inverse::ZERO; 6]);
        assert!(local.cx.x <= previous);
        previous = local.cx.x;
        assert!(half_side > 500 || local.cx.x > Inverse::ZERO);

        let axis = normalize(Vec3::new(fix!(1.0), fix!(2.0), fix!(3.0)));
        let turned = make_quat_from_axis_angle(axis, fix!(0.7));
        body_set_transform(&mut world, id, POS_ZERO, turned);
        let diagonal = |world: &World| {
            let m = body_get_world_inverse_rotational_inertia_precise(world, id);
            [m.cx.x, m.cy.y, m.cz.z]
        };
        assert!(diagonal(&world).iter().all(|&value| value >= Inverse::ZERO));
        if local.cx.x == Inverse::ZERO {
            assert_eq!(diagonal(&world), [Inverse::ZERO; 3]);
            step(&mut world, 1);
            assert_eq!(diagonal(&world), [Inverse::ZERO; 3]);
        }
    }
    assert_eq!(previous, Inverse::ZERO);
}

#[test]
fn extents_reach_around_the_centre_of_mass() {
    let mut world = world_with_gravity();
    let def = weightless_def();

    let rod = add_body(&mut world, BodyType::Kinematic, POS_ZERO);
    let capsule = Capsule {
        center1: along_x(-fix!(2.0)),
        center2: along_x(-fix!(1.0)),
        radius: fix!(0.2),
    };
    shape::create_capsule_shape(&mut world, rod, &def, &capsule);
    let extent = body_get_max_extent(&world, rod);
    let wanted = Vec3::new(fix!(2.2), fix!(0.2), fix!(0.2));
    assert_vec_near(extent, wanted, FEW_STEPS);
    let least = body_get_min_extent(&world, rod);
    assert_near(least, fix!(0.2), FEW_STEPS);

    let round = add_body(&mut world, BodyType::Kinematic, POS_ZERO);
    let center = Vec3::new(fix!(1.0), fix!(2.0), fix!(3.0));
    create_sphere_shape(&mut world, round, &def, &ball(center, fix!(0.5)));
    let extent = body_get_max_extent(&world, round);
    let wanted = Vec3::new(fix!(1.5), fix!(2.5), fix!(3.5));
    assert_vec_near(extent, wanted, FEW_STEPS);
    let least = body_get_min_extent(&world, round);
    assert_near(least, fix!(0.5), FEW_STEPS);

    let cube = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    create_hull_shape(
        &mut world,
        cube,
        &def,
        &hull::make_cube_hull(fix!(0.5)).base,
    );
    let beside = ball(along_x(fix!(1.0)), fix!(0.2));
    create_sphere_shape(&mut world, cube, &def, &beside);
    let shift = body_get_local_center(&world, cube).x;
    assert!(Real::ZERO < shift && shift < fix!(0.5));
    let extent = body_get_max_extent(&world, cube);
    let wanted = Vec3::new(fix!(1.2) - shift, fix!(0.5), fix!(0.5));
    assert_vec_near(extent, wanted, FEW_STEPS);
    let least = body_get_min_extent(&world, cube);
    assert_near(least, fix!(0.2), FEW_STEPS);
    let from_origin = body_get_max_extent_origin(&world, cube);
    let wanted = Vec3::new(fix!(1.2), fix!(0.5), fix!(0.5));
    assert_vec_near(from_origin, wanted, FEW_STEPS);

    let corner = |x, z| Vec3::new(x, Real::ZERO, z);
    let sheet = mesh::create_mesh(
        &mesh::MeshDef {
            vertices: vec![
                corner(-fix!(3.0), -fix!(1.0)),
                corner(-fix!(2.0), fix!(1.0)),
                corner(-fix!(1.0), -fix!(1.0)),
                corner(fix!(1.0), -fix!(1.0)),
                corner(fix!(2.0), fix!(1.0)),
                corner(fix!(3.0), -fix!(1.0)),
            ],
            indices: vec![0, 1, 2, 3, 4, 5],
            ..mesh::MeshDef::default()
        },
        None,
    )
    .expect("two triangles make a mesh");
    let mixed = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    create_sphere_shape(&mut world, mixed, &def, &beside);
    shape::create_mesh_shape(&mut world, mixed, &def, &sheet, VEC3_ONE);
    let shift = body_get_local_center(&world, mixed).x;
    assert_near(shift, fix!(1.0), FEW_STEPS);
    let extent = body_get_max_extent(&world, mixed);
    let wanted = Vec3::new(fix!(4.0), fix!(0.2), fix!(1.0));
    assert_vec_near(extent, wanted, fix!(0.0001));
    let least = body_get_min_extent(&world, mixed);
    assert_near(least, fix!(0.2), FEW_STEPS);
}

#[test]
fn a_twist_on_a_turned_body_uses_the_inverse_scale() {
    let mut world = world_with_gravity();
    let rotation = make_quat_from_axis_angle(VEC3_AXIS_Z, fix!(0.5));
    let def = BodyDef {
        type_: BodyType::Dynamic,
        rotation,
        ..BodyDef::default()
    };
    let id = create_body(&mut world, &def);
    body_set_mass_data(&mut world, id, mass_data(fix!(1.0), VEC3_ZERO, principal()));
    let start = Vec3::new(fix!(0.25), fix!(0.5), -fix!(0.25));
    body_set_angular_velocity(&mut world, id, start);
    let twist = Vec3::new(fix!(1.0), -fix!(2.0), fix!(2.0));
    let turned = rotate_vector(rotation, twist);
    body_apply_angular_impulse(&mut world, id, turned, true);
    let gained = Vec3::new(fix!(0.5), -fix!(0.5), fix!(0.25));
    let wanted = add(start, rotate_vector(rotation, gained));
    assert_vec_near(body_get_angular_velocity(&world, id), wanted, fix!(0.001));
}

fn locator_box(world: &mut World, type_: BodyType, position: Pos, half: Vec3) -> BodyId {
    add_box(world, type_, position, half, &ShapeDef::default()).0
}

fn half_cube() -> Vec3 {
    Vec3::new(fix!(0.5), fix!(0.5), fix!(0.5))
}

fn cube_at(world: &mut World, x: Real, y: Real) -> BodyId {
    let position = at(x, y, Real::ZERO);
    locator_box(world, BodyType::Dynamic, position, half_cube())
}

fn floor_of(world: &mut World, half_width: Real) -> BodyId {
    let below = at(Real::ZERO, -fix!(1.0), Real::ZERO);
    let half = Vec3::new(half_width, fix!(1.0), fix!(5.0));
    locator_box(world, BodyType::Static, below, half)
}

fn stack(world: &mut World, x: Real, count: i64) -> Vec<BodyId> {
    (0..count)
        .map(|index| cube_at(world, x, fix!(0.5) + Real::from_int(index)))
        .collect()
}

fn sleeps_within_patience(world: &mut World, id: BodyId) -> bool {
    (0..PATIENCE).any(|_| {
        step(world, 1);
        !body_is_awake(world, id)
    })
}

fn resting_places(world: &World) -> Vec<[i64; 7]> {
    world
        .bodies
        .iter()
        .filter(|body| body.id != NULL_INDEX)
        .map(|body| {
            let set = &world.solver_sets[body.set_index as usize];
            let WorldTransform { p, q } = set.body_sims[body.local_index as usize].transform;
            [p.x, p.y, p.z, q.v.x, q.v.y, q.v.z, q.s].map(Real::raw)
        })
        .collect()
}

fn assert_repeats(scene: fn() -> World) {
    assert_eq!(resting_places(&scene()), resting_places(&scene()));
}

fn sleep_and_wake_scene() -> World {
    let mut world = world_with_gravity();
    floor_of(&mut world, fix!(5.0));
    let boxes = stack(&mut world, Real::ZERO, 3);
    let plate = at(fix!(1.04), fix!(2.5), Real::ZERO);
    let plate = locator_box(&mut world, BodyType::Kinematic, plate, half_cube());
    body_enable_sleep(&mut world, plate, false);
    assert!(sleeps_within_patience(&mut world, boxes[0]));
    assert!(!body_is_awake(&world, boxes[2]));
    body_set_awake(&mut world, boxes[0], true);
    step(&mut world, 5);
    assert!(body_is_awake(&world, boxes[2]));
    assert!(sleeps_within_patience(&mut world, boxes[0]));
    cube_at(&mut world, Real::ZERO, fix!(8.0));
    let woke = (0..180).fold(false, |woke, _| {
        step(&mut world, 1);
        woke | body_is_awake(&world, boxes[0])
    });
    assert!(woke);
    world
}

fn awake_neighbour_scene() -> World {
    let mut world = world_with_gravity();
    floor_of(&mut world, fix!(30.0));
    let sleepers = stack(&mut world, -fix!(10.0), 2);
    let spare = cube_at(&mut world, fix!(20.0), fix!(0.5));
    body_enable_sleep(&mut world, spare, false);
    let awake = stack(&mut world, fix!(10.0), 3);
    for &id in &awake {
        body_enable_sleep(&mut world, id, false);
    }
    assert!(sleeps_within_patience(&mut world, sleepers[0]));
    assert!(body_is_awake(&world, awake[0]));
    step(&mut world, 10);
    body_disable(&mut world, spare);
    assert!(!body_is_enabled(&world, spare));
    step(&mut world, 10);
    body_enable(&mut world, spare);
    assert!(body_is_enabled(&world, spare));
    step(&mut world, 10);
    world
}

fn destroying_scene() -> World {
    let mut world = world_with_gravity();
    floor_of(&mut world, fix!(5.0));
    let boxes = stack(&mut world, Real::ZERO, 4);
    step(&mut world, 30);
    destroy_body(&mut world, boxes[0]);
    assert!(!body_is_valid(&world, boxes[0]));
    step(&mut world, 30);
    let mut floors = Vec::new();
    for x in [fix!(10.0), fix!(14.0), fix!(18.0)] {
        let below = at(x, -fix!(1.0), Real::ZERO);
        floors.push(locator_box(&mut world, BodyType::Static, below, VEC3_ONE));
        cube_at(&mut world, x, fix!(0.5));
    }
    step(&mut world, 30);
    destroy_body(&mut world, floors[0]);
    step(&mut world, 30);
    world
}

fn kinematic_scene() -> World {
    let mut world = world_with_gravity();
    floor_of(&mut world, fix!(5.0));
    let cube = cube_at(&mut world, Real::ZERO, fix!(0.5));
    let above = at(Real::ZERO, fix!(1.52), Real::ZERO);
    let half = Vec3::new(fix!(1.0), fix!(0.5), fix!(1.0));
    let plate = locator_box(&mut world, BodyType::Kinematic, above, half);
    assert!(sleeps_within_patience(&mut world, cube));
    let down = Vec3::new(Real::ZERO, -fix!(1.0), Real::ZERO);
    body_set_linear_velocity(&mut world, plate, down);
    step(&mut world, 60);
    assert!(body_is_awake(&world, cube));
    world
}

fn transfer_scene() -> World {
    let mut world = world_with_gravity();
    floor_of(&mut world, fix!(20.0));
    let cube = cube_at(&mut world, Real::ZERO, fix!(0.5));
    step(&mut world, 30);
    body_set_type(&mut world, cube, BodyType::Static);
    assert_eq!(body_get_type(&world, cube), BodyType::Static);
    step(&mut world, 5);
    body_set_type(&mut world, cube, BodyType::Dynamic);
    step(&mut world, 5);
    body_disable(&mut world, cube);
    step(&mut world, 5);
    body_enable(&mut world, cube);
    step(&mut world, 30);
    let first = cube_at(&mut world, -fix!(12.0), fix!(0.5));
    let second = cube_at(&mut world, fix!(12.0), fix!(0.5));
    assert!(sleeps_within_patience(&mut world, first));
    assert!(!body_is_awake(&world, second));
    let mut def = SphericalJointDef::default();
    def.base.body_id_a = first;
    def.base.body_id_b = second;
    joint::create_spherical_joint(&mut world, &def);
    step(&mut world, 30);
    world
}

#[test]
fn stacks_sleep_wake_and_are_hit_the_same_way_each_time() {
    assert_repeats(sleep_and_wake_scene);
}

#[test]
fn a_sleeping_stack_beside_an_awake_one_ends_the_same_way_each_time() {
    assert_repeats(awake_neighbour_scene);
}

#[test]
fn destroyed_bodies_leave_the_rest_the_same_way_each_time() {
    assert_repeats(destroying_scene);
}

#[test]
fn a_kinematic_plate_wakes_a_box_the_same_way_each_time() {
    assert_repeats(kinematic_scene);
}

#[test]
fn a_body_changes_type_and_is_put_away_the_same_way_each_time() {
    assert_repeats(transfer_scene);
}

fn fast_def(position: Pos, velocity: Vec3) -> BodyDef {
    BodyDef {
        type_: BodyType::Dynamic,
        position,
        linear_velocity: velocity,
        gravity_scale: Real::ZERO,
        ..BodyDef::default()
    }
}

#[test]
fn locking_an_axis_keeps_the_fast_mark() {
    let mut world = world_with_gravity();
    floor_of(&mut world, fix!(5.0));
    let position = at(-fix!(20.0), fix!(2.0), Real::ZERO);
    let def = BodyDef {
        gravity_scale: fix!(1.0),
        ..fast_def(position, along_x(fix!(400.0)))
    };
    let id = create_body(&mut world, &def);
    let sphere = ball(VEC3_ZERO, fix!(0.1));
    create_sphere_shape(&mut world, id, &ShapeDef::default(), &sphere);
    step(&mut world, 1);
    assert!(simulated(&world, id).flags & body_flags::IS_FAST != 0);
    let locks = MotionLocks {
        angular_x: true,
        ..MotionLocks::default()
    };
    body_set_motion_locks(&mut world, id, locks);
    assert!(simulated(&world, id).flags & body_flags::IS_FAST != 0);
    assert_eq!(body_get_motion_locks(&world, id), locks);
    step(&mut world, 1);
}

struct Shot {
    gravity: Real,
    speed: Real,
    start: Real,
    is_bullet: bool,
}

fn shoot_at_a_wall(shot: &Shot) -> (World, BodyId) {
    let mut world = World::new(&WorldDef {
        gravity: Vec3::new(Real::ZERO, -shot.gravity, Real::ZERO),
        ..WorldDef::default()
    });
    let half = Vec3::new(fix!(0.5), fix!(10.0), fix!(1.0));
    locator_box(&mut world, BodyType::Static, along_x(-fix!(1.0)), half);
    let position = at(shot.start, fix!(2.0), Real::ZERO);
    let def = BodyDef {
        gravity_scale: fix!(1.0),
        is_bullet: shot.is_bullet,
        ..fast_def(position, along_x(shot.speed))
    };
    let id = create_body(&mut world, &def);
    let sphere = ball(VEC3_ZERO, fix!(0.1));
    create_sphere_shape(&mut world, id, &ShapeDef::default(), &sphere);
    world.step(TICK, 1);
    (world, id)
}

#[test]
fn an_impact_takes_back_the_gravity_of_the_lost_time() {
    let (world, id) = shoot_at_a_wall(&Shot {
        gravity: fix!(10.0),
        speed: fix!(400.0),
        start: -fix!(3.0),
        is_bullet: true,
    });
    assert!(body_get_linear_velocity(&world, id).y > -fix!(0.1));
}

#[test]
fn the_lost_gravity_is_exact_even_for_a_late_impact() {
    for is_bullet in [false, true] {
        for start in [
            -fix!(3.0),
            -fix!(4.3),
            -fix!(5.1),
            -fix!(5.9),
            -fix!(6.3),
            -fix!(6.5),
        ] {
            let shot = Shot {
                gravity: fix!(400.0),
                speed: fix!(300.0),
                start,
                is_bullet,
            };
            let (world, id) = shoot_at_a_wall(&shot);
            let full_way = shot.speed * TICK;
            let way = body_get_position(&world, id).x - start;
            assert!(way < full_way);
            let kept = to_f64(way) / to_f64(full_way);
            let wanted = -kept * to_f64(shot.gravity) * to_f64(TICK);
            let speed = to_f64(body_get_linear_velocity(&world, id).y);
            assert!(
                (speed - wanted).abs() * 65536.0 < 12.0,
                "{} steps apart from {start:?}",
                (speed - wanted) * 65536.0
            );
        }
    }
}

#[test]
fn a_locked_axis_gets_nothing_back_from_an_impact() {
    let mut world = World::new(&WorldDef {
        gravity: Vec3::new(fix!(3.0), -fix!(10.0), fix!(4.0)),
        ..WorldDef::default()
    });
    let half = Vec3::new(fix!(0.1), fix!(5.0), fix!(5.0));
    locator_box(&mut world, BodyType::Static, POS_ZERO, half);
    let def = BodyDef {
        gravity_scale: fix!(1.0),
        motion_locks: MotionLocks {
            linear_y: true,
            linear_z: true,
            ..MotionLocks::default()
        },
        ..fast_def(along_x(fix!(2.0)), along_x(-fix!(200.0)))
    };
    let id = create_body(&mut world, &def);
    let sphere = ball(VEC3_ZERO, fix!(0.1));
    create_sphere_shape(&mut world, id, &ShapeDef::default(), &sphere);
    step(&mut world, 1);
    assert!(simulated(&world, id).flags & body_flags::HAD_TIME_OF_IMPACT != 0);
    let speed = body_get_linear_velocity(&world, id);
    assert_eq!((speed.y, speed.z), (Real::ZERO, Real::ZERO));
}

#[test]
fn a_small_light_cube_gets_the_least_inertia() {
    let mut world = still_world();
    let def = ShapeDef {
        density: fix!(100.0),
        ..ShapeDef::default()
    };
    let half = Vec3::new(fix!(0.05), fix!(0.05), fix!(0.05));
    let (id, _) = add_box(&mut world, BodyType::Dynamic, POS_ZERO, half, &def);
    assert_near(body_get_mass(&world, id), fix!(0.1), fix!(0.001));
    let least = Real::from_raw(4);
    let wanted = make_diagonal_matrix(least, least, least);
    assert_eq!(body_get_mass_data(&world, id).inertia, wanted);
    let twist = along_x(Real::from_raw(4));
    body_apply_angular_impulse(&mut world, id, twist, true);
    let turning = body_get_angular_velocity(&world, id);
    assert_near(turning.x, fix!(1.0), FEW_STEPS);
}

#[test]
fn only_a_body_with_mass_gets_the_least_inertia() {
    let least = Real::from_raw(4);
    let floored = make_diagonal_matrix(least, least, least);
    let below = make_diagonal_matrix(-fix!(1.0), Real::ZERO, Real::from_raw(3));
    let above = make_diagonal_matrix(Real::from_raw(5), fix!(1.0), Real::from_raw(3));
    let kept = make_diagonal_matrix(Real::from_raw(5), fix!(1.0), least);
    for (mass, given, stored) in [
        (fix!(2.0), MAT3_ZERO, floored),
        (fix!(2.0), below, floored),
        (fix!(2.0), above, kept),
        (Real::ZERO, MAT3_ZERO, MAT3_ZERO),
        (Real::ZERO, below, MAT3_ZERO),
    ] {
        let mut world = still_world();
        let id = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
        body_set_mass_data(&mut world, id, mass_data(mass, VEC3_ZERO, given));
        assert_eq!(body_get_mass_data(&world, id).inertia, stored);
    }
}

#[test]
fn a_refused_inertia_moves_but_never_turns() {
    let mut world = still_world();
    let id = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    let flat = Matrix3 {
        cx: VEC3_ONE,
        cy: VEC3_ONE,
        cz: VEC3_ONE,
    };
    body_set_mass_data(&mut world, id, mass_data(fix!(4.0), VEC3_ZERO, flat));
    assert_eq!(body_get_mass_data(&world, id).inertia, MAT3_ZERO);
    let above = at(Real::ZERO, fix!(0.5), Real::ZERO);
    body_apply_linear_impulse(&mut world, id, along_x(fix!(4.0)), above, true);
    step(&mut world, 3);
    assert_near(
        body_get_linear_velocity(&world, id).x,
        fix!(1.0),
        Real::EPSILON,
    );
    assert_eq!(body_get_angular_velocity(&world, id), VEC3_ZERO);
}

#[test]
fn the_spin_step_reads_the_stored_inertia() {
    let mut world = still_world();
    let id = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    let inertia = make_diagonal_matrix(
        fix!(1000000000000.0),
        fix!(1000000000000.0),
        fix!(1050000000000.0),
    );
    body_set_mass_data(&mut world, id, mass_data(fix!(1000.0), VEC3_ZERO, inertia));
    let inverse = body_get_world_inverse_rotational_inertia_precise(&world, id);
    assert_eq!(inverse.cx.x, inverse.cz.z);
    let start = Vec3::new(Real::ZERO, fix!(4.0), fix!(4.0));
    body_set_angular_velocity(&mut world, id, start);
    step(&mut world, 1);
    let turning = body_get_angular_velocity(&world, id);
    let wanted = -0.05 * 16.0 * to_f64(TICK);
    assert!((to_f64(turning.x) - wanted).abs() < 0.001);
}

fn momentum(world: &World, id: BodyId) -> [f64; 3] {
    let rotation = body_get_rotation(world, id);
    let turning = body_get_angular_velocity(world, id);
    let local = tickora_solver::math_functions::inv_rotate_vector(rotation, turning);
    let inertia = body_get_mass_data(world, id).inertia;
    let own = Vec3::new(
        inertia.cx.x * local.x,
        inertia.cy.y * local.y,
        inertia.cz.z * local.z,
    );
    let turned = rotate_vector(rotation, own);
    [turned.x, turned.y, turned.z].map(to_f64)
}

#[test]
fn a_tumbling_body_keeps_its_turning_momentum() {
    let mut world = still_world();
    let id = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    body_set_mass_data(&mut world, id, mass_data(fix!(1.0), VEC3_ZERO, principal()));
    let start = Vec3::new(fix!(0.05), fix!(2.0), fix!(0.05));
    body_set_angular_velocity(&mut world, id, start);
    body_enable_sleep(&mut world, id, false);
    let before = momentum(&world, id);
    let size = before.iter().map(|v| v * v).sum::<f64>().sqrt();
    let mut flipped = false;
    for _ in 0..600 {
        step(&mut world, 1);
        let rotation = body_get_rotation(&world, id);
        flipped |= rotate_vector(rotation, VEC3_AXIS_Y).y < Real::ZERO;
        let after = momentum(&world, id);
        let drift = (0..3)
            .map(|axis| (after[axis] - before[axis]).powi(2))
            .sum::<f64>()
            .sqrt();
        assert!(drift < 0.12 * size, "{drift} of {size}");
    }
    assert!(flipped);
}

#[test]
fn damping_slows_by_the_same_share_each_substep() {
    let mut world = still_world();
    let def = BodyDef {
        linear_damping: fix!(2.0),
        angular_damping: fix!(6.0),
        angular_velocity: along_x(fix!(4.0)),
        ..fast_def(POS_ZERO, along_x(fix!(8.0)))
    };
    let id = create_body(&mut world, &def);
    body_set_mass_data(&mut world, id, mass_data(fix!(1.0), VEC3_ZERO, principal()));
    step(&mut world, 1);
    let h = to_f64(TICK) / f64::from(SUB_STEPS);
    let share = |damping: f64| (1.0 / (1.0 + h * damping)).powi(SUB_STEPS);
    let speed = to_f64(body_get_linear_velocity(&world, id).x);
    assert!((speed - 8.0 * share(2.0)).abs() < 0.002);
    let turning = to_f64(body_get_angular_velocity(&world, id).x);
    assert!((turning - 4.0 * share(6.0)).abs() < 0.002);

    body_set_linear_damping(&mut world, id, fix!(0.5));
    body_set_angular_damping(&mut world, id, fix!(0.25));
    assert_eq!(body_get_linear_damping(&world, id), fix!(0.5));
    assert_eq!(body_get_angular_damping(&world, id), fix!(0.25));
}

#[test]
fn a_kinematic_body_ignores_gravity_and_a_scale_changes_it() {
    let mut world = world_with_gravity();
    let plate = add_body(&mut world, BodyType::Kinematic, POS_ZERO);
    let floating = cube_at(&mut world, fix!(5.0), Real::ZERO);
    body_set_gravity_scale(&mut world, floating, -fix!(0.5));
    assert_eq!(body_get_gravity_scale(&world, floating), -fix!(0.5));
    step(&mut world, 60);
    assert_eq!(body_get_position(&world, plate), POS_ZERO);
    let speed = body_get_linear_velocity(&world, floating).y;
    assert_near(speed, fix!(5.0), fix!(0.03));
}

#[test]
fn speed_and_turning_are_capped() {
    let mut world = World::new(&WorldDef {
        gravity: VEC3_ZERO,
        maximum_linear_speed: fix!(50.0),
        enable_continuous: false,
        ..WorldDef::default()
    });
    let velocity = Vec3::new(fix!(60.0), fix!(80.0), Real::ZERO);
    let capped = create_body(&mut world, &fast_def(POS_ZERO, velocity));
    let free = create_body(
        &mut world,
        &BodyDef {
            allow_fast_rotation: true,
            ..fast_def(POS_ZERO, VEC3_ZERO)
        },
    );
    let slow = create_body(&mut world, &fast_def(POS_ZERO, along_x(fix!(49.0))));
    let fast_turn = Vec3::new(Real::ZERO, Real::ZERO, fix!(90.0));
    let sphere = make_diagonal_matrix(fix!(1.0), fix!(1.0), fix!(1.0));
    for id in [capped, free, slow] {
        body_set_mass_data(&mut world, id, mass_data(fix!(1.0), VEC3_ZERO, sphere));
    }
    body_set_angular_velocity(&mut world, capped, fast_turn);
    body_set_angular_velocity(&mut world, free, fast_turn);
    assert!(body_is_fast_rotation_allowed(&world, free));
    step(&mut world, 1);
    let speed = body_get_linear_velocity(&world, capped);
    let wanted = Vec3::new(fix!(30.0), fix!(40.0), Real::ZERO);
    assert_vec_near(speed, wanted, fix!(0.01));
    let most = to_f64(PI) / 4.0 / to_f64(TICK);
    let turning = to_f64(body_get_angular_velocity(&world, capped).z);
    assert!((turning - most).abs() < 0.05, "{turning} of {most}");
    let turning = body_get_angular_velocity(&world, free).z;
    assert_near(turning, fix!(90.0), fix!(0.01));
    let is_marked = |id| organised(&world, id).flags & body_flags::IS_SPEED_CAPPED != 0;
    assert_eq!([capped, free, slow].map(is_marked), [true, false, false]);
    body_set_angular_velocity(&mut world, capped, VEC3_ZERO);
    body_set_linear_velocity(&mut world, capped, velocity);
    body_set_angular_velocity(&mut world, slow, fast_turn);
    step(&mut world, 1);
    let is_marked = |id| organised(&world, id).flags & body_flags::IS_SPEED_CAPPED != 0;
    assert_eq!([capped, free, slow].map(is_marked), [true, false, true]);

    body_allow_fast_rotation(&mut world, free, false);
    assert!(!body_is_fast_rotation_allowed(&world, free));
    step(&mut world, 1);
    let turning = to_f64(body_get_angular_velocity(&world, free).z);
    assert!((turning - most).abs() < 0.05);
}

#[test]
fn speeds_whose_square_leaves_the_range_are_capped() {
    let mut world = still_world();
    let far_too_fast = along_x(fix!(14000000.0));
    let moving = fast_def(POS_ZERO, far_too_fast);
    let turning = BodyDef {
        angular_velocity: far_too_fast,
        ..fast_def(POS_ZERO, VEC3_ZERO)
    };
    let quarter = make_diagonal_matrix(fix!(0.25), fix!(0.25), fix!(0.25));
    let [moving, turning] = [moving, turning].map(|def| {
        let id = create_body(&mut world, &def);
        body_set_mass_data(&mut world, id, mass_data(fix!(1.0), VEC3_ZERO, quarter));
        id
    });
    step(&mut world, 1);
    let speed = body_get_linear_velocity(&world, moving).x;
    assert!(speed > fix!(200.0) && speed <= fix!(400.0), "{speed:?}");
    let spin = body_get_angular_velocity(&world, turning).x;
    assert!(spin.abs() < fix!(48.0), "{spin:?}");
    for id in [moving, turning] {
        assert!(organised(&world, id).flags & body_flags::IS_SPEED_CAPPED != 0);
    }
}

#[test]
fn locked_axes_do_not_move_or_turn() {
    let mut world = world_with_gravity();
    let id = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    body_set_mass_data(&mut world, id, mass_data(fix!(1.0), VEC3_ZERO, principal()));
    body_set_linear_velocity(&mut world, id, VEC3_ONE);
    body_set_angular_velocity(&mut world, id, VEC3_ONE);
    let locks = MotionLocks {
        linear_x: true,
        linear_y: true,
        angular_y: true,
        angular_z: true,
        ..MotionLocks::default()
    };
    body_set_motion_locks(&mut world, id, locks);
    let forward = Vec3::new(Real::ZERO, Real::ZERO, fix!(1.0));
    assert_eq!(body_get_linear_velocity(&world, id), forward);
    assert_eq!(body_get_angular_velocity(&world, id), along_x(fix!(1.0)));
    step(&mut world, 30);
    let place = body_get_position(&world, id);
    assert_eq!((place.x, place.y), (Real::ZERO, Real::ZERO));
    assert_near(place.z, fix!(0.5), fix!(0.01));
    let turning = body_get_angular_velocity(&world, id);
    assert_eq!((turning.y, turning.z), (Real::ZERO, Real::ZERO));

    body_set_angular_velocity(&mut world, id, VEC3_ONE);
    assert_eq!(body_get_angular_velocity(&world, id), along_x(fix!(1.0)));
}

const WALL_FACE: Real = fix!(0.1);

struct Range {
    world: World,
    ball: BodyId,
    target: BodyId,
}

fn range(target: BodyType, target_def: &ShapeDef, ball_def: &ShapeDef, is_bullet: bool) -> Range {
    let mut world = still_world();
    let half = Vec3::new(WALL_FACE, fix!(5.0), fix!(5.0));
    let (target, _) = add_box(&mut world, target, POS_ZERO, half, target_def);
    let def = BodyDef {
        is_bullet,
        ..fast_def(along_x(fix!(3.0)), along_x(-fix!(300.0)))
    };
    let ball_id = create_body(&mut world, &def);
    let sphere = ball(VEC3_ZERO, fix!(0.25));
    create_sphere_shape(&mut world, ball_id, ball_def, &sphere);
    Range {
        world,
        ball: ball_id,
        target,
    }
}

impl Range {
    fn is_stopped(&mut self) -> bool {
        step(&mut self.world, 1);
        body_get_position(&self.world, self.ball).x > Real::ZERO
    }
}

#[test]
fn the_sweep_stops_only_at_what_it_should() {
    let def = ShapeDef::default();
    for (target, is_bullet, stops) in [
        (BodyType::Static, false, true),
        (BodyType::Static, true, true),
        (BodyType::Kinematic, false, false),
        (BodyType::Kinematic, true, true),
        (BodyType::Dynamic, false, false),
        (BodyType::Dynamic, true, true),
    ] {
        let mut range = range(target, &def, &def, is_bullet);
        assert_eq!(range.is_stopped(), stops, "{target:?} {is_bullet}");
    }
}

#[test]
fn bullets_pass_through_bullets_and_masked_shapes() {
    let def = ShapeDef::default();
    let mut both = range(BodyType::Dynamic, &def, &def, true);
    body_set_bullet(&mut both.world, both.target, true);
    assert!(!both.is_stopped());

    let mut masked = ShapeDef::default();
    masked.filter.mask_bits = 0;
    assert!(!range(BodyType::Static, &masked, &def, false).is_stopped());
}

#[test]
fn the_sweep_can_be_switched_off() {
    let def = ShapeDef::default();
    let mut range = range(BodyType::Static, &def, &def, true);
    world::world_enable_continuous(&mut range.world, false);
    assert!(!range.is_stopped());
}

fn never_collide(_: &World, _: ShapeId, _: ShapeId, _: u64) -> bool {
    false
}

fn always_collide(_: &World, _: ShapeId, _: ShapeId, _: u64) -> bool {
    true
}

fn refuse_every_hit(_: ShapeId, _: ShapeId, _: Pos, _: Vec3, _: u64) -> bool {
    false
}

fn accept_the_near_face(_: ShapeId, _: ShapeId, point: Pos, normal: Vec3, wanted: u64) -> bool {
    let is_near = (point.x - WALL_FACE).abs() < fix!(0.3);
    wanted == 7 && is_near && normal.x > fix!(0.99)
}

#[test]
fn the_sweep_asks_the_callers_filters() {
    let plain = ShapeDef::default();
    let filtered = ShapeDef {
        enable_custom_filtering: true,
        ..ShapeDef::default()
    };
    let asking = ShapeDef {
        enable_pre_solve_events: true,
        ..ShapeDef::default()
    };
    for (wall, ball) in [(&filtered, &plain), (&plain, &filtered)] {
        for (filter, stops) in [(never_collide as _, false), (always_collide as _, true)] {
            let mut range = range(BodyType::Static, wall, ball, false);
            world::world_set_custom_filter_callback(&mut range.world, Some(filter), 0);
            assert_eq!(range.is_stopped(), stops);
        }
    }
    for (wall, ball) in [(&asking, &plain), (&plain, &asking)] {
        for (hook, stops) in [
            (refuse_every_hit as _, false),
            (accept_the_near_face as _, true),
        ] {
            let mut range = range(BodyType::Static, wall, ball, false);
            world::world_set_pre_solve_callback(&mut range.world, Some(hook), 7);
            assert_eq!(range.is_stopped(), stops);
        }
    }
}

#[test]
fn the_sweep_skips_a_body_joined_to_the_fast_one() {
    for collide_connected in [false, true] {
        let def = ShapeDef::default();
        let mut range = range(BodyType::Static, &def, &def, false);
        let mut filter = FilterJointDef::default();
        filter.base.body_id_a = range.target;
        filter.base.body_id_b = range.ball;
        filter.base.collide_connected = collide_connected;
        joint::create_filter_joint(&mut range.world, &filter);
        assert_eq!(range.is_stopped(), collide_connected);
    }
}

fn sensor_begins(world: &World) -> usize {
    world::world_get_sensor_events(world).begin_events.len()
}

#[test]
fn a_fast_ball_is_seen_by_a_thin_sensor_it_jumps_over() {
    let sensor = ShapeDef {
        is_sensor: true,
        enable_sensor_events: true,
        ..ShapeDef::default()
    };
    let seen = ShapeDef {
        enable_sensor_events: true,
        ..ShapeDef::default()
    };
    let mut crossing = range(BodyType::Static, &sensor, &seen, false);
    assert!(!crossing.is_stopped());
    assert_eq!(sensor_begins(&crossing.world), 1);

    let mut unseen = range(BodyType::Static, &sensor, &ShapeDef::default(), false);
    assert!(!unseen.is_stopped());
    assert_eq!(sensor_begins(&unseen.world), 0);

    let mut hidden = range(BodyType::Static, &sensor, &seen, false);
    let nearer = along_x(fix!(1.5));
    let half = Vec3::new(fix!(0.1), fix!(5.0), fix!(5.0));
    locator_box(&mut hidden.world, BodyType::Static, nearer, half);
    assert!(hidden.is_stopped());
    assert_eq!(sensor_begins(&hidden.world), 0);
}

#[test]
fn a_sensor_bullet_enters_and_leaves_a_wall_once() {
    let mut world = world_with_gravity();
    let seen = ShapeDef {
        enable_sensor_events: true,
        ..ShapeDef::default()
    };
    let wall = at(fix!(1.5), fix!(11.0), Real::ZERO);
    let half = Vec3::new(fix!(0.5), fix!(10.0), fix!(1.0));
    add_box(&mut world, BodyType::Static, wall, half, &seen);
    let position = at(fix!(7.39814), fix!(4.0), Real::ZERO);
    let def = BodyDef {
        is_bullet: true,
        ..fast_def(position, along_x(-fix!(20.0)))
    };
    let id = create_body(&mut world, &def);
    let sensor = ShapeDef {
        is_sensor: true,
        ..seen
    };
    let sphere = ball(VEC3_ZERO, fix!(0.1));
    create_sphere_shape(&mut world, id, &sensor, &sphere);
    let (mut begins, mut ends) = (0, 0);
    for _ in 0..60 {
        step(&mut world, 1);
        let events = world::world_get_sensor_events(&world);
        begins += usize::from(!events.begin_events.is_empty());
        ends += usize::from(!events.end_events.is_empty());
    }
    assert!(body_get_position(&world, id).x < -fix!(1.0));
    assert_eq!((begins, ends), (1, 1));
}

#[test]
fn the_move_event_carries_the_pose_after_an_impact() {
    let mut world = world_with_gravity();
    let half = Vec3::new(WALL_FACE, fix!(5.0), fix!(5.0));
    locator_box(&mut world, BodyType::Static, POS_ZERO, half);
    let def = BodyDef {
        user_data: 42,
        ..fast_def(along_x(fix!(3.0)), along_x(-fix!(30.0)))
    };
    let id = create_body(&mut world, &def);
    let sphere = ball(VEC3_ZERO, fix!(0.25));
    create_sphere_shape(&mut world, id, &weightless_def(), &sphere);
    let (mut moves, mut impacts) = (0, 0);
    for _ in 0..30 {
        step(&mut world, 1);
        impacts += u32::from(simulated(&world, id).flags & body_flags::HAD_TIME_OF_IMPACT != 0);
        for event in world::world_get_body_events(&world) {
            assert_eq!((event.body_id, event.user_data), (id, 42));
            assert_eq!(event.transform, body_get_transform(&world, id));
            moves += 1;
        }
    }
    assert!(moves > 0 && impacts > 0);
    let place = body_get_position(&world, id).x;
    assert!(fix!(0.2) < place && place < fix!(0.8));
}

#[test]
fn a_fast_body_marks_its_grown_bounds_and_only_a_bullet_clears_the_mark() {
    for is_bullet in [false, true] {
        let mut world = still_world();
        let def = BodyDef {
            is_bullet,
            ..fast_def(POS_ZERO, along_x(fix!(100.0)))
        };
        let id = create_body(&mut world, &def);
        let sphere = ball(VEC3_ZERO, fix!(0.1));
        create_sphere_shape(&mut world, id, &ShapeDef::default(), &sphere);
        step(&mut world, 1);
        let mark = simulated(&world, id).flags & body_flags::ENLARGE_BULLET_BOUNDS;
        assert_eq!(mark == 0, is_bullet);
        let shape = &world.shapes[organised(&world, id).head_shape_id as usize];
        let proxy = tickora_solver::broad_phase::proxy_id(shape.proxy_key);
        let tree = &world.broad_phase.trees[BodyType::Dynamic as usize];
        assert!(tickora_solver::math_functions::aabb_contains(
            tree.aabb(proxy),
            shape.aabb
        ));
    }
}

#[test]
fn joints_over_their_threshold_are_reported_except_in_overflow() {
    let mut world = world_with_gravity();
    let hub = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    body_set_mass_data(
        &mut world,
        hub,
        mass_data(fix!(10.0), VEC3_ZERO, principal()),
    );
    for index in 0..GRAPH_COLOR_COUNT + 6 {
        let spoke = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
        let data = mass_data(fix!(1.0), VEC3_ZERO, principal());
        body_set_mass_data(&mut world, spoke, data);
        let mut def = SphericalJointDef::default();
        def.base.body_id_a = hub;
        def.base.body_id_b = spoke;
        def.base.user_data = index as u64;
        if index % 2 == 0 {
            def.base.force_threshold = Real::ZERO;
        }
        joint::create_spherical_joint(&mut world, &def);
    }
    let overflow = GRAPH_COLOR_COUNT - 1;
    let in_overflow = |index: i32| world.joints[index as usize].color_index == overflow;
    let asking = (0..GRAPH_COLOR_COUNT + 6).filter(|index| index % 2 == 0);
    let wanted: Vec<u64> = asking
        .clone()
        .filter(|&index| !in_overflow(index))
        .map(|index| index as u64)
        .collect();
    assert!(!wanted.is_empty() && wanted.len() < asking.count());
    step(&mut world, 1);
    let reported: Vec<u64> = world::world_get_joint_events(&world)
        .iter()
        .map(|event| event.user_data)
        .collect();
    assert_eq!(reported, wanted);
}

#[test]
fn a_target_is_reached_in_one_step() {
    let mut world = still_world();
    let position = at(fix!(1.0), fix!(2.0), fix!(3.0));
    let half = Vec3::new(fix!(0.5), fix!(0.25), fix!(1.0));
    let id = locator_box(&mut world, BodyType::Kinematic, position, half);
    let turn = make_quat_from_axis_angle(VEC3_AXIS_Y, fix!(0.05));
    for q in [
        turn,
        Quat {
            v: mul_sv(-fix!(1.0), turn.v),
            s: -turn.s,
        },
    ] {
        body_set_transform(&mut world, id, position, unturned(POS_ZERO).q);
        let target = WorldTransform {
            p: at(fix!(1.1), fix!(1.9), fix!(3.05)),
            q,
        };
        body_set_target_transform(&mut world, id, target, TICK, true);
        step(&mut world, 1);
        assert_vec_near(body_get_position(&world, id), target.p, fix!(0.001));
        let ahead = rotate_vector(body_get_rotation(&world, id), VEC3_AXIS_Z);
        assert_vec_near(ahead, rotate_vector(turn, VEC3_AXIS_Z), fix!(0.001));
    }
}

#[test]
fn a_target_wakes_a_sleeping_body_only_when_it_is_far_enough_and_allowed() {
    let mut world = still_world();
    let id = locator_box(&mut world, BodyType::Kinematic, POS_ZERO, half_cube());
    assert!(sleeps_within_patience(&mut world, id));
    let near = unturned(along_x(fix!(0.0005)));
    let far = unturned(along_x(fix!(0.5)));
    body_set_target_transform(&mut world, id, near, TICK, true);
    assert!(!body_is_awake(&world, id));
    body_set_target_transform(&mut world, id, far, TICK, false);
    assert!(!body_is_awake(&world, id));
    body_set_target_transform(&mut world, id, far, Real::ZERO, true);
    assert!(!body_is_awake(&world, id));
    body_set_target_transform(&mut world, id, far, TICK, true);
    assert!(body_is_awake(&world, id));
    assert_near(
        body_get_linear_velocity(&world, id).x,
        fix!(0.5) / TICK,
        fix!(0.01),
    );
}

#[test]
fn a_moved_body_takes_its_bounds_along() {
    let mut world = still_world();
    let half = Vec3::new(fix!(2.0), fix!(0.5), fix!(0.5));
    let id = locator_box(&mut world, BodyType::Dynamic, POS_ZERO, half);
    let place = at(fix!(10.0), fix!(20.0), fix!(30.0));
    body_set_transform(&mut world, id, place, quarter_turn(VEC3_AXIS_Z).q);
    let bounds = body_compute_aabb(&world, id);
    let turned = Vec3::new(fix!(0.5), fix!(2.0), fix!(0.5));
    let margin = fix!(0.03);
    assert_vec_near(bounds.upper_bound, add(place, turned), margin);
    let low = add(place, mul_sv(-fix!(1.0), turned));
    assert_vec_near(bounds.lower_bound, low, margin);

    let empty = add_body(&mut world, BodyType::Static, place);
    let bounds = body_compute_aabb(&world, empty);
    assert_eq!((bounds.lower_bound, bounds.upper_bound), (place, place));

    create_sphere_shape(
        &mut world,
        id,
        &ShapeDef::default(),
        &ball(along_x(fix!(4.0)), fix!(0.5)),
    );
    let bounds = body_compute_aabb(&world, id);
    assert_near(bounds.upper_bound.y, fix!(24.5), margin);
}

#[test]
fn points_and_directions_turn_into_the_world_and_back() {
    let mut world = still_world();
    let def = BodyDef {
        type_: BodyType::Dynamic,
        position: at(fix!(1.0), fix!(2.0), fix!(3.0)),
        rotation: quarter_turn(VEC3_AXIS_Z).q,
        ..BodyDef::default()
    };
    let id = create_body(&mut world, &def);
    let center = along_x(fix!(1.0));
    body_set_mass_data(&mut world, id, mass_data(fix!(1.0), center, principal()));
    let point = Vec3::new(fix!(3.0), fix!(1.0), Real::ZERO);
    let placed = body_get_world_point(&world, id, point);
    let wanted = Vec3::new(Real::ZERO, fix!(5.0), fix!(3.0));
    assert_vec_near(placed, wanted, FEW_STEPS);
    let back = body_get_local_point(&world, id, placed);
    assert_vec_near(back, point, FEW_STEPS);
    let ahead = body_get_world_vector(&world, id, VEC3_AXIS_X);
    assert_vec_near(ahead, VEC3_AXIS_Y, FEW_STEPS);
    let back = body_get_local_vector(&world, id, ahead);
    assert_vec_near(back, VEC3_AXIS_X, FEW_STEPS);

    body_set_linear_velocity(&mut world, id, along_x(fix!(1.0)));
    let turning = Vec3::new(Real::ZERO, Real::ZERO, fix!(2.0));
    body_set_angular_velocity(&mut world, id, turning);
    let wanted = Vec3::new(-fix!(3.0), -fix!(2.0), Real::ZERO);
    let speed = body_get_local_point_velocity(&world, id, point);
    assert_vec_near(speed, wanted, FEW_STEPS);
    let speed = body_get_world_point_velocity(&world, id, placed);
    assert_vec_near(speed, wanted, FEW_STEPS);

    let fixed = add_body(&mut world, BodyType::Static, POS_ZERO);
    body_set_linear_velocity(&mut world, fixed, VEC3_ONE);
    body_set_angular_velocity(&mut world, fixed, VEC3_ONE);
    assert_eq!(body_get_linear_velocity(&world, fixed), VEC3_ZERO);
    assert_eq!(body_get_angular_velocity(&world, fixed), VEC3_ZERO);
    let speed = body_get_local_point_velocity(&world, fixed, point);
    assert_eq!(speed, VEC3_ZERO);
    let speed = body_get_world_point_velocity(&world, fixed, placed);
    assert_eq!(speed, VEC3_ZERO);
}

#[test]
fn a_force_beside_the_centre_pushes_and_turns_for_one_step() {
    let mut world = still_world();
    let id = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
    let sphere = make_diagonal_matrix(fix!(2.0), fix!(2.0), fix!(2.0));
    body_set_mass_data(&mut world, id, mass_data(fix!(4.0), VEC3_ZERO, sphere));
    let above = at(Real::ZERO, fix!(0.5), Real::ZERO);
    let force = along_x(fix!(240.0));
    body_apply_force(&mut world, id, force, above, true);
    step(&mut world, 1);
    assert_near(
        body_get_linear_velocity(&world, id).x,
        fix!(1.0),
        fix!(0.001),
    );
    assert_near(
        body_get_angular_velocity(&world, id).z,
        -fix!(1.0),
        fix!(0.001),
    );
    let speed = body_get_linear_velocity(&world, id);
    step(&mut world, 1);
    assert_eq!(body_get_linear_velocity(&world, id), speed);
}

#[test]
fn a_push_wakes_a_body_only_when_asked() {
    let push = along_x(fix!(3000.0));
    type Push = fn(&mut World, BodyId, Vec3, bool);
    let pushes: [Push; 6] = [
        |world, id, push, wake| body_apply_force(world, id, push, POS_ZERO, wake),
        body_apply_force_to_center,
        body_apply_torque,
        |world, id, push, wake| body_apply_linear_impulse(world, id, push, POS_ZERO, wake),
        body_apply_linear_impulse_to_center,
        body_apply_angular_impulse,
    ];
    for apply in pushes {
        let mut world = still_world();
        let id = cube_at(&mut world, Real::ZERO, Real::ZERO);
        assert!(sleeps_within_patience(&mut world, id));
        let before = body_get_transform(&world, id);
        apply(&mut world, id, push, false);
        assert!(!body_is_awake(&world, id));
        step(&mut world, 1);
        assert_eq!(body_get_transform(&world, id), before);
        apply(&mut world, id, push, true);
        assert!(body_is_awake(&world, id));
        step(&mut world, 1);
        assert_ne!(body_get_transform(&world, id), before);
    }
}

#[test]
fn a_speed_wakes_a_sleeping_body_and_no_speed_does_not() {
    type Set = fn(&mut World, BodyId, Vec3);
    for set in [
        body_set_linear_velocity as Set,
        body_set_angular_velocity as Set,
    ] {
        let mut world = still_world();
        let id = cube_at(&mut world, Real::ZERO, Real::ZERO);
        assert!(sleeps_within_patience(&mut world, id));
        set(&mut world, id, VEC3_ZERO);
        assert!(!body_is_awake(&world, id));
        set(&mut world, id, VEC3_ONE);
        assert!(body_is_awake(&world, id));
        assert!(!world.locked);
    }
}

#[test]
fn a_push_past_the_speed_limit_is_cut() {
    let mut world = World::new(&WorldDef {
        gravity: VEC3_ZERO,
        maximum_linear_speed: fix!(50.0),
        ..WorldDef::default()
    });
    let push = Vec3::new(fix!(60.0), fix!(80.0), Real::ZERO);
    let wanted = Vec3::new(fix!(30.0), fix!(40.0), Real::ZERO);
    for beside in [false, true] {
        let id = add_body(&mut world, BodyType::Dynamic, POS_ZERO);
        body_set_mass_data(&mut world, id, mass_data(fix!(1.0), VEC3_ZERO, principal()));
        if beside {
            body_apply_linear_impulse(&mut world, id, push, POS_ZERO, true);
        } else {
            body_apply_linear_impulse_to_center(&mut world, id, push, true);
        }
        assert_vec_near(body_get_linear_velocity(&world, id), wanted, fix!(0.01));
    }
}

#[test]
fn the_bullet_mark_survives_a_change_of_locks() {
    let mut world = world_with_gravity();
    for starts_as_bullet in [false, true] {
        let def = BodyDef {
            is_bullet: starts_as_bullet,
            ..fast_def(POS_ZERO, VEC3_ZERO)
        };
        let id = create_body(&mut world, &def);
        assert_eq!(body_is_bullet(&world, id), starts_as_bullet);
        body_set_bullet(&mut world, id, !starts_as_bullet);
        assert_eq!(body_is_bullet(&world, id), !starts_as_bullet);
        let locks = MotionLocks {
            linear_x: true,
            ..MotionLocks::default()
        };
        body_set_motion_locks(&mut world, id, locks);
        assert_eq!(body_is_bullet(&world, id), !starts_as_bullet);
    }
}

#[test]
fn sleep_and_recycling_can_be_switched_per_body() {
    let mut world = world_with_gravity();
    let def = BodyDef {
        enable_sleep: false,
        enable_contact_recycling: false,
        ..fast_def(POS_ZERO, VEC3_ZERO)
    };
    let id = create_body(&mut world, &def);
    assert!(!body_is_sleep_enabled(&world, id));
    body_enable_sleep(&mut world, id, true);
    assert!(body_is_sleep_enabled(&world, id));
    body_enable_sleep(&mut world, id, true);
    assert!(!world.locked);
    assert!(!body_is_contact_recycling_enabled(&world, id));
    body_enable_contact_recycling(&mut world, id, true);
    assert!(body_is_contact_recycling_enabled(&world, id));
    step(&mut world, 1);
    assert!(sleeps_within_patience(&mut world, id));
    body_enable_sleep(&mut world, id, false);
    assert!(body_is_awake(&world, id));

    body_set_sleep_threshold(&mut world, id, fix!(0.2));
    assert_eq!(body_get_sleep_threshold(&world, id), fix!(0.2));
    body_set_safety_factor(&mut world, id, fix!(0.1));
    assert_eq!(body_get_safety_factor(&world, id), fix!(0.1));
}

fn valid_caches(world: &World, id: BodyId) -> i32 {
    let mut count = 0;
    let mut key = organised(world, id).head_contact_key;
    while key != NULL_INDEX {
        let contact = &world.contacts[(key >> 1) as usize];
        count += i32::from(contact.flags & contact_flags::RELATIVE_TRANSFORM_VALID != 0);
        key = contact.edges[(key & 1) as usize].next_key;
    }
    count
}

#[test]
fn new_mass_data_drops_the_kept_contacts() {
    let mut world = still_world();
    let def = weightless_def();
    let (first, _) = add_box(&mut world, BodyType::Dynamic, POS_ZERO, half_cube(), &def);
    let beside = along_x(fix!(0.9));
    add_box(&mut world, BodyType::Dynamic, beside, half_cube(), &def);
    step(&mut world, 2);
    assert!(valid_caches(&world, first) > 0);
    let mut data = body_get_mass_data(&world, first);
    data.center = Vec3::new(fix!(0.25), fix!(0.25), Real::ZERO);
    body_set_mass_data(&mut world, first, data);
    assert_eq!(valid_caches(&world, first), 0);
    step(&mut world, 2);
    assert!(valid_caches(&world, first) > 0);
    let above = Vec3::new(Real::ZERO, fix!(0.4), Real::ZERO);
    create_sphere_shape(&mut world, first, &def, &ball(above, fix!(0.1)));
    assert_eq!(valid_caches(&world, first), 0);
}

#[test]
fn a_body_lists_what_hangs_on_it() {
    let mut world = still_world();
    let def = BodyDef {
        name: "crate".to_string(),
        user_data: 9,
        ..fast_def(POS_ZERO, VEC3_ZERO)
    };
    let id = create_body(&mut world, &def);
    assert_eq!(body_get_name(&world, id), "crate");
    body_set_name(&mut world, id, "barrel");
    assert_eq!(body_get_name(&world, id), "barrel");
    assert_eq!(body_get_user_data(&world, id), 9);
    body_set_user_data(&mut world, id, 11);
    assert_eq!(body_get_user_data(&world, id), 11);

    let plain = ShapeDef::default();
    let sphere = ball(VEC3_ZERO, fix!(0.5));
    let first = create_sphere_shape(&mut world, id, &plain, &sphere);
    let second = create_sphere_shape(&mut world, id, &plain, &sphere);
    assert_eq!(body_get_shape_count(&world, id), 2);
    assert_eq!(body_get_shapes(&world, id, 8), [second, first]);
    assert_eq!(body_get_shapes(&world, id, 1), [second]);
    body_enable_hit_events(&mut world, id, true);
    assert!(shape::shape_are_hit_events_enabled(&world, first));
    assert!(shape::shape_are_hit_events_enabled(&world, second));

    let (other, _) = add_box(
        &mut world,
        BodyType::Dynamic,
        along_x(fix!(0.9)),
        half_cube(),
        &plain,
    );
    step(&mut world, 1);
    assert_eq!(body_get_contact_capacity(&world, id), 2);
    let touching = body_get_contact_data(&world, id, 8);
    assert_eq!(touching.len(), 2);
    assert!(touching.iter().all(|contact| !contact.manifolds.is_empty()));
    assert_eq!(body_get_contact_data(&world, id, 1).len(), 1);

    let mut joint_def = SphericalJointDef::default();
    joint_def.base.body_id_a = id;
    joint_def.base.body_id_b = other;
    let joint_id = joint::create_spherical_joint(&mut world, &joint_def);
    for body_id in [id, other] {
        assert_eq!(body_get_joint_count(&world, body_id), 1);
        assert_eq!(body_get_joints(&world, body_id, 4), [joint_id]);
    }
    assert!(!should_bodies_collide(
        &world,
        id.index1 - 1,
        other.index1 - 1
    ));
}

#[test]
fn a_jointed_body_can_change_type_and_be_put_away() {
    let mut world = world_with_gravity();
    let first = cube_at(&mut world, Real::ZERO, Real::ZERO);
    let second = cube_at(&mut world, fix!(3.0), Real::ZERO);
    let mut def = SphericalJointDef::default();
    def.base.body_id_a = first;
    def.base.body_id_b = second;
    def.base.local_frame_b.p = along_x(-fix!(3.0));
    joint::create_spherical_joint(&mut world, &def);
    body_set_type(&mut world, first, BodyType::Static);
    step(&mut world, 60);
    let gap = |world: &World| {
        let from = body_get_position(world, first);
        let to = body_get_position(world, second);
        to_f64(distance_of(from, to))
    };
    assert!((gap(&world) - 3.0).abs() < 0.02);
    assert_eq!(body_get_position(&world, first), POS_ZERO);

    body_disable(&mut world, first);
    step(&mut world, 30);
    assert!(gap(&world) > 3.5);
    body_set_type(&mut world, first, BodyType::Kinematic);
    body_enable(&mut world, first);
    step(&mut world, 120);
    assert!((gap(&world) - 3.0).abs() < 0.1, "{}", gap(&world));
    assert_eq!(body_get_position(&world, first), POS_ZERO);
    body_set_type(&mut world, first, BodyType::Dynamic);
    step(&mut world, 60);
    assert!((gap(&world) - 3.0).abs() < 0.1);
    assert_ne!(body_get_position(&world, first), POS_ZERO);
}

fn distance_of(from: Pos, to: Pos) -> Real {
    tickora_solver::math_functions::length(tickora_solver::math_functions::sub_pos(to, from))
}

#[test]
fn a_body_with_a_height_field_keeps_its_type_and_the_world_stays_open() {
    let mut world = world_with_gravity();
    let id = add_body(&mut world, BodyType::Static, POS_ZERO);
    let field = tickora_solver::height_field::create_grid(4, 4, VEC3_ONE, false);
    shape::create_height_field_shape(&mut world, id, &ShapeDef::default(), &field);
    body_set_type(&mut world, id, BodyType::Dynamic);
    assert_eq!(body_get_type(&world, id), BodyType::Static);
    assert!(!world.locked);
}

fn query_body(world: &mut World) -> BodyId {
    add_body(world, BodyType::Static, POS_ZERO)
}

fn cast_ray(
    world: &World,
    id: BodyId,
    from: Pos,
    way: Vec3,
    place: WorldTransform,
) -> BodyCastResult {
    let filter = default_query_filter();
    body_cast_ray(world, id, from, way, &filter, fix!(1.0), place)
}

#[test]
fn a_ray_meets_a_body_where_it_is_said_to_be() {
    let mut world = world_with_gravity();
    let id = query_body(&mut world);
    let def = ShapeDef::default();
    let near = create_sphere_shape(&mut world, id, &def, &ball(VEC3_ZERO, fix!(1.0)));
    let beside = unturned(along_x(fix!(5.0)));
    let hit = cast_ray(&world, id, POS_ZERO, along_x(fix!(10.0)), beside);
    assert!(hit.hit && hit.shape_id == near);
    assert_near(hit.fraction, fix!(0.4), FEW_STEPS);
    assert_vec_near(hit.normal, along_x(-fix!(1.0)), FEW_STEPS);
    assert_vec_near(hit.point, along_x(fix!(4.0)), fix!(0.0001));
    let up = Vec3::new(Real::ZERO, fix!(10.0), Real::ZERO);
    assert!(!cast_ray(&world, id, POS_ZERO, up, beside).hit);

    let far = ball(along_x(fix!(4.0)), fix!(1.0));
    create_sphere_shape(&mut world, id, &def, &far);
    let here = unturned(POS_ZERO);
    let from = along_x(-fix!(5.0));
    let hit = cast_ray(&world, id, from, along_x(fix!(10.0)), here);
    assert!(hit.hit && hit.shape_id == near);
    assert_near(hit.fraction, fix!(0.4), FEW_STEPS);
    let mut filter = default_query_filter();
    filter.mask_bits = 0;
    let way = along_x(fix!(10.0));
    let hidden = body_cast_ray(&world, id, from, way, &filter, fix!(1.0), here);
    assert!(!hidden.hit);
}

#[test]
fn a_ray_meets_a_turned_body() {
    let mut world = world_with_gravity();
    let id = query_body(&mut world);
    let above = ball(Vec3::new(Real::ZERO, fix!(2.0), Real::ZERO), fix!(0.5));
    create_sphere_shape(&mut world, id, &ShapeDef::default(), &above);
    let way = along_x(-fix!(4.0));
    let hit = cast_ray(&world, id, POS_ZERO, way, quarter_turn(VEC3_AXIS_Z));
    assert!(hit.hit);
    assert_near(hit.fraction, fix!(0.375), FEW_STEPS);
    assert_near(hit.normal.x, fix!(1.0), FEW_STEPS);
    assert_near(hit.point.x, -fix!(1.5), fix!(0.0001));
}

#[test]
fn a_cast_ball_meets_a_body_where_it_is_said_to_be() {
    let mut world = world_with_gravity();
    let id = query_body(&mut world);
    let def = ShapeDef::default();
    create_hull_shape(&mut world, id, &def, &hull::make_cube_hull(fix!(1.0)).base);
    let proxy = distance::make_proxy(&[VEC3_ZERO], fix!(0.5));
    let filter = default_query_filter();
    let place = unturned(along_x(fix!(5.0)));
    let cast = |way| {
        body_cast_shape(
            &world,
            id,
            POS_ZERO,
            &proxy,
            way,
            &filter,
            fix!(1.0),
            false,
            place,
        )
    };
    let hit = cast(along_x(fix!(10.0)));
    assert!(hit.hit);
    assert_near(hit.fraction, fix!(0.35), fix!(0.01));
    assert_near(hit.normal.x, -fix!(1.0), fix!(0.0001));
    assert_near(hit.point.x, fix!(4.0), fix!(0.001));
    assert!(!cast(Vec3::new(Real::ZERO, fix!(10.0), Real::ZERO)).hit);
}

#[test]
fn a_cast_ball_meets_a_turned_body() {
    let mut world = world_with_gravity();
    let id = query_body(&mut world);
    let above = ball(Vec3::new(Real::ZERO, fix!(2.0), Real::ZERO), fix!(1.0));
    create_sphere_shape(&mut world, id, &ShapeDef::default(), &above);
    let hit = body_cast_shape(
        &world,
        id,
        POS_ZERO,
        &distance::make_proxy(&[VEC3_ZERO], fix!(0.5)),
        along_x(-fix!(4.0)),
        &default_query_filter(),
        fix!(1.0),
        false,
        quarter_turn(VEC3_AXIS_Z),
    );
    assert!(hit.hit);
    assert_near(hit.fraction, fix!(0.125), fix!(0.01));
    assert_near(hit.normal.x, fix!(1.0), fix!(0.0001));
    assert_near(hit.point.x, -fix!(1.0), fix!(0.001));
}

#[test]
fn an_overlap_follows_the_place_and_the_filter() {
    let mut world = world_with_gravity();
    let id = query_body(&mut world);
    let def = ShapeDef::default();
    create_hull_shape(&mut world, id, &def, &hull::make_cube_hull(fix!(1.0)).base);
    let proxy = distance::make_proxy(&[VEC3_ZERO], fix!(0.5));
    let filter = default_query_filter();
    let mut closed = default_query_filter();
    closed.mask_bits = 0;
    for (from, place, filter, wanted) in [
        (fix!(5.0), fix!(5.0), &filter, true),
        (fix!(20.0), fix!(5.0), &filter, false),
        (Real::ZERO, Real::ZERO, &filter, true),
        (Real::ZERO, fix!(20.0), &filter, false),
        (Real::ZERO, Real::ZERO, &closed, false),
    ] {
        let from = along_x(from);
        let place = unturned(along_x(place));
        let found = body_overlap_shape(&world, id, from, &proxy, filter, place);
        assert_eq!(found, wanted);
    }
}

fn collide(
    world: &World,
    id: BodyId,
    room: usize,
    mover: &Capsule,
    place: WorldTransform,
) -> Vec<BodyPlaneResult> {
    let mut planes = vec![BodyPlaneResult::default(); room];
    let filter = default_query_filter();
    let count = body_collide_mover(world, id, &mut planes, POS_ZERO, mover, &filter, place);
    planes.truncate(count as usize);
    planes
}

fn lying_mover(half: Real, y: Real, z: Real) -> Capsule {
    Capsule {
        center1: Vec3::new(-half, y, z),
        center2: Vec3::new(half, y, z),
        radius: fix!(0.2),
    }
}

#[test]
fn a_mover_gets_the_planes_it_touches() {
    let mut world = world_with_gravity();
    let id = query_body(&mut world);
    let def = ShapeDef::default();
    create_hull_shape(&mut world, id, &def, &hull::make_cube_hull(fix!(0.5)).base);
    let here = unturned(POS_ZERO);
    let over = lying_mover(fix!(0.3), fix!(0.6), Real::ZERO);
    let planes = collide(&world, id, 4, &over, here);
    assert_eq!(planes.len(), 1);
    assert!(planes[0].result.plane.normal.y > fix!(0.99));
    assert_near(planes[0].result.plane.offset, fix!(0.1), fix!(0.0001));

    let away = lying_mover(fix!(0.3), fix!(5.0), Real::ZERO);
    assert!(collide(&world, id, 4, &away, here).is_empty());

    let front = lying_mover(fix!(0.3), Real::ZERO, fix!(0.6));
    let planes = collide(&world, id, 4, &front, quarter_turn(VEC3_AXIS_X));
    assert_eq!(planes.len(), 1);
    assert!(planes[0].result.plane.normal.z > fix!(0.99));
    assert_near(planes[0].result.plane.offset, fix!(0.1), fix!(0.0001));

    let pair = query_body(&mut world);
    for x in [-fix!(0.4), fix!(0.4)] {
        let sphere = ball(Vec3::new(x, fix!(0.6), Real::ZERO), fix!(0.5));
        create_sphere_shape(&mut world, pair, &def, &sphere);
    }
    let under = lying_mover(fix!(1.0), Real::ZERO, Real::ZERO);
    for (room, wanted) in [(0, 0), (1, 1), (4, 2)] {
        assert_eq!(collide(&world, pair, room, &under, here).len(), wanted);
    }
}

fn sweep_mover(
    world: &World,
    id: BodyId,
    from: Pos,
    way: Vec3,
    places: [WorldTransform; 2],
) -> BodyToiResult {
    let mover = Capsule {
        center1: VEC3_ZERO,
        center2: VEC3_AXIS_Y,
        radius: fix!(0.25),
    };
    let filter = default_query_filter();
    body_time_of_impact_mover(world, id, from, &mover, way, &filter, places[0], places[1])
}

#[test]
fn a_moving_mover_is_stopped_by_a_body() {
    let mut world = world_with_gravity();
    let id = query_body(&mut world);
    let def = ShapeDef::default();
    let cube = create_hull_shape(&mut world, id, &def, &hull::make_cube_hull(fix!(0.5)).base);
    let ahead = [unturned(along_x(fix!(5.0))); 2];
    let way = along_x(fix!(10.0));
    let hit = sweep_mover(&world, id, POS_ZERO, way, ahead);
    assert_near(hit.fraction, fix!(0.425), fix!(0.01));
    assert_near(hit.normal.x, -fix!(1.0), fix!(0.001));
    assert_eq!(hit.shape_id, cube);

    let up = Vec3::new(Real::ZERO, fix!(10.0), Real::ZERO);
    let inside = [unturned(POS_ZERO); 2];
    for (way, places) in [(up, ahead), (way, inside)] {
        let miss = sweep_mover(&world, id, POS_ZERO, way, places);
        assert_eq!(miss.fraction, fix!(1.0));
        assert_eq!(miss.shape_id, ShapeId::default());
    }

    let from = at(fix!(1000000.0), -fix!(2000000.0), fix!(500000.0));
    let ahead = [unturned(add(from, along_x(fix!(5.0)))); 2];
    let hit = sweep_mover(&world, id, from, way, ahead);
    assert_near(hit.fraction, fix!(0.425), fix!(0.01));
    assert_near(hit.normal.x, -fix!(1.0), fix!(0.001));
    assert_near(hit.point.x - from.x, fix!(4.4), fix!(0.5));
}

#[test]
fn a_moving_mover_finds_the_nearest_shape_in_any_order() {
    let mut world = world_with_gravity();
    let def = ShapeDef::default();
    let near = ball(along_x(fix!(5.0)), fix!(0.5));
    let far = ball(along_x(fix!(9.0)), fix!(0.5));
    let aside = ball(Vec3::new(fix!(5.0), Real::ZERO, fix!(20.0)), fix!(0.5));
    let here = [unturned(POS_ZERO); 2];
    for order in [[near, far], [far, near], [aside, near], [near, aside]] {
        let id = query_body(&mut world);
        let ids = order.map(|sphere| create_sphere_shape(&mut world, id, &def, &sphere));
        let wanted = ids[order.iter().position(|sphere| *sphere == near).unwrap()];
        let hit = sweep_mover(&world, id, POS_ZERO, along_x(fix!(10.0)), here);
        assert_near(hit.fraction, fix!(0.425), fix!(0.01));
        assert_eq!(hit.shape_id, wanted);
    }
}

#[test]
fn a_turning_bar_reaches_a_standing_mover() {
    let mut world = world_with_gravity();
    let id = query_body(&mut world);
    let bar = hull::make_box_hull(fix!(2.0), fix!(0.25), fix!(0.25));
    create_hull_shape(&mut world, id, &ShapeDef::default(), &bar.base);
    let from = at(Real::ZERO, Real::ZERO, fix!(2.1));
    let start = unturned(POS_ZERO);
    let turning = [start, quarter_turn(VEC3_AXIS_Y)];
    let hit = sweep_mover(&world, id, from, VEC3_ZERO, turning);
    assert!(Real::ZERO < hit.fraction && hit.fraction < fix!(1.0));
    let still = sweep_mover(&world, id, from, VEC3_ZERO, [start; 2]);
    assert_eq!(still.fraction, fix!(1.0));
    assert_eq!(still.shape_id, ShapeId::default());
}

#[test]
fn the_closest_point_is_on_the_nearest_round_or_flat_shape() {
    let mut world = still_world();
    let id = add_body(&mut world, BodyType::Static, along_x(fix!(10.0)));
    let target = Vec3::new(fix!(5.0), Real::ZERO, Real::ZERO);
    let (away, point) = body_get_closest_point(&world, id, target);
    assert_eq!((away, point), (Real::MAX, along_x(fix!(10.0))));
    let def = ShapeDef::default();
    let cube = hull::make_cube_hull(fix!(1.0));
    let far = ball(along_x(fix!(4.0)), fix!(0.5));
    for cube_first in [true, false] {
        let id = add_body(&mut world, BodyType::Static, along_x(fix!(10.0)));
        if cube_first {
            create_hull_shape(&mut world, id, &def, &cube.base);
            create_sphere_shape(&mut world, id, &def, &far);
        } else {
            create_sphere_shape(&mut world, id, &def, &far);
            create_hull_shape(&mut world, id, &def, &cube.base);
        }
        let (away, point) = body_get_closest_point(&world, id, target);
        assert_near(away, fix!(4.0), FEW_STEPS);
        assert_near(point.x, fix!(9.0), FEW_STEPS);
    }
}

#[test]
fn soft_numbers_follow_their_formulas() {
    let none = make_soft(Real::ZERO, fix!(1.0), fix!(0.01));
    assert_eq!(none, Softness::default());
    for (hertz, damping, h) in [(30.0, 10.0, 1.0 / 240.0), (60.0, 2.0, 1.0 / 240.0)] {
        let given = [hertz, damping, h].map(common::from_f64);
        let soft = make_soft(given[0], given[1], given[2]);
        let h = to_f64(given[2]);
        let omega = 2.0 * std::f64::consts::PI * hertz;
        let a1 = 2.0 * damping + h * omega;
        let a2 = h * omega * a1;
        assert!((to_f64(soft.bias_rate) - omega / a1).abs() < 0.001);
        assert!((to_f64(soft.mass_scale) - a2 / (1.0 + a2)).abs() < 0.0002);
        assert!((to_f64(soft.impulse_scale) - 1.0 / (1.0 + a2)).abs() < 0.0002);
    }
}

#[test]
fn definitions_start_with_the_values_of_the_c() {
    let body = default_body_def();
    assert_eq!(body.type_, BodyType::Static);
    let numbers = [body.sleep_threshold, body.safety_factor, body.gravity_scale];
    assert_eq!(numbers.map(Real::raw), [3277, 32768, 65536]);
    assert!(body.enable_sleep && body.is_awake && body.is_enabled);
    assert!(body.enable_contact_recycling && !body.is_bullet && !body.allow_fast_rotation);

    let shape = default_shape_def();
    let material = shape.base_material;
    let numbers = [shape.density, shape.explosion_scale, material.friction];
    assert_eq!(numbers.map(Real::raw), [65536000, 65536, 39322]);
    assert!(shape.update_body_mass && shape.invoke_contact_creation);
    assert!(shape.enable_speculative_contact && !shape.is_sensor);
    assert_eq!(shape.filter, default_filter());

    let world = default_world_def();
    let numbers = [
        world.gravity.y,
        world.hit_event_threshold,
        world.restitution_threshold,
        world.contact_speed,
        world.contact_hertz,
        world.contact_damping_ratio,
        world.maximum_linear_speed,
    ];
    let wanted = [-10, 1, 1, 3, 30, 10, 400].map(|value| value * 65536);
    assert_eq!(numbers.map(Real::raw), wanted);
    assert_eq!(world.restitution_iterations, 2);
    assert!(world.enable_sleep && world.enable_continuous);
    assert!(!world.enable_restitution_propagation);

    let explosion = default_explosion_def();
    assert_eq!(explosion.mask_bits, shape.filter.mask_bits);
}

#[test]
fn joint_definitions_start_with_the_values_of_the_c() {
    let distance = default_distance_joint_def();
    assert_eq!(distance.length, fix!(1.0));
    assert_eq!(distance.max_length, constants::huge());
    assert_eq!(distance.lower_spring_force, -Real::MAX);
    assert_eq!(distance.upper_spring_force, Real::MAX);
    let parallel = default_parallel_joint_def();
    let numbers = [parallel.hertz, parallel.damping_ratio, parallel.max_torque];
    assert_eq!(numbers, [fix!(1.0), fix!(1.0), Real::MAX]);
    for base in [
        distance.base,
        parallel.base,
        default_motor_joint_def().base,
        default_filter_joint_def().base,
        default_prismatic_joint_def().base,
        default_revolute_joint_def().base,
        default_spherical_joint_def().base,
        default_weld_joint_def().base,
    ] {
        assert_eq!(base.constraint_hertz, fix!(60.0));
        assert_eq!(base.constraint_damping_ratio, fix!(2.0));
        assert_eq!(base.force_threshold, Real::MAX);
        assert_eq!(base.torque_threshold, Real::MAX);
        assert!(!base.collide_connected);
    }
    let spherical = default_spherical_joint_def();
    assert_eq!(spherical.target_rotation, unturned(POS_ZERO).q);
}

fn two_cubes_apart(world: &mut World) -> [BodyId; 2] {
    [Real::ZERO, fix!(5.0)].map(|x| cube_at(world, x, Real::ZERO))
}

fn sleep_marks(world: &World) -> Vec<(BodyId, bool)> {
    world::world_get_body_events(world)
        .iter()
        .map(|event| (event.body_id, event.fell_asleep))
        .collect()
}

#[test]
fn a_body_put_to_sleep_marks_its_own_move_event() {
    let mut world = still_world();
    let [first, second] = two_cubes_apart(&mut world);
    step(&mut world, 1);
    body_set_awake(&mut world, second, false);
    assert_eq!(sleep_marks(&world), [(first, false), (second, true)]);
}

#[test]
fn a_body_can_be_put_to_sleep_after_a_step_without_time() {
    let mut world = still_world();
    let id = cube_at(&mut world, Real::ZERO, Real::ZERO);
    step(&mut world, 1);
    world.step(Real::ZERO, SUB_STEPS);
    body_set_awake(&mut world, id, false);
    assert!(!body_is_awake(&world, id));
    assert_eq!(sleep_marks(&world), []);
}

#[test]
fn a_body_that_missed_a_step_marks_no_other_body_when_put_to_sleep() {
    for missing in [0, 1] {
        let mut world = still_world();
        let ids = two_cubes_apart(&mut world);
        step(&mut world, 1);
        body_disable(&mut world, ids[missing]);
        step(&mut world, 1);
        body_enable(&mut world, ids[missing]);
        body_set_awake(&mut world, ids[missing], false);
        assert!(!body_is_awake(&world, ids[missing]));
        assert_eq!(sleep_marks(&world), [(ids[1 - missing], false)]);
    }
}

#[test]
fn a_post_can_change_type_while_one_of_its_two_balls_sleeps() {
    for sleeper in 0..2 {
        let mut world = still_world();
        let post = add_body(&mut world, BodyType::Static, POS_ZERO);
        let balls = [fix!(2.0), -fix!(2.0)].map(|x| {
            let id = add_body(&mut world, BodyType::Dynamic, along_x(x));
            create_sphere_shape(
                &mut world,
                id,
                &weightless_def(),
                &ball(VEC3_ZERO, fix!(0.5)),
            );
            let mut def = default_weld_joint_def();
            def.base.body_id_a = post;
            def.base.body_id_b = id;
            def.base.local_frame_a.p = along_x(x);
            joint::create_weld_joint(&mut world, &def);
            id
        });
        body_set_awake(&mut world, balls[sleeper], false);
        assert!(!body_is_awake(&world, balls[sleeper]));
        assert!(body_is_awake(&world, balls[1 - sleeper]));

        body_set_type(&mut world, post, BodyType::Kinematic);
        assert!(balls.iter().all(|&id| body_is_awake(&world, id)));
        body_set_linear_velocity(&mut world, post, along_x(fix!(1.0)));
        step(&mut world, 60);
        for (id, x) in balls.into_iter().zip([3.0, -1.0]) {
            assert!((to_f64(body_get_position(&world, id).x) - x).abs() < 0.05);
        }
    }
}

fn welded_to_a_post_from(place: Pos, turn: Quat) -> (World, BodyId) {
    let mut world = still_world();
    let post = add_body(&mut world, BodyType::Static, POS_ZERO);
    let id = cube_at(&mut world, Real::ZERO, Real::ZERO);
    body_set_transform(&mut world, id, place, turn);
    let mut def = default_weld_joint_def();
    def.base.body_id_a = post;
    def.base.body_id_b = id;
    joint::create_weld_joint(&mut world, &def);
    (world, id)
}

fn assert_kept_awake_by_the_way_it_went(place: Pos, turn: Quat) {
    let half_a_tick_rate = fix!(30.0);
    let edge_from_middle = fix!(0.70710678);
    let (mut world, id) = welded_to_a_post_from(place, turn);
    step(&mut world, 1);
    let moved = length(sub_pos(body_get_position(&world, id), place));
    let turned = fix!(2.0) * inv_mul_quat(body_get_rotation(&world, id), turn).v.z.abs();
    let speed = half_a_tick_rate * (moved + turned * edge_from_middle);
    assert!(speed > fix!(1.0));
    assert!(length(body_get_linear_velocity(&world, id)) < fix!(0.01));
    assert!(length(body_get_angular_velocity(&world, id)) < fix!(0.01));
    assert_near(organised(&world, id).sleep_velocity, speed, fix!(0.01));

    let (mut world, id) = welded_to_a_post_from(place, turn);
    body_set_sleep_threshold(&mut world, id, fix!(0.75) * speed);
    step(&mut world, 1);
    assert_eq!(organised(&world, id).sleep_time, Real::ZERO);
}

#[test]
fn a_body_pulled_back_without_speed_stays_awake() {
    assert_kept_awake_by_the_way_it_went(along_x(fix!(0.3)), QUAT_IDENTITY);
}

#[test]
fn a_body_turned_back_without_speed_stays_awake() {
    let turn = make_quat_from_axis_angle(VEC3_AXIS_Z, fix!(0.5));
    assert_kept_awake_by_the_way_it_went(POS_ZERO, turn);
}

#[test]
fn of_two_equally_tired_islands_the_later_one_is_split_and_sleeps_first() {
    let mut world = still_world();
    let pairs = [Real::ZERO, fix!(10.0)].map(|x| {
        let ids = [x, x + fix!(3.0)].map(|x| cube_at(&mut world, x, Real::ZERO));
        let mut def = default_weld_joint_def();
        def.base.body_id_a = ids[0];
        def.base.body_id_b = ids[1];
        def.base.local_frame_a.p = along_x(fix!(3.0));
        let joint = joint::create_weld_joint(&mut world, &def);
        (ids[0], joint)
    });
    step(&mut world, 1);
    let islands = pairs.map(|(id, _)| organised(&world, id).island_id);
    let later = usize::from(islands[1] > islands[0]);
    for (_, joint) in pairs {
        joint::destroy_joint(&mut world, joint, false);
    }
    while pairs.iter().all(|(id, _)| body_is_awake(&world, *id)) {
        step(&mut world, 1);
    }
    assert!(!body_is_awake(&world, pairs[later].0));
    assert!(body_is_awake(&world, pairs[1 - later].0));
}
