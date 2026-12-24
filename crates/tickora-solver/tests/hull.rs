mod common;

use common::{SEED, from_f64, random_raw, to_f64};
use std::sync::Arc;
use tickora_solver::constants::MAX_HULL_VERTICES;
use tickora_solver::distance::{CastOutput, make_proxy};
use tickora_solver::fix;
use tickora_solver::geometry::{Capsule, PlaneResult, RayCastInput, ShapeCastInput};
use tickora_solver::hull::{
    BoxHull, HullData, HullDatabase, Point2D, clone_and_transform_hull, clone_hull,
    collide_mover_and_hull, compare_hull_data, compute_hull_aabb, compute_hull_extent,
    compute_hull_mass, compute_hull_projected_area, compute_swept_hull_aabb, create_complex_hull,
    create_complex_hull_seeded, create_cone, create_cylinder, create_hull, create_rock,
    find_hull_support_face, find_hull_support_vertex, get_hull_planes, hull_2d, is_valid_hull,
    make_box_hull, make_cube_hull, make_offset_box_hull, make_scaled_box_hull,
    make_transformed_box_hull, overlap_hull, ray_cast_hull, scale_box, shape_cast_hull,
    simplify_hull_2d,
};
use tickora_solver::math_functions::{
    Matrix3, PI, QUAT_IDENTITY, Quat, TRANSFORM_IDENTITY, Transform, VEC3_AXIS_X, VEC3_AXIS_Y,
    VEC3_AXIS_Z, VEC3_ZERO, Vec2, Vec3, aabb_contains, aabb_union, add,
    compute_quat_between_unit_vectors, cross, dot, make_aabb, mul_sv, neg, normalize,
    plane_separation, rotate_vector, sub, sub_mm, transform_point,
};
use tickora_solver::real::Real;
use tickora_solver::trig::{cos, sin};

const EIGHT_STEPS: Real = Real::from_raw(8);
const ZERO: Real = Real::ZERO;
const ONE: Real = Real::ONE;
const LINEAR_SLOP: Real = fix!(0.005);
const OVERLAP_SLOP: Real = fix!(0.0005);
const CORNER_SIGNS: [[i64; 3]; 8] = [
    [1, 1, 1],
    [-1, 1, 1],
    [-1, -1, 1],
    [1, -1, 1],
    [1, 1, -1],
    [-1, 1, -1],
    [-1, -1, -1],
    [1, -1, -1],
];

fn metres(x: i64, y: i64, z: i64) -> Vec3 {
    Vec3::new(Real::from_int(x), Real::from_int(y), Real::from_int(z))
}

fn steps(x: i64, y: i64, z: i64) -> Vec3 {
    Vec3::new(Real::from_raw(x), Real::from_raw(y), Real::from_raw(z))
}

fn box_corners(half: Vec3) -> Vec<Vec3> {
    CORNER_SIGNS
        .iter()
        .map(|&[x, y, z]| {
            Vec3::new(
                Real::from_int(x) * half.x,
                Real::from_int(y) * half.y,
                Real::from_int(z) * half.z,
            )
        })
        .collect()
}

fn cube_corners() -> Vec<Vec3> {
    box_corners(metres(1, 1, 1))
}

fn turn(axis: Vec3, radians: f64) -> Quat {
    let half = 0.5 * radians;
    Quat::new(mul_sv(from_f64(half.sin()), axis), from_f64(half.cos()))
}

#[track_caller]
fn assert_small(value: Real, tolerance: Real) {
    assert!(value.abs() <= tolerance, "{value:?} above {tolerance:?}");
}

#[track_caller]
fn assert_near(a: Vec3, b: Vec3, tolerance: Real) {
    assert_small(a.x - b.x, tolerance);
    assert_small(a.y - b.y, tolerance);
    assert_small(a.z - b.z, tolerance);
}

#[track_caller]
fn assert_same_inertia(a: Matrix3, b: Matrix3, tolerance: Real) {
    let difference = sub_mm(a, b);
    assert_near(difference.cx, VEC3_ZERO, tolerance);
    assert_near(difference.cy, VEC3_ZERO, tolerance);
    assert_near(difference.cz, VEC3_ZERO, tolerance);
}

#[track_caller]
fn assert_counts(hull: &HullData, vertices: i32, edges: i32, faces: i32) {
    assert_eq!(
        (hull.vertex_count, hull.edge_count, hull.face_count),
        (vertices, edges, faces)
    );
    assert!(is_valid_hull(hull));
}

#[track_caller]
fn assert_is_unit_cube(hull: &HullData) {
    assert_counts(hull, 8, 24, 6);
    let wanted = make_box_hull(ONE, ONE, ONE).base;
    let loose = fix!(2e-3);
    assert_small(hull.volume - wanted.volume, fix!(1e-4));
    assert_small(hull.surface_area - wanted.surface_area, fix!(1e-4));
    assert_small(hull.inner_radius - wanted.inner_radius, loose);
    assert_near(hull.center, wanted.center, loose);
    assert_near(hull.aabb.lower_bound, metres(-1, -1, -1), EIGHT_STEPS);
    assert_near(hull.aabb.upper_bound, metres(1, 1, 1), EIGHT_STEPS);
    assert_same_inertia(hull.central_inertia, wanted.central_inertia, loose);
}

