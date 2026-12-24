mod common;

use common::to_f64;
use tickora_solver::distance::{CastOutput, make_proxy};
use tickora_solver::fix;
use tickora_solver::geometry::{
    Capsule, PlaneResult, RayCastInput, SURFACE_MATERIAL_SIZE, ShapeCastInput, Sphere,
    SurfaceMaterial, collide_mover_and_capsule, collide_mover_and_sphere, compute_capsule_aabb,
    compute_capsule_mass, compute_sphere_aabb, compute_sphere_mass, compute_swept_capsule_aabb,
    compute_swept_sphere_aabb, default_surface_material, is_valid_ray, overlap_capsule,
    overlap_sphere, ray_cast_capsule, ray_cast_hollow_sphere, ray_cast_sphere, shape_cast_capsule,
    shape_cast_sphere,
};
use tickora_solver::hull::{create_hull, make_box_hull};
use tickora_solver::math_functions::{
    Matrix3, PI, QUAT_IDENTITY, TRANSFORM_IDENTITY, Transform, VEC3_ZERO, Vec3, distance,
    is_normalized, length, make_quat_from_axis_angle, mul_add, mul_sv, normalize,
    point_to_segment_distance, sub,
};
use tickora_solver::real::Real;
use tickora_solver::trig::{cos, sin};

const EIGHT_STEPS: Real = Real::from_raw(8);
const ZERO: Real = Real::ZERO;
const ONE: Real = Real::ONE;
const DIAGONAL: Real = fix!(0.70710678);
const UNIT_BALL: Sphere = Sphere {
    center: VEC3_ZERO,
    radius: ONE,
};
const LYING: Capsule = Capsule {
    center1: Vec3::new(fix!(-2.0), ZERO, ZERO),
    center2: Vec3::new(fix!(2.0), ZERO, ZERO),
    radius: ONE,
};

fn metres(x: Real, y: Real, z: Real) -> Vec3 {
    Vec3::new(x, y, z)
}