#[test]
fn eight_corners_give_a_cube() {
    assert_is_unit_cube(&create_hull(&cube_corners(), 8).unwrap());
}

#[test]
fn a_corner_tetrahedron_has_the_right_size() {
    let points = [VEC3_ZERO, metres(1, 0, 0), metres(0, 1, 0), metres(0, 0, 1)];
    let hull = create_hull(&points, 4).unwrap();
    assert_counts(&hull, 4, 12, 4);
    let root = fix!(3.0).sqrt();
    assert_small(hull.volume - ONE / fix!(6.0), EIGHT_STEPS);
    let surface = fix!(1.5) + fix!(0.5) * root;
    assert_small(hull.surface_area - surface, EIGHT_STEPS);
    assert_small(hull.inner_radius - fix!(0.25) / root, EIGHT_STEPS);
    let quarter = Vec3::new(fix!(0.25), fix!(0.25), fix!(0.25));
    assert_near(hull.center, quarter, EIGHT_STEPS);
    assert_near(hull.aabb.lower_bound, VEC3_ZERO, EIGHT_STEPS);
    assert_near(hull.aabb.upper_bound, metres(1, 1, 1), EIGHT_STEPS);
}

#[test]
fn the_same_points_give_the_same_bytes() {
    let first = create_hull(&cube_corners(), 8).unwrap();
    let second = create_hull(&cube_corners(), 8).unwrap();
    assert_ne!(first.hash, 0);
    assert_eq!(first.hash, second.hash);
    assert_eq!(first.to_bytes(), second.to_bytes());
    assert!(compare_hull_data(&first, &second));
    let mut other = first.clone();
    other.points[0].x += Real::EPSILON;
    assert!(!compare_hull_data(&first, &other));
}

#[test]
fn the_number_of_corners_stays_within_its_limit() {
    let count = 6;
    let mut points = Vec::new();
    for ring in 0..count {
        let theta = PI * Real::from_int(ring) / Real::from_int(count - 1);
        for corner in 0..count {
            let phi = fix!(2.0) * PI * Real::from_int(corner) / Real::from_raw(count);
            points.push(Vec3::new(
                sin(theta) * cos(phi),
                sin(theta) * sin(phi),
                cos(theta),
            ));
        }
    }
    assert!(create_hull(&points, 8).unwrap().vertex_count <= 8);
    assert_eq!(create_hull(&points, 1).unwrap().vertex_count, 4);
    let largest = create_hull(&points, 1000).unwrap();
    assert!((4..=MAX_HULL_VERTICES).contains(&largest.vertex_count));
}

#[test]
fn doubled_and_inner_points_change_nothing() {
    let mut points = cube_corners();
    points.extend([metres(1, 1, 1); 2]);
    points.push(VEC3_ZERO);
    let half = fix!(0.5);
    for axis in [VEC3_AXIS_X, VEC3_AXIS_Y, VEC3_AXIS_Z] {
        points.push(mul_sv(half, axis));
        points.push(mul_sv(-half, axis));
    }
    let quarter = Vec3::new(fix!(0.25), fix!(0.25), fix!(0.25));
    points.extend([quarter, neg(quarter), Vec3::new(half, half, half)]);
    assert_eq!(points.len(), 20);
    assert_is_unit_cube(&create_hull(&points, 8).unwrap());
}

#[test]
fn a_copy_of_a_hull_has_the_same_bytes() {
    let hull = create_hull(&cube_corners(), 8).unwrap();
    assert_eq!(clone_hull(&hull).unwrap().to_bytes(), hull.to_bytes());
    let mut broken = hull;
    broken.version += 1;
    assert!(clone_hull(&broken).is_none());
}

#[test]
fn a_cylinder_has_the_size_of_its_prism() {
    let sides = 8;
    let hull = create_cylinder(fix!(2.0), ONE, ZERO, sides).unwrap();
    assert_counts(&hull, 2 * sides, 6 * sides, sides + 2);
    let count = sides as f64;
    let half_angle = std::f64::consts::PI / count;
    let cap = count * 0.5 * (2.0 * half_angle).sin();
    let around = count * 2.0 * half_angle.sin() * 2.0;
    let volume = from_f64(2.0 * cap);
    let surface = from_f64(2.0 * cap + around);
    assert_small((hull.volume - volume) / volume, fix!(1e-3));
    assert_small((hull.surface_area - surface) / surface, fix!(1e-3));
    assert_small(hull.inner_radius - from_f64(half_angle.cos()), EIGHT_STEPS);
    assert_near(hull.center, metres(0, 1, 0), EIGHT_STEPS);
    assert_near(hull.aabb.lower_bound, metres(-1, 0, -1), EIGHT_STEPS);
    assert_near(hull.aabb.upper_bound, metres(1, 2, 1), EIGHT_STEPS);
}

#[test]
fn a_cylinder_stands_at_its_offset() {
    let hull = create_cylinder(fix!(0.5), fix!(0.25), fix!(-3.0), 12).unwrap();
    assert_eq!(hull.aabb.lower_bound.y, fix!(-3.0));
    assert_eq!(hull.aabb.upper_bound.y, fix!(-2.5));
}

#[test]
fn a_cone_has_its_two_radii() {
    let slices = 16;
    let hull = create_cone(fix!(2.0), fix!(1.0), fix!(0.25), slices).unwrap();
    assert_counts(&hull, 2 * slices, 6 * slices, slices + 2);
    for point in &hull.points {
        let radius = if point.y == ZERO { ONE } else { fix!(0.25) };
        assert_small(
            (point.x * point.x + point.z * point.z).sqrt() - radius,
            EIGHT_STEPS,
        );
    }
    assert_eq!(hull.aabb.upper_bound.y, fix!(2.0));
}

fn sample(seed: &mut u32) -> Real {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    let limit = 32767;
    Real::from_int((*seed & limit) as i64) / Real::from_int(limit as i64)
}

fn points_in_a_ball(count: usize, mut seed: u32) -> Vec<Vec3> {
    (0..count)
        .map(|_| {
            let u1 = sample(&mut seed);
            let u2 = fix!(2.0) * PI * sample(&mut seed);
            let u3 = fix!(2.0) * PI * sample(&mut seed);
            let rest = (ONE - u1).sqrt();
            Vec3::new(rest * sin(u2), rest * cos(u2), u1.sqrt() * sin(u3))
        })
        .collect()
}

#[test]
fn a_round_cloud_is_cut_down_to_the_limit() {
    let hull = create_hull(&points_in_a_ball(64, 12345), 20).unwrap();
    assert!((4..=20).contains(&hull.vertex_count));
    assert!(is_valid_hull(&hull));
}

#[test]
fn dense_round_clouds_fit_the_builder() {
    for seed in [12345, 1, 0xdeadbeef, 0xcafef00d] {
        let points = points_in_a_ball(512, seed);
        for limit in [16, 24, 32] {
            let hull = create_hull(&points, limit).unwrap();
            assert!((4..=limit).contains(&hull.vertex_count));
            assert!(is_valid_hull(&hull));
        }
    }
}

#[test]
fn a_cube_full_of_points_stays_a_cube() {
    for mut seed in [12345, 0xdeadbeef] {
        let mut points: Vec<Vec3> = (0..4088)
            .map(|_| {
                let mut side = || fix!(2.0) * sample(&mut seed) - ONE;
                let x = side();
                let y = side();
                Vec3::new(x, y, side())
            })
            .collect();
        for corner in 0..8 {
            let side = |bit: i64| if corner & bit != 0 { 1 } else { -1 };
            points.push(metres(side(1), side(2), side(4)));
        }
        assert_counts(&create_hull(&points, 64).unwrap(), 8, 24, 6);
    }
}

#[track_caller]
fn assert_transformed_box(half: Vec3, transform: Transform) {
    let hull = make_transformed_box_hull(half.x, half.y, half.z, transform);
    assert!(is_valid_hull(&hull.base));
    for (corner, local) in hull.box_points.iter().zip(box_corners(half)) {
        assert_near(*corner, transform_point(transform, local), EIGHT_STEPS);
    }
    let faces = [
        (neg(VEC3_AXIS_X), half.x),
        (VEC3_AXIS_X, half.x),
        (neg(VEC3_AXIS_Y), half.y),
        (VEC3_AXIS_Y, half.y),
        (neg(VEC3_AXIS_Z), half.z),
        (VEC3_AXIS_Z, half.z),
    ];
    for (plane, (axis, offset)) in hull.box_planes.iter().zip(faces) {
        let normal = rotate_vector(transform.q, axis);
        assert_near(plane.normal, normal, EIGHT_STEPS);
        let wanted = offset + dot(normal, transform.p);
        assert_small(plane.offset - wanted, Real::from_raw(16));
    }
    assert!(aabb_contains(
        hull.base.aabb,
        make_aabb(&hull.box_points, ZERO)
    ));
}

#[test]
fn a_moved_and_turned_box_has_its_corners_and_faces_in_place() {
    let half = Vec3::new(fix!(0.25), fix!(0.5), fix!(0.3));
    let eighth = std::f64::consts::FRAC_PI_4;
    let offset = Vec3::new(fix!(0.4), fix!(-0.7), fix!(0.1));
    let far = Vec3::new(fix!(3.0), fix!(-2.0), fix!(1.5));
    assert_transformed_box(half, TRANSFORM_IDENTITY);
    assert_transformed_box(half, Transform::new(offset, QUAT_IDENTITY));
    assert_transformed_box(half, Transform::new(VEC3_ZERO, turn(VEC3_AXIS_Y, eighth)));
    assert_transformed_box(half, Transform::new(far, turn(VEC3_AXIS_Z, eighth)));
}

#[test]
fn every_way_to_make_a_box_agrees() {
    let cube = make_cube_hull(fix!(0.5));
    let same = make_box_hull(fix!(0.5), fix!(0.5), fix!(0.5));
    assert_eq!(cube.to_bytes(), same.to_bytes());
    let offset = metres(1, 2, 3);
    let moved = make_offset_box_hull(ONE, fix!(2.0), ONE, offset);
    let place = Transform::new(offset, QUAT_IDENTITY);
    let same = make_transformed_box_hull(ONE, fix!(2.0), ONE, place);
    assert_eq!(moved.to_bytes(), same.to_bytes());
    assert_eq!(moved.base.center, offset);
}

#[test]
fn a_flat_box_keeps_a_least_thickness() {
    let least = fix!(0.2) * LINEAR_SLOP;
    let flat = make_box_hull(ONE, ZERO, ONE);
    assert_eq!(flat.base.inner_radius, least);
    assert_eq!(flat.box_points[0], Vec3::new(ONE, least, ONE));
}