fn ray(origin: Vec3, translation: Vec3) -> RayCastInput {
    RayCastInput {
        origin,
        translation,
        max_fraction: ONE,
    }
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
fn assert_hit(
    output: CastOutput,
    input: RayCastInput,
    point: Vec3,
    normal: Vec3,
    fraction: Real,
    tolerance: Real,
) {
    assert!(output.hit);
    assert_eq!(output.triangle_index, 0);
    assert_small(output.fraction - fraction, tolerance);
    assert_near(output.point, point, tolerance);
    assert_near(output.normal, normal, tolerance);
    let on_ray = mul_add(input.origin, output.fraction, input.translation);
    let rounding = length(input.translation) * Real::from_raw(2);
    assert_small(distance(output.point, on_ray), tolerance + rounding);
}

#[track_caller]
fn assert_starts_inside(output: CastOutput, origin: Vec3) {
    assert!(output.hit);
    assert_eq!(output.fraction, ZERO);
    assert_eq!(output.point, origin);
    assert_eq!(output.normal, VEC3_ZERO);
}

#[test]
fn a_ray_hits_a_ball_along_each_axis() {
    let four = fix!(4.0);
    let eight = fix!(8.0);
    for (from, way, side) in [
        (
            metres(-four, ZERO, ZERO),
            metres(eight, ZERO, ZERO),
            metres(-ONE, ZERO, ZERO),
        ),
        (
            metres(ZERO, four, ZERO),
            metres(ZERO, -eight, ZERO),
            metres(ZERO, ONE, ZERO),
        ),
        (
            metres(ZERO, ZERO, -four),
            metres(ZERO, ZERO, eight),
            metres(ZERO, ZERO, -ONE),
        ),
    ] {
        let input = ray(from, way);
        let output = ray_cast_sphere(&UNIT_BALL, &input);
        assert_hit(output, input, side, side, fix!(0.375), EIGHT_STEPS);
    }

    let aside = Sphere {
        center: metres(fix!(5.0), ZERO, ZERO),
        radius: fix!(2.0),
    };
    let input = ray(VEC3_ZERO, metres(fix!(10.0), ZERO, ZERO));
    assert_hit(
        ray_cast_sphere(&aside, &input),
        input,
        metres(fix!(3.0), ZERO, ZERO),
        metres(-ONE, ZERO, ZERO),
        fix!(0.3),
        EIGHT_STEPS,
    );

    let input = ray(
        metres(-fix!(3.0), -fix!(3.0), ZERO),
        metres(fix!(6.0), fix!(6.0), ZERO),
    );
    let corner = metres(-DIAGONAL, -DIAGONAL, ZERO);
    assert_hit(
        ray_cast_sphere(&UNIT_BALL, &input),
        input,
        corner,
        corner,
        fix!(0.382149),
        fix!(1e-4),
    );
}

#[test]
fn a_ray_misses_a_ball_behind_beside_or_beyond_it() {
    let from = metres(-fix!(4.0), ZERO, ZERO);
    let way = metres(fix!(8.0), ZERO, ZERO);
    let away = ray(from, metres(-fix!(8.0), ZERO, ZERO));
    let wide = ray(metres(-fix!(4.0), fix!(3.0), ZERO), way);
    let short = RayCastInput {
        max_fraction: fix!(0.3),
        ..ray(from, way)
    };
    let just_short = RayCastInput {
        max_fraction: fix!(0.374),
        ..short
    };
    for input in [away, wide, short, just_short] {
        assert!(!ray_cast_sphere(&UNIT_BALL, &input).hit);
    }
    let enough = RayCastInput {
        max_fraction: fix!(0.376),
        ..short
    };
    let output = ray_cast_sphere(&UNIT_BALL, &enough);
    assert!(output.hit);
    assert_small(output.fraction - fix!(0.375), EIGHT_STEPS);
}

#[test]
fn a_ray_that_starts_inside_stays_at_its_origin() {
    let way = metres(fix!(8.0), ZERO, ZERO);
    for inside in [fix!(0.2), fix!(0.3), fix!(0.5)] {
        let origin = metres(inside, ZERO, ZERO);
        for translation in [way, VEC3_ZERO] {
            let input = ray(origin, translation);
            assert_starts_inside(ray_cast_sphere(&UNIT_BALL, &input), origin);
            assert_starts_inside(ray_cast_capsule(&LYING, &input), origin);
        }
    }
    let past_the_side = metres(fix!(2.5), ZERO, ZERO);
    let input = ray(past_the_side, metres(ZERO, ZERO, fix!(5.0)));
    assert_starts_inside(ray_cast_capsule(&LYING, &input), past_the_side);

    let outside = ray(metres(ZERO, fix!(3.0), ZERO), VEC3_ZERO);
    assert!(!ray_cast_sphere(&UNIT_BALL, &outside).hit);
    assert!(!ray_cast_capsule(&LYING, &outside).hit);
}

#[test]
fn a_grazing_ray_hits_just_inside_the_radius_only() {
    let way = metres(fix!(8.0), ZERO, ZERO);
    let inside = ray(metres(-fix!(4.0), fix!(0.999), ZERO), way);
    let outside = ray(metres(-fix!(4.0), fix!(1.001), ZERO), way);
    assert!(ray_cast_sphere(&UNIT_BALL, &inside).hit);
    assert!(!ray_cast_sphere(&UNIT_BALL, &outside).hit);
}

#[test]
fn a_ray_too_short_for_a_length_still_finds_the_ball() {
    let input = ray(
        metres(-ONE - Real::from_raw(1), ZERO, ZERO),
        metres(Real::from_raw(2), ZERO, ZERO),
    );
    let output = ray_cast_sphere(&UNIT_BALL, &input);
    assert!(output.hit);
    assert_small(output.fraction - Real::HALF, EIGHT_STEPS);
}

#[test]
fn a_ray_hits_the_side_of_a_capsule() {
    let third = ONE / fix!(3.0);
    let three = fix!(3.0);
    let six = fix!(6.0);
    let up = metres(ZERO, ONE, ZERO);
    for (from, way, point, normal) in [
        (metres(ZERO, three, ZERO), metres(ZERO, -six, ZERO), up, up),
        (
            metres(ZERO, ZERO, three),
            metres(ZERO, ZERO, -six),
            metres(ZERO, ZERO, ONE),
            metres(ZERO, ZERO, ONE),
        ),
        (
            metres(-ONE, three, ZERO),
            metres(ZERO, -six, ZERO),
            metres(-ONE, ONE, ZERO),
            up,
        ),
    ] {
        let input = ray(from, way);
        let output = ray_cast_capsule(&LYING, &input);
        assert_hit(output, input, point, normal, third, EIGHT_STEPS);
    }

    let oblique = ray(
        metres(-three, three, ZERO),
        metres(fix!(4.0), -fix!(4.0), ZERO),
    );
    assert_hit(
        ray_cast_capsule(&LYING, &oblique),
        oblique,
        metres(-ONE, ONE, ZERO),
        up,
        Real::HALF,
        fix!(1e-4),
    );
}

#[test]
fn a_ray_hits_the_far_end_of_a_long_capsule_squarely() {
    let long = Capsule {
        center1: VEC3_ZERO,
        center2: metres(fix!(40.0), ZERO, ZERO),
        radius: ONE,
    };
    let input = ray(
        metres(fix!(39.0), fix!(3.0), ZERO),
        metres(ZERO, -fix!(6.0), ZERO),
    );
    let point = metres(fix!(39.0), ONE, ZERO);
    let up = metres(ZERO, ONE, ZERO);
    let third = ONE / fix!(3.0);
    let output = ray_cast_capsule(&long, &input);
    assert_hit(output, input, point, up, third, EIGHT_STEPS);
}

#[test]
fn a_ray_hits_the_round_ends_of_a_capsule() {
    let along = ray(
        metres(fix!(5.0), ZERO, ZERO),
        metres(-fix!(8.0), ZERO, ZERO),
    );
    assert_hit(
        ray_cast_capsule(&LYING, &along),
        along,
        metres(fix!(3.0), ZERO, ZERO),
        metres(ONE, ZERO, ZERO),
        fix!(0.25),
        EIGHT_STEPS,
    );
    for side in [ONE, -ONE] {
        let four = fix!(4.0) * side;
        let input = ray(
            metres(four, fix!(2.0), ZERO),
            metres(-four, -fix!(4.0), ZERO),
        );
        let normal = metres(DIAGONAL * side, DIAGONAL, ZERO);
        let point = metres(fix!(2.0) * side + normal.x, DIAGONAL, ZERO);
        assert_hit(
            ray_cast_capsule(&LYING, &input),
            input,
            point,
            normal,
            fix!(0.323223),
            fix!(1e-4),
        );
    }
}

#[test]
fn a_ray_misses_a_capsule_it_does_not_reach() {
    let three = fix!(3.0);
    for (from, way) in [
        (metres(ZERO, three, ZERO), metres(ZERO, fix!(4.0), ZERO)),
        (
            metres(ZERO, fix!(4.0), fix!(2.0)),
            metres(ZERO, -fix!(8.0), ZERO),
        ),
        (metres(ZERO, fix!(5.0), ZERO), metres(ZERO, -ONE, ZERO)),
        (metres(ZERO, three, ZERO), metres(fix!(8.0), ZERO, ZERO)),
        (
            metres(fix!(4.0), three, ZERO),
            metres(ZERO, -fix!(6.0), ZERO),
        ),
        (
            metres(fix!(5000.0), three, ZERO),
            metres(ZERO, -fix!(6.0), ZERO),
        ),
    ] {
        assert!(!ray_cast_capsule(&LYING, &ray(from, way)).hit);
    }
    let mut clipped = ray(metres(ZERO, three, ZERO), metres(ZERO, -fix!(6.0), ZERO));
    clipped.max_fraction = fix!(0.3);
    assert!(!ray_cast_capsule(&LYING, &clipped).hit);
    clipped.max_fraction = Real::HALF;
    let output = ray_cast_capsule(&LYING, &clipped);
    assert!(output.hit);
    assert_small(output.fraction - ONE / three, EIGHT_STEPS);
}

#[test]
fn a_capsule_without_length_is_a_ball() {
    let point = Capsule {
        center1: VEC3_ZERO,
        center2: VEC3_ZERO,
        radius: ONE,
    };
    let input = ray(
        metres(-fix!(4.0), ZERO, ZERO),
        metres(fix!(8.0), ZERO, ZERO),
    );
    let side = metres(-ONE, ZERO, ZERO);
    let output = ray_cast_capsule(&point, &input);
    assert_hit(output, input, side, side, fix!(0.375), EIGHT_STEPS);
}

#[track_caller]
fn assert_on_capsule(capsule: &Capsule, input: &RayCastInput) -> CastOutput {
    let output = ray_cast_capsule(capsule, input);
    assert!(output.hit);
    let foot = point_to_segment_distance(capsule.center1, capsule.center2, output.point);
    assert_small(distance(output.point, foot) - capsule.radius, fix!(1e-3));
    output
}

#[test]
fn a_ray_almost_along_a_capsule_still_hits_it() {
    let standing = Capsule {
        center1: VEC3_ZERO,
        center2: metres(ZERO, fix!(10.0), ZERO),
        radius: ONE,
    };
    let input = ray(
        metres(fix!(1.0001), fix!(100.0), ZERO),
        metres(-fix!(0.001), -fix!(200.0), ZERO),
    );
    let output = assert_on_capsule(&standing, &input);
    let on_ray = mul_add(input.origin, output.fraction, input.translation);
    assert_small(distance(output.point, on_ray), fix!(1e-3));

    let from_far = ray(
        metres(-fix!(1000.0), fix!(1.0001), ZERO),
        metres(fix!(2000.0), -fix!(0.001), ZERO),
    );
    assert_on_capsule(&LYING, &from_far);
}

type Point = [f64; 3];

fn point_f64(value: Vec3) -> Point {
    [to_f64(value.x), to_f64(value.y), to_f64(value.z)]
}

fn dot_f64(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn error_of_hit(input: &RayCastInput, axis: Point, point: Vec3) -> f64 {
    let origin = point_f64(input.origin);
    let way = point_f64(input.translation);
    let long = dot_f64(way, way).sqrt();
    let way = way.map(|part| part / long);
    let across = |v: Point| -> Point {
        let share = dot_f64(v, axis);
        std::array::from_fn(|i| v[i] - share * axis[i])
    };
    let (from, slope) = (across(origin), across(way));
    let a = dot_f64(slope, slope);
    let b = 2.0 * dot_f64(from, slope);
    let c = dot_f64(from, from) - 1.0;
    let time = (-b - (b * b - 4.0 * a * c).sqrt()) / (2.0 * a);
    let place = point_f64(point);
    let miss: Point = std::array::from_fn(|i| place[i] - origin[i] - time * way[i]);
    dot_f64(miss, miss).sqrt()
}

#[test]
fn a_ray_from_very_far_away_hits_the_right_place() {
    let top = metres(ZERO, ZERO, ONE);
    for (metres_away, limit) in [
        (10, 0.0),
        (100, 0.0),
        (1_000, 0.0),
        (10_000, 0.0),
        (100_000, 0.0),
        (1_000_000, 0.5),
    ] {
        let away = Real::from_int(metres_away);
        let limit = f64::max(limit, 16.0 * metres_away as f64 / 65536.0 + 2.0e-6);
        for x in [-fix!(0.7), ZERO, fix!(0.7)] {
            for y in [-fix!(0.7), ZERO, fix!(0.7)] {
                let slant = normalize(metres(x, y, ONE));
                let input = ray(mul_add(top, away, slant), mul_sv(-fix!(2.0) * away, slant));
                let ball = ray_cast_sphere(&UNIT_BALL, &input);
                assert!(ball.hit);
                assert!(error_of_hit(&input, [0.0; 3], ball.point) < limit);
                let capsule = ray_cast_capsule(&LYING, &input);
                assert!(capsule.hit);
                assert!(error_of_hit(&input, [1.0, 0.0, 0.0], capsule.point) < limit);
                for output in [ball, capsule] {
                    let on_ray = mul_add(input.origin, output.fraction, input.translation);
                    let rounding = length(input.translation) * Real::from_raw(2);
                    assert_small(distance(output.point, on_ray), rounding + EIGHT_STEPS);
                }
            }
        }
    }
}

#[test]
fn a_hollow_ball_is_hit_from_inside_and_outside() {
    let way = metres(ONE, ZERO, ZERO);
    let long = |from: Real| RayCastInput {
        max_fraction: fix!(100.0),
        ..ray(metres(from, ZERO, ZERO), way)
    };
    let outside = ray_cast_hollow_sphere(&UNIT_BALL, &long(-fix!(4.0)));
    assert!(outside.hit);
    assert_small(outside.fraction - fix!(3.0), EIGHT_STEPS);
    assert_near(outside.point, metres(-ONE, ZERO, ZERO), EIGHT_STEPS);
    let inside = ray_cast_hollow_sphere(&UNIT_BALL, &long(Real::HALF));
    assert!(inside.hit);
    assert_small(inside.fraction - Real::HALF, EIGHT_STEPS);
    assert_near(inside.normal, way, EIGHT_STEPS);
    assert!(!ray_cast_hollow_sphere(&UNIT_BALL, &long(fix!(2.0))).hit);
    let short = ray(metres(-fix!(4.0), ZERO, ZERO), way);
    assert!(!ray_cast_hollow_sphere(&UNIT_BALL, &short).hit);
    let wide = ray(metres(-fix!(4.0), fix!(1.5), ZERO), way);
    assert!(!ray_cast_hollow_sphere(&UNIT_BALL, &wide).hit);
}

#[test]
fn a_ray_is_valid_up_to_a_limited_fraction() {
    let mut input = ray(VEC3_ZERO, metres(ONE, ZERO, ZERO));
    assert!(is_valid_ray(&input));
    for fraction in [-Real::EPSILON, fix!(1.0e5), Real::INVALID] {
        input.max_fraction = fraction;
        assert!(!is_valid_ray(&input));
    }
    input.max_fraction = ONE;
    input.origin.y = Real::INVALID;
    assert!(!is_valid_ray(&input));
}

#[test]
fn a_ball_weighs_what_its_formula_says() {
    let ball = Sphere {
        center: metres(ONE, ZERO, ZERO),
        radius: ONE,
    };
    let data = compute_sphere_mass(&ball, ONE);
    let mass = fix!(4.0) / fix!(3.0) * PI;
    assert_small(data.mass - mass, EIGHT_STEPS);
    assert_eq!(data.center, ball.center);
    let inertia = fix!(2.0) / fix!(5.0) * mass;
    for part in [data.inertia.cx.x, data.inertia.cy.y, data.inertia.cz.z] {
        assert_small(part - inertia, EIGHT_STEPS);
    }
}

fn unit_capsule() -> Capsule {
    Capsule {
        center1: metres(-ONE, ZERO, ZERO),
        center2: metres(ONE, ZERO, ZERO),
        radius: ONE,
    }
}

fn points_around_a_capsule() -> Vec<Vec3> {
    let step = PI / fix!(3.0);
    let quarter = Real::HALF * PI;
    let mut points = Vec::new();
    for (end, start) in [(ONE, -quarter), (-ONE, quarter)] {
        for ring in 0..4 {
            let tilt = start + step * Real::from_int(ring);
            for corner in 0..4 {
                let turn = -quarter + step * Real::from_int(corner);
                points.push(metres(
                    end + cos(tilt),
                    sin(tilt) * cos(turn),
                    sin(tilt) * sin(turn),
                ));
            }
        }
    }
    points
}

fn weights(mass: Real, inertia: Matrix3) -> [Real; 4] {
    [mass, inertia.cx.x, inertia.cy.y, inertia.cz.z]
}

#[test]
fn a_capsule_weighs_between_a_hull_inside_it_and_a_box_around_it() {
    let data = compute_capsule_mass(&unit_capsule(), ONE);
    let capsule = weights(data.mass, data.inertia);
    let around = make_box_hull(fix!(2.0), ONE, ONE);
    let heavier = weights(around.base.volume, around.base.central_inertia);
    let inside = create_hull(&points_around_a_capsule(), 32).unwrap();
    let lighter = weights(inside.volume, inside.central_inertia);
    for index in 0..4 {
        assert!(lighter[index] < capsule[index]);
        assert!(capsule[index] < heavier[index]);
    }
}

#[test]
fn a_very_short_capsule_still_turns_its_inertia() {
    let short = Real::from_raw(80);
    let along_x = Capsule {
        center1: metres(-short, ZERO, ZERO),
        center2: metres(short, ZERO, ZERO),
        radius: ONE,
    };
    let along_y = Capsule {
        center1: metres(ZERO, -short, ZERO),
        center2: metres(ZERO, short, ZERO),
        radius: ONE,
    };
    let density = fix!(1000.0);
    let lying = compute_capsule_mass(&along_x, density);
    let standing = compute_capsule_mass(&along_y, density);
    assert_eq!(lying.mass, standing.mass);
    let tolerance = fix!(0.2);
    assert_small(lying.inertia.cx.x - standing.inertia.cy.y, tolerance);
    assert_small(lying.inertia.cy.y - standing.inertia.cx.x, tolerance);
    assert!(lying.inertia.cy.y - lying.inertia.cx.x > fix!(1.5));
}

#[test]
fn bounds_hold_the_whole_shape_and_its_sweep() {
    let ball = Sphere {
        center: metres(ONE, ZERO, ZERO),
        radius: ONE,
    };
    let two = fix!(2.0);
    let bounds = compute_sphere_aabb(&ball, TRANSFORM_IDENTITY);
    assert_eq!(bounds.lower_bound, metres(ZERO, -ONE, -ONE));
    assert_eq!(bounds.upper_bound, metres(two, ONE, ONE));
    let bounds = compute_capsule_aabb(&unit_capsule(), TRANSFORM_IDENTITY);
    assert_eq!(bounds.lower_bound, metres(-two, -ONE, -ONE));
    assert_eq!(bounds.upper_bound, metres(two, ONE, ONE));

    let turned = Transform {
        p: metres(fix!(5.0), -fix!(3.0), ONE),
        q: make_quat_from_axis_angle(metres(ZERO, ZERO, ONE), Real::HALF * PI),
    };
    let swept = compute_swept_sphere_aabb(&ball, TRANSFORM_IDENTITY, turned);
    assert_near(
        swept.lower_bound,
        metres(ZERO, -fix!(3.0), -ONE),
        EIGHT_STEPS,
    );
    assert_near(swept.upper_bound, metres(fix!(6.0), ONE, two), EIGHT_STEPS);
    let swept = compute_swept_capsule_aabb(&unit_capsule(), TRANSFORM_IDENTITY, turned);
    assert_near(
        swept.lower_bound,
        metres(-two, -fix!(5.0), -ONE),
        EIGHT_STEPS,
    );
    assert_near(swept.upper_bound, metres(fix!(6.0), ONE, two), EIGHT_STEPS);
}

#[test]
fn an_overlap_needs_the_surfaces_to_meet() {
    let place = Transform {
        p: metres(fix!(10.0), ZERO, ZERO),
        q: QUAT_IDENTITY,
    };
    let probe = |y: Real| make_proxy(&[metres(fix!(10.0), y, ZERO)], Real::HALF);
    assert!(overlap_sphere(&UNIT_BALL, place, &probe(fix!(1.49))));
    assert!(!overlap_sphere(&UNIT_BALL, place, &probe(fix!(1.51))));
    assert!(overlap_capsule(&LYING, place, &probe(fix!(1.49))));
    assert!(!overlap_capsule(&LYING, place, &probe(fix!(1.51))));
    assert!(!overlap_sphere(
        &UNIT_BALL,
        TRANSFORM_IDENTITY,
        &probe(ZERO)
    ));
}

#[test]
fn a_moving_ball_stops_at_a_ball_and_at_a_capsule() {
    let input = ShapeCastInput {
        proxy: make_proxy(&[metres(ZERO, fix!(5.0), ZERO)], Real::HALF),
        translation: metres(ZERO, -fix!(5.0), ZERO),
        max_fraction: ONE,
        can_encroach: false,
    };
    for output in [
        shape_cast_sphere(&UNIT_BALL, &input),
        shape_cast_capsule(&LYING, &input),
    ] {
        assert!(output.hit);
        assert_small(output.fraction - fix!(0.701), fix!(0.0005));
        assert_near(output.normal, metres(ZERO, ONE, ZERO), EIGHT_STEPS);
        assert_near(output.point, metres(ZERO, ONE, ZERO), EIGHT_STEPS);
    }
}

fn lying_capsule(height: Real, radius: Real) -> Capsule {
    Capsule {
        center1: metres(-ONE, height, ZERO),
        center2: metres(ONE, height, ZERO),
        radius,
    }
}

fn half_ball() -> Sphere {
    Sphere {
        center: VEC3_ZERO,
        radius: Real::HALF,
    }
}

#[test]
fn a_mover_far_from_a_shape_gets_no_plane() {
    let mut result = PlaneResult::default();
    let far = Capsule {
        center1: metres(fix!(4.0), fix!(3.0), ZERO),
        center2: metres(fix!(6.0), fix!(3.0), ZERO),
        radius: fix!(0.2),
    };
    assert_eq!(collide_mover_and_sphere(&mut result, &half_ball(), &far), 0);
    let shape = lying_capsule(ZERO, fix!(0.3));
    let far = lying_capsule(fix!(5.0), fix!(0.2));
    assert_eq!(collide_mover_and_capsule(&mut result, &shape, &far), 0);
    assert_eq!(result, PlaneResult::default());
}

#[test]
fn a_mover_touching_a_shape_is_pushed_straight_out() {
    let mut result = PlaneResult::default();
    let mover = lying_capsule(fix!(0.6), fix!(0.2));
    let count = collide_mover_and_sphere(&mut result, &half_ball(), &mover);
    assert_eq!(count, 1);
    assert!(result.plane.normal.y > fix!(0.99) && is_normalized(result.plane.normal));
    assert_small(result.plane.offset - fix!(0.1), EIGHT_STEPS);
    assert_eq!(result.point, VEC3_ZERO);

    let shape = lying_capsule(ZERO, fix!(0.3));
    let mover = lying_capsule(fix!(0.4), fix!(0.2));
    let count = collide_mover_and_capsule(&mut result, &shape, &mover);
    assert_eq!(count, 1);
    assert!(result.plane.normal.y > fix!(0.99) && is_normalized(result.plane.normal));
    assert_small(result.plane.offset - fix!(0.1), EIGHT_STEPS);
    assert_eq!(result.point.y, ZERO);
}

#[test]
fn a_mover_deep_inside_a_shape_is_pushed_across_its_axis() {
    let mut result = PlaneResult::default();
    let mover = lying_capsule(ZERO, fix!(0.2));
    let shape = lying_capsule(ZERO, fix!(0.3));
    let count = collide_mover_and_sphere(&mut result, &half_ball(), &mover);
    assert_eq!(count, 1);
    assert!(is_normalized(result.plane.normal));
    assert_small(result.plane.normal.x, EIGHT_STEPS);
    assert_small(result.plane.offset - fix!(0.7), EIGHT_STEPS);

    let count = collide_mover_and_capsule(&mut result, &shape, &mover);
    assert_eq!(count, 1);
    assert!(is_normalized(result.plane.normal));
    assert_small(result.plane.normal.x, EIGHT_STEPS);
    assert_small(result.plane.offset - Real::HALF, EIGHT_STEPS);

    let crossing = Capsule {
        center1: metres(ZERO, ZERO, -ONE),
        center2: metres(ZERO, ZERO, ONE),
        radius: fix!(0.2),
    };
    let count = collide_mover_and_capsule(&mut result, &shape, &crossing);
    assert_eq!(count, 1);
    assert!(is_normalized(result.plane.normal));
    assert_small(result.plane.normal.x, EIGHT_STEPS);
    assert_small(result.plane.normal.z, EIGHT_STEPS);
    assert_small(result.plane.offset - Real::HALF, EIGHT_STEPS);

    let point = Capsule {
        center1: VEC3_ZERO,
        center2: VEC3_ZERO,
        radius: fix!(0.2),
    };
    let up = metres(ZERO, ONE, ZERO);
    assert_eq!(
        collide_mover_and_sphere(&mut result, &half_ball(), &point),
        1
    );
    assert_eq!(result.plane.normal, up);
    assert_eq!(collide_mover_and_capsule(&mut result, &shape, &point), 1);
    assert_eq!(result.plane.normal, up);
}

#[test]
fn a_surface_material_survives_its_bytes() {
    let plain = default_surface_material();
    assert_eq!(plain, SurfaceMaterial::default());
    assert_eq!(plain.friction, fix!(0.6));
    assert_eq!((plain.restitution, plain.rolling_resistance), (ZERO, ZERO));
    let material = SurfaceMaterial {
        friction: fix!(0.25),
        restitution: fix!(0.5),
        rolling_resistance: fix!(0.125),
        tangent_velocity: sub(VEC3_ZERO, metres(ONE, fix!(2.0), fix!(3.0))),
        user_material_id: 0x0123456789ABCDEF,
        custom_color: 0xFF8040,
    };
    let bytes = material.to_bytes();
    assert_eq!(bytes.len(), SURFACE_MATERIAL_SIZE);
    assert_eq!(bytes[0..8], fix!(0.25).raw().to_le_bytes());
    assert_eq!(bytes[48..56], 0x0123456789ABCDEFu64.to_le_bytes());
    assert_eq!(SurfaceMaterial::from_bytes(&bytes), material);
}