fn line_of_points() -> Vec<Vec3> {
    (0..8).map(|x| metres(x, 0, 0)).collect()
}

#[test]
fn points_without_volume_give_no_hull() {
    let line = line_of_points();
    assert!(create_hull(&line[..0], 8).is_none());
    assert!(create_hull(&line[..3], 8).is_none());
    assert!(create_hull(&[metres(1, 2, 3); 8], 8).is_none());
    assert!(create_hull(&line, 8).is_none());
    let flat = [
        VEC3_ZERO,
        metres(1, 0, 0),
        metres(0, 1, 0),
        metres(1, 1, 0),
        Vec3::new(fix!(2.0), fix!(0.5), ZERO),
        Vec3::new(fix!(0.5), fix!(2.0), ZERO),
    ];
    assert!(create_hull(&flat, 8).is_none());
}

fn jitter(state: &mut u32) -> i64 {
    *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
    (*state % 5) as i64 - 2
}

#[track_caller]
fn assert_ends_with_a_valid_hull_or_none(points: &[Vec3], limit: i32) -> bool {
    let hull = create_hull(points, limit);
    if let Some(hull) = &hull {
        assert!(is_valid_hull(hull));
    }
    hull.is_some()
}

#[test]
fn almost_flat_clouds_end_with_a_valid_hull_or_none() {
    let mut state = 12345;
    let needle: Vec<Vec3> = (0..64)
        .map(|x| {
            let y = jitter(&mut state);
            add(metres(x, 0, 0), steps(0, y, jitter(&mut state)))
        })
        .collect();
    assert_ends_with_a_valid_hull_or_none(&needle, 32);
    let sheet: Vec<Vec3> = (0..64)
        .map(|index| {
            add(
                metres(index / 8, index % 8, 0),
                steps(0, 0, jitter(&mut state)),
            )
        })
        .collect();
    assert_ends_with_a_valid_hull_or_none(&sheet, 32);
    let cluster: Vec<Vec3> = (0..32)
        .map(|_| {
            let x = jitter(&mut state);
            let y = jitter(&mut state);
            add(metres(5, 5, 5), steps(x, y, jitter(&mut state)))
        })
        .collect();
    assert_ends_with_a_valid_hull_or_none(&cluster, 16);
}

#[test]
fn random_thin_clouds_end_with_a_valid_hull_or_none() {
    let mut state = SEED;
    let mut built = 0;
    let clouds = 20_000;
    for _ in 0..clouds {
        let count = random_raw(&mut state, 4, 48);
        let mut extents = [0; 3];
        for extent in &mut extents {
            *extent = 1 << random_raw(&mut state, 1, 19);
        }
        let grid = random_raw(&mut state, 0, 1) == 0;
        let points: Vec<Vec3> = (0..count)
            .map(|_| {
                let mut side = |extent: i64| {
                    if grid {
                        extent * random_raw(&mut state, -2, 2) / 2 + random_raw(&mut state, -4, 4)
                    } else {
                        random_raw(&mut state, -extent, extent)
                    }
                };
                let x = side(extents[0]);
                let y = side(extents[1]);
                steps(x, y, side(extents[2]))
            })
            .collect();
        let limit = random_raw(&mut state, 4, 40) as i32;
        built += assert_ends_with_a_valid_hull_or_none(&points, limit) as i32;
    }
    println!("{built} of {clouds} clouds gave a hull");
    assert!((clouds / 5..clouds).contains(&built));
}

#[test]
fn the_builder_starts_from_the_furthest_point_to_one_step() {
    let near = Vec3::new(fix!(0.5), Real::from_raw(6553), ZERO);
    let far = Vec3::new(fix!(0.3), Real::from_raw(6554), ZERO);
    let below = Vec3::new(fix!(0.4), ZERO, fix!(0.05));
    let points = [VEC3_ZERO, metres(1, 0, 0), near, far, below];
    let hull = create_hull(&points, 8).unwrap();
    let place = |point: Vec3| hull.points.iter().position(|&corner| corner == point);
    assert_eq!(hull.vertex_count, 5);
    assert!(place(far).unwrap() < place(near).unwrap());
}

#[test]
fn a_complex_hull_is_valid_and_repeats() {
    let first = create_complex_hull(ONE).unwrap();
    let second = create_complex_hull_seeded(ONE, 42).unwrap();
    assert!(is_valid_hull(&first));
    assert!((4..=MAX_HULL_VERTICES).contains(&first.vertex_count));
    assert_ne!(first.hash, 0);
    assert_eq!(first.to_bytes(), second.to_bytes());
}

#[test]
fn a_complex_hull_ends_for_every_seed() {
    for seed in [0, 1, 2, 42, 0xffff, 0x7fffffff, 0x80000000, 0xffffffff] {
        let hull = create_complex_hull_seeded(ONE, seed).unwrap();
        assert!((4..=MAX_HULL_VERTICES).contains(&hull.vertex_count));
    }
}

#[test]
fn a_complex_hull_uses_the_points_of_the_source() {
    let mut state: u32 = 42;
    let mut side = || {
        state = state.wrapping_mul(2147001325).wrapping_add(715136305);
        let low = (state & 0xffff) as i64;
        low + low / 65535 - 32768
    };
    let radius = fix!(3.0);
    let mut points = Vec::new();
    while points.len() < 32 {
        let point = steps(side(), side(), side());
        if dot(point, point) <= fix!(0.25) {
            points.push(mul_sv(radius, normalize(point)));
        }
    }
    let wanted = create_hull(&points, 32).unwrap();
    let hull = create_complex_hull(radius).unwrap();
    assert_eq!(hull.to_bytes(), wanted.to_bytes());
}

#[test]
fn a_mirrored_hull_is_not_inside_out() {
    let original = create_hull(&box_corners(metres(10, 10, 10)), 8).unwrap();
    let small = fix!(0.01);
    for (scale, volume) in [
        (metres(1, 1, -1), fix!(8000.0)),
        (Vec3::new(small, small, -small), fix!(0.008)),
        (Vec3::new(-small, -small, -small), fix!(0.008)),
        (Vec3::new(-small, -small, small), fix!(0.008)),
    ] {
        let copy = clone_and_transform_hull(&original, TRANSFORM_IDENTITY, scale).unwrap();
        assert_counts(&copy, 8, 24, 6);
        assert_ne!(copy.hash, original.hash);
        for plane in get_hull_planes(&copy) {
            assert!(plane_separation(*plane, copy.center) < ZERO);
        }
        assert_small((copy.volume - volume) / volume, fix!(0.02));
    }
}

#[test]
fn a_scaled_turned_and_moved_copy_is_in_place() {
    let original = create_cylinder(fix!(2.0), ONE, ZERO, 8).unwrap();
    let place = Transform::new(metres(3, -2, 1), turn(VEC3_AXIS_Z, 0.7));
    let scale = Vec3::new(fix!(2.0), fix!(0.5), fix!(-1.5));
    let copy = clone_and_transform_hull(&original, place, scale).unwrap();
    assert!(is_valid_hull(&copy));
    for (moved, point) in copy.points.iter().zip(&original.points) {
        let scaled = Vec3::new(point.x * scale.x, point.y * scale.y, point.z * scale.z);
        assert_near(*moved, transform_point(place, scaled), EIGHT_STEPS);
    }
    let volume = original.volume * fix!(1.5);
    assert_small(copy.volume - volume, fix!(2e-3));
    let center = transform_point(place, metres(0, 1, 0) * fix!(0.5));
    assert_near(copy.center, center, fix!(1e-3));
}

#[test]
fn a_big_hull_far_from_its_first_corner_weighs_what_its_box_does() {
    let half = metres(40, 25, 10);
    let place = metres(300, -200, 100);
    let points: Vec<Vec3> = box_corners(half).iter().map(|&p| add(p, place)).collect();
    let hull = create_hull(&points, 8).unwrap();
    let wanted = make_offset_box_hull(half.x, half.y, half.z, place).base;
    assert_near(hull.center, wanted.center, Real::from_raw(1));
    assert_small(hull.volume - wanted.volume, fix!(0.01));
    let largest = wanted.central_inertia.cz.z;
    for (got, want) in [
        (hull.central_inertia.cx, wanted.central_inertia.cx),
        (hull.central_inertia.cy, wanted.central_inertia.cy),
        (hull.central_inertia.cz, wanted.central_inertia.cz),
    ] {
        assert_near(got, want, largest * fix!(2e-5));
    }
}

fn furthest_exactly(direction: Vec3, vectors: &[Vec3]) -> i32 {
    let exact = |v: Vec3| {
        let part = |a: Real, b: Real| a.raw() as i128 * b.raw() as i128;
        part(direction.x, v.x) + part(direction.y, v.y) + part(direction.z, v.z)
    };
    let best = vectors.iter().map(|&v| exact(v)).max().unwrap();
    vectors.iter().position(|&v| exact(v) == best).unwrap() as i32
}

#[test]
fn the_support_corner_and_face_are_exact_in_any_direction() {
    let place = Transform::new(metres(1, 0, 0), turn(VEC3_AXIS_Y, 0.4));
    let hulls = [
        make_transformed_box_hull(fix!(0.05), fix!(0.1), fix!(0.2), place).base,
        create_cylinder(fix!(0.2), fix!(0.1), ZERO, 16).unwrap(),
        create_rock(fix!(0.3)).unwrap(),
        create_complex_hull(ONE).unwrap(),
    ];
    let mut state = SEED;
    for hull in &hulls {
        let normals: Vec<Vec3> = hull.planes.iter().map(|plane| plane.normal).collect();
        let check = |direction: Vec3| {
            assert_eq!(
                find_hull_support_vertex(hull, direction),
                furthest_exactly(direction, &hull.points)
            );
            assert_eq!(
                find_hull_support_face(hull, direction),
                furthest_exactly(direction, &normals)
            );
        };
        check(VEC3_ZERO);
        for size in [1, 2, 5, 40, 65536, 1 << 40] {
            for _ in 0..200 {
                let mut side = || random_raw(&mut state, -size, size);
                let x = side();
                let y = side();
                check(steps(x, y, side()));
            }
        }
    }
}

#[test]
fn the_mass_of_a_box_follows_its_formula() {
    let cube = make_box_hull(ONE, ONE, ONE).base;
    let data = compute_hull_mass(&cube, ONE);
    let mass = fix!(8.0);
    assert_small(data.mass - mass, EIGHT_STEPS);
    assert_near(data.center, VEC3_ZERO, EIGHT_STEPS);
    let inertia = mass * fix!(8.0) / fix!(12.0);
    let two_steps = Real::from_raw(2);
    assert_small(data.inertia.cx.x - inertia, two_steps);
    assert_small(data.inertia.cy.y - inertia, two_steps);
    assert_small(data.inertia.cz.z - inertia, two_steps);
    let heavy = compute_hull_mass(&cube, fix!(10.0));
    assert_small(heavy.mass - fix!(80.0), EIGHT_STEPS);
    assert_small(
        heavy.inertia.cx.x - inertia * fix!(10.0),
        Real::from_raw(20),
    );
}

#[test]
fn the_mass_of_a_box_moves_and_turns_with_it() {
    let half = Vec3::new(fix!(0.25), fix!(0.5), fix!(0.3));
    let offset = Vec3::new(fix!(0.4), fix!(-0.7), fix!(0.1));
    let quarter = compute_quat_between_unit_vectors(VEC3_AXIS_Y, VEC3_AXIS_Z);
    let plain = make_box_hull(half.x, half.y, half.z);
    let lying = make_box_hull(half.x, half.z, half.y);
    for (transform, same) in [
        (Transform::new(offset, QUAT_IDENTITY), &plain),
        (Transform::new(VEC3_ZERO, quarter), &lying),
        (Transform::new(offset, quarter), &lying),
    ] {
        let moved = make_transformed_box_hull(half.x, half.y, half.z, transform);
        let data = compute_hull_mass(&moved.base, ONE);
        let wanted = compute_hull_mass(&same.base, ONE);
        assert_small(data.mass - wanted.mass, EIGHT_STEPS);
        assert_same_inertia(data.inertia, wanted.inertia, EIGHT_STEPS);
        assert_near(data.center, transform.p, EIGHT_STEPS);
    }
}

#[test]
fn bounds_hold_the_box_and_its_way() {
    let hull = make_box_hull(ONE, fix!(2.0), fix!(3.0)).base;
    let start = Transform::new(metres(-4, 0, 1), QUAT_IDENTITY);
    let end = Transform::new(metres(5, 1, 0), turn(VEC3_AXIS_Z, 0.5));
    let still = compute_hull_aabb(&hull, start);
    assert_near(still.lower_bound, metres(-5, -2, -2), EIGHT_STEPS);
    assert_near(still.upper_bound, metres(-3, 2, 4), EIGHT_STEPS);
    let turned = compute_hull_aabb(&hull, end);
    for &point in &hull.points {
        let corner = transform_point(end, point);
        assert!(aabb_contains(turned, make_aabb(&[corner], ZERO)));
    }
    let sweep = compute_swept_hull_aabb(&hull, start, end);
    assert_eq!(sweep, aabb_union(still, turned));
}

#[test]
fn the_extent_reaches_the_furthest_corner_on_each_axis() {
    let hull = make_box_hull(ONE, fix!(2.0), fix!(3.0)).base;
    let extent = compute_hull_extent(&hull, metres(1, 0, -1));
    assert_eq!(extent.min_extent, ONE);
    assert_eq!(extent.max_extent, metres(2, 2, 4));
}

#[test]
fn the_projected_area_is_that_of_the_faces_seen() {
    let hull = make_box_hull(ONE, fix!(2.0), fix!(3.0)).base;
    for (direction, area) in [
        (metres(1, 0, 0), fix!(24.0)),
        (metres(0, -1, 0), fix!(12.0)),
        (metres(0, 0, 1), fix!(8.0)),
    ] {
        assert_small(
            compute_hull_projected_area(&hull, direction) - area,
            EIGHT_STEPS,
        );
    }
    let slanted = Vec3::new(fix!(0.6), ZERO, fix!(0.8));
    let area = compute_hull_projected_area(&hull, slanted);
    assert_small(area - fix!(20.8), Real::from_raw(64));
}

fn cube() -> HullData {
    make_box_hull(ONE, ONE, ONE).base
}

fn cast_at_cube(origin: Vec3, translation: Vec3) -> CastOutput {
    let input = RayCastInput {
        origin,
        translation,
        max_fraction: ONE,
    };
    ray_cast_hull(&cube(), &input)
}

#[test]
fn a_ray_hits_the_near_face() {
    let output = cast_at_cube(metres(-4, 0, 0), metres(8, 0, 0));
    assert!(output.hit);
    assert_near(output.normal, metres(-1, 0, 0), EIGHT_STEPS);
    assert_near(output.point, metres(-1, 0, 0), EIGHT_STEPS);
    assert_small(output.fraction - fix!(0.375), EIGHT_STEPS);
}

#[test]
fn a_ray_beside_behind_or_too_short_misses() {
    let way = metres(8, 0, 0);
    assert!(!cast_at_cube(metres(-4, 2, 0), way).hit);
    assert!(!cast_at_cube(metres(4, 0, 0), way).hit);
    assert!(!cast_at_cube(metres(-4, 0, 0), metres(2, 0, 0)).hit);
    assert!(!cast_at_cube(metres(-4, 3, 0), metres(4, 4, 0)).hit);
    assert!(cast_at_cube(metres(-4, 1, 0), way).hit);
}

#[test]
fn a_ray_that_starts_inside_stays_at_its_origin() {
    let inside = Vec3::new(fix!(0.3), fix!(0.2), fix!(0.1));
    for way in [metres(8, 0, 0), VEC3_ZERO] {
        let output = cast_at_cube(inside, way);
        assert!(output.hit);
        assert_eq!(output.fraction, ZERO);
        assert_eq!(output.point, inside);
        assert_eq!(output.normal, VEC3_ZERO);
    }
    assert!(!cast_at_cube(metres(3, 0, 0), VEC3_ZERO).hit);
}

#[test]
fn a_moving_ball_stops_at_a_hull() {
    let input = ShapeCastInput {
        proxy: make_proxy(&[metres(-4, 0, 0)], fix!(0.5)),
        translation: metres(8, 0, 0),
        max_fraction: ONE,
        can_encroach: false,
    };
    let output = shape_cast_hull(&cube(), &input);
    assert!(output.hit);
    assert_near(output.normal, metres(-1, 0, 0), EIGHT_STEPS);
    assert_small(output.fraction - fix!(0.3125), LINEAR_SLOP);
}

#[test]
fn an_overlap_needs_the_surfaces_to_meet() {
    let place = Transform::new(
        metres(10, 0, 0),
        turn(VEC3_AXIS_Z, std::f64::consts::FRAC_PI_4),
    );
    let reach = fix!(2.0).sqrt() + fix!(0.5);
    for (gap, meets) in [(-OVERLAP_SLOP, true), (fix!(2.0) * OVERLAP_SLOP, false)] {
        let center = Vec3::new(fix!(10.0) + reach + gap, ZERO, ZERO);
        let ball = make_proxy(&[center], fix!(0.5));
        assert_eq!(overlap_hull(&cube(), place, &ball), meets);
    }
}

#[test]
fn a_mover_is_pushed_out_of_a_hull_it_touches() {
    let mover = |x: Real| Capsule {
        center1: Vec3::new(x, ZERO, ZERO),
        center2: Vec3::new(x, ONE, ZERO),
        radius: fix!(0.5),
    };
    let mut result = PlaneResult::default();
    assert_eq!(
        collide_mover_and_hull(&mut result, &cube(), &mover(fix!(1.6))),
        0
    );
    assert_eq!(
        collide_mover_and_hull(&mut result, &cube(), &mover(ZERO)),
        0
    );
    assert_eq!(
        collide_mover_and_hull(&mut result, &cube(), &mover(fix!(1.4))),
        1
    );
    assert_near(result.plane.normal, metres(1, 0, 0), EIGHT_STEPS);
    assert_small(result.plane.offset - fix!(0.1), EIGHT_STEPS);
    assert_small(result.point.x - ONE, EIGHT_STEPS);
}

#[test]
fn a_scaled_box_is_the_box_of_its_scaled_corners() {
    let half = Vec3::new(fix!(0.5), fix!(1.0), fix!(1.5));
    let place = Transform::new(metres(1, 2, 3), QUAT_IDENTITY);
    for scale in [metres(2, 3, 1), metres(2, -3, 1), metres(-1, -1, -1)] {
        let scaled: BoxHull = make_scaled_box_hull(half, place, scale);
        assert!(is_valid_hull(&scaled.base));
        let corners: Vec<Vec3> = box_corners(half)
            .iter()
            .map(|&corner| {
                let p = add(corner, place.p);
                Vec3::new(p.x * scale.x, p.y * scale.y, p.z * scale.z)
            })
            .collect();
        let wanted = make_aabb(&corners, ZERO);
        assert_near(
            scaled.base.aabb.lower_bound,
            wanted.lower_bound,
            EIGHT_STEPS,
        );
        assert_near(
            scaled.base.aabb.upper_bound,
            wanted.upper_bound,
            EIGHT_STEPS,
        );
    }
}

#[test]
fn a_scaled_box_keeps_the_least_half_width_it_is_given() {
    let mut half = metres(1, 1, 1);
    let mut place = TRANSFORM_IDENTITY;
    let scale = Vec3::new(ONE, fix!(0.01), ONE);
    scale_box(&mut half, &mut place, scale, fix!(0.1));
    assert_near(half, Vec3::new(ONE, fix!(0.1), ONE), EIGHT_STEPS);
}

#[test]
fn equal_hulls_are_stored_once_and_removed_with_their_last_user() {
    let mut database = HullDatabase::new();
    let small = make_cube_hull(fix!(0.5)).base;
    let first = database.add(&small);
    let second = database.add(&make_cube_hull(fix!(0.5)).base);
    let third = database.add_owned(small.clone());
    assert!(Arc::ptr_eq(&first, &second) && Arc::ptr_eq(&first, &third));
    let other = database.add_owned(make_cube_hull(ONE).base);
    assert!(!Arc::ptr_eq(&first, &other));
    assert_eq!(database.len(), 2);
    for user in [first, second] {
        database.release(&user);
        drop(user);
        assert_eq!(database.len(), 2);
    }
    database.release(&third);
    assert_eq!(database.len(), 1);
    database.release(&other);
    assert!(database.is_empty());
}

fn flat_points(raws: &[(i64, i64)]) -> Vec<Point2D> {
    raws.iter()
        .enumerate()
        .map(|(index, &(x, y))| Point2D {
            p: Vec2 {
                x: Real::from_raw(x),
                y: Real::from_raw(y),
            },
            separation: ZERO,
            original_index: index as i32,
        })
        .collect()
}

fn outline(raws: &[(i64, i64)]) -> Vec<Point2D> {
    let mut points = flat_points(raws);
    let count = points.len() as i32;
    let mut hull = vec![Point2D::default(); 2 * points.len().max(1)];
    let left = hull_2d(&mut points, count, &mut hull);
    hull.truncate(left as usize);
    hull
}

fn indices(points: &[Point2D]) -> Vec<i32> {
    points.iter().map(|point| point.original_index).collect()
}

fn simplify(raws: &[(i64, i64)], target: i32) -> Vec<i32> {
    let mut hull = flat_points(raws);
    let left = simplify_hull_2d(&mut hull, raws.len() as i32, target);
    indices(&hull[..left as usize])
}

#[test]
fn the_outline_of_a_tiny_square_keeps_its_four_corners() {
    let square = [(0, 0), (200, 200), (200, 0), (0, 200), (100, 100), (100, 0)];
    assert_eq!(indices(&outline(&square)), [0, 2, 1, 3]);
    assert!(outline(&[]).is_empty());
    assert_eq!(indices(&outline(&[(5, 5)])), [0]);
    assert_eq!(indices(&outline(&[(900, 0), (0, 0)])), [1, 0]);
}

#[test]
fn points_closer_than_a_quarter_slop_become_the_first_one() {
    let tolerance = (fix!(0.25) * LINEAR_SLOP).raw();
    let welded = outline(&[(tolerance - 1, 0), (0, 0)]);
    assert_eq!(indices(&welded), [0]);
    assert_eq!(outline(&[(tolerance, 0), (0, 0)]).len(), 2);
}

#[test]
fn an_outline_keeps_its_outermost_points() {
    let ring = [
        (0, 0),
        (10000, -9000),
        (60000, -10000),
        (100000, 0),
        (100000, 1000),
        (50000, 90000),
    ];
    assert_eq!(simplify(&ring, 4), [0, 2, 3, 5]);
    assert_eq!(simplify(&ring, 3), [0, 4, 5]);
    assert_eq!(simplify(&ring[..3], 3), [0, 1, 2]);
}

#[test]
fn an_outline_loses_points_that_add_no_area_even_within_its_limit() {
    let slop = LINEAR_SLOP.raw();
    let area = slop * slop / 4;
    let ring = |height: i64| {
        [
            (0, 0),
            (area, -height),
            (2 * area, 0),
            (3 * area, 5 * area),
            (-area, 5 * area),
        ]
    };
    assert_eq!(simplify(&ring(0), 8), [0, 2, 3, 4]);
    let bulge = |out: i64| {
        [
            (0, 0),
            (326, 0),
            (2163 + out, 2000 - out),
            (4000, 4000),
            (2000, 8000),
            (-4000, 4000),
        ]
    };
    assert_eq!(simplify(&bulge(3), 8), [0, 1, 3, 4, 5]);
    assert_eq!(simplify(&bulge(5), 8).len(), 6);
    let four = [(0, 0), (50000, 0), (100000, 0), (50000, 90000)];
    assert_eq!(simplify(&four, 4), [0, 1, 2, 3]);
}

#[test]
fn hull_volumes_match_a_sum_of_tetrahedra() {
    for seed in 0..40 {
        let hull = create_complex_hull_seeded(fix!(2.0), seed).unwrap();
        let mut volume = 0.0;
        for face in &hull.faces {
            let first = hull.edges[face.edge as usize];
            let corner = |index: u8| hull.points[hull.edges[index as usize].origin as usize];
            let p1 = hull.points[first.origin as usize];
            let mut at = first.next;
            while hull.edges[at as usize].next != face.edge {
                let next = hull.edges[at as usize].next;
                volume += to_f64(dot(p1, cross(corner(at), corner(next)))) / 6.0;
                at = next;
            }
        }
        assert!((to_f64(hull.volume) - volume).abs() < 2e-3);
        for plane in &hull.planes {
            for &point in &hull.points {
                assert!(plane_separation(*plane, point) <= fix!(2e-3));
            }
        }
        let longest = hull.points.iter().map(|&p| dot(p, p).sqrt()).max().unwrap();
        assert_small(sub(hull.center, VEC3_ZERO).x, longest);
    }
}

#[test]
fn every_build_makes_the_same_hulls() {
    let turned = Transform::new(metres(3, -2, 1), turn(VEC3_AXIS_Z, 0.7));
    let round = create_cylinder(fix!(0.9), fix!(0.3), ZERO, 12).unwrap();
    let scale = Vec3::new(fix!(1.5), fix!(-0.8), ONE);
    let hulls = [
        create_hull(&points_in_a_ball(512, 12345), 32).unwrap(),
        create_complex_hull(ONE).unwrap(),
        create_rock(fix!(0.3)).unwrap(),
        create_cone(ONE, fix!(0.5), fix!(0.25), 9).unwrap(),
        clone_and_transform_hull(&round, turned, scale).unwrap(),
        round,
        make_transformed_box_hull(ONE, fix!(0.4), fix!(0.7), turned).base,
    ];
    let hashes = hulls.map(|hull| hull.hash);
    let wanted = [
        0x8ab312ba32e5ce7a,
        0x2aafff4e85ba2683,
        0xa1a2805d845fb6c4,
        0x63f60724d988266e,
        0xa058e08a6345ae1c,
        0x4b9cc1476c60e619,
        0x8fe2afd32b330660,
    ];
    assert_eq!(hashes, wanted);
}
