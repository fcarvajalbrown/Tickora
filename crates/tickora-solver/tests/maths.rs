mod common;

use common::{from_f64, to_f64, xorshift};
use tickora_solver::fix;
use tickora_solver::inverse::*;
use tickora_solver::math_functions::*;
use tickora_solver::real::{FIXED30_ONE, Fixed30, Real};
use tickora_solver::trig::{exp2, log2, pow};

fn raw(value: i64) -> Real {
    Real::from_raw(value)
}

fn raw_vec3(x: i64, y: i64, z: i64) -> Vec3 {
    Vec3::new(raw(x), raw(y), raw(z))
}

fn inverse_vec3(x: i64, y: i64, z: i64) -> InverseVec3 {
    InverseVec3 {
        x: Inverse::from_raw(x),
        y: Inverse::from_raw(y),
        z: Inverse::from_raw(z),
    }
}

fn inverse_matrix(rows: [[i64; 3]; 3]) -> InverseMatrix3 {
    let column = |c: [i64; 3]| inverse_vec3(c[0], c[1], c[2]);
    InverseMatrix3 {
        cx: column(rows[0]),
        cy: column(rows[1]),
        cz: column(rows[2]),
    }
}

fn inverse_mat2(columns: [[i64; 2]; 2]) -> InverseMat2 {
    let column = |c: [i64; 2]| InverseVec2 {
        x: Inverse::from_raw(c[0]),
        y: Inverse::from_raw(c[1]),
    };
    InverseMat2 {
        cx: column(columns[0]),
        cy: column(columns[1]),
    }
}

#[track_caller]
fn assert_small(value: Real, tolerance: Real) {
    assert!(value.abs() <= tolerance, "{value:?} above {tolerance:?}");
}

#[track_caller]
fn assert_near(a: Vec3, b: Vec3, steps: i64) {
    assert_small(a.x - b.x, raw(steps));
    assert_small(a.y - b.y, raw(steps));
    assert_small(a.z - b.z, raw(steps));
}

#[track_caller]
fn assert_near2(a: Vec2, b: Vec2, steps: i64) {
    assert_small(a.x - b.x, raw(steps));
    assert_small(a.y - b.y, raw(steps));
}

#[track_caller]
fn assert_near_quat(a: Quat, b: Quat, steps: i64) {
    assert_near(a.v, b.v, steps);
    assert_small(a.s - b.s, raw(steps));
}

#[test]
fn solve2_inverse_scale() {
    for bits in [32, 40, 54] {
        let scale = 1i64 << bits;
        let side = 1i64 << (bits - INVERSE_EXTRA_BITS);
        let m = inverse_mat2([[3 * scale, scale], [scale, 2 * scale]]);
        let x = solve2_across_scales(m, Vec2::new(raw(3 * side), raw(-4 * side)));
        assert_eq!(x, Vec2::new(fix!(2.0), -fix!(3.0)));
    }
    let diagonal = 1i64 << 47;
    let m = inverse_mat2([[diagonal, 0], [0, diagonal]]);
    for delta in -1..=1 {
        let side = (1i64 << 40) + delta;
        let x = solve2_across_scales(m, Vec2::new(raw(side), raw(-side)));
        let expected = (1i64 << 33) - (delta < 0) as i64;
        assert_eq!(x, Vec2::new(raw(expected), raw(-expected)));
    }
    let singular = inverse_mat2([[diagonal, diagonal], [diagonal, diagonal]]);
    let x = solve2_across_scales(singular, Vec2::new(Real::ONE, -Real::ONE));
    assert_eq!(x, VEC2_ZERO);
}

#[test]
fn solve3_inverse_scale() {
    for bits in [24, 32, 40, 41, 54, 60] {
        for sign in [-1, 1] {
            let s = sign * (1i64 << bits);
            let r = sign * (1i64 << (bits - INVERSE_EXTRA_BITS));
            let m = inverse_matrix([[4 * s, s, 0], [s, 3 * s, s], [0, s, 2 * s]]);
            let x = solve3_across_scales(m, raw_vec3(5 * r, -3 * r, 5 * r));
            assert_eq!(x, Vec3::new(fix!(2.0), -fix!(3.0), fix!(4.0)));
            assert_eq!(solve3_across_scales(m, VEC3_ZERO), VEC3_ZERO);
        }
    }
    let small = inverse_matrix([[6, 0, 0], [0, 70369, 0], [0, 0, 6]]);
    let x = solve3_across_scales(small, raw_vec3(1, -1, 2));
    assert_eq!(
        x,
        raw_vec3((1 << 40) / 6, -((1 << 40) / 70369), (2 << 40) / 6)
    );

    let s = 1i64 << 40;
    let diagonal = inverse_matrix([[s, 0, 0], [0, s, 0], [0, 0, s]]);
    for value in 63..=65 {
        let x = solve3_across_scales(diagonal, raw_vec3(value, -value, value));
        assert_eq!(x, raw_vec3(value, -value, value));
    }
    let singular = inverse_matrix([[s; 3]; 3]);
    let x = solve3_across_scales(singular, Vec3::new(Real::ONE, -Real::ONE, Real::ONE));
    assert_eq!(x, VEC3_ZERO);
}

#[test]
fn skew_sandwich_matches_the_two_products() {
    let matrix_bits = [6, 16, 24, 40, 54, 60];
    let anchor_bits = [27, 24, 16, 20, 12, 8];
    let mut rng = 0x257837492019bc43u64;
    for (matrix_bits, anchor_bits) in matrix_bits.into_iter().zip(anchor_bits) {
        for trial in 0..1024 {
            let mut values = [0i64; 12];
            for (index, value) in values.iter_mut().enumerate() {
                rng = rng
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let bits = if index < 9 { matrix_bits } else { anchor_bits };
                let magnitude = (rng & ((1 << bits) - 1)) as i64;
                *value = if rng >> 63 == 1 {
                    -magnitude
                } else {
                    magnitude
                };
            }
            if trial % 8 == 0 {
                values[9] = 0;
            }
            if trial % 8 == 1 {
                values[0] = 1;
                values[10] = Real::HALF.raw();
            }
            let vector = |at: usize| raw_vec3(values[at], values[at + 1], values[at + 2]);
            let m = Matrix3 {
                cx: vector(0),
                cy: vector(3),
                cz: vector(6),
            };
            let r = vector(9);
            let skew = skew(r);
            assert_eq!(skew_sandwich(m, r), mul_mm(skew, mul_mm(m, skew)));
        }
    }
}

#[test]
fn vendored_fixed() {
    let mut length = Real::ZERO;
    let n = get_length_and_normalize(&mut length, raw_vec3(1, 1, 1));
    assert_eq!(length, raw(1));
    assert!(is_normalized(n));
    let tiny = Quat::new(raw_vec3(1, 1, 0), Real::ZERO);
    assert!(is_normalized_quat(normalize_quat(tiny)));
    assert!(!is_normalized(Vec3::new(
        raw(1 << 40),
        Real::ONE,
        Real::ZERO
    )));

    let mut angle = Real::ZERO;
    let small = Quat::new(raw_vec3(128, 0, 0), Real::ONE);
    let axis = get_axis_angle(&mut angle, small);
    assert!(angle > Real::ZERO && is_normalized(axis));
    assert!(get_swing_angle(small) > Real::ZERO);

    let far = raw_vec3(1 << 62, 0, 0);
    let point = Aabb {
        lower_bound: far,
        upper_bound: far,
    };
    assert_eq!(aabb_center(point).x, far.x);
    assert_eq!(aabb_extents(point).x, Real::ZERO);

    let extent = fix!(8.0);
    let corner = Vec3::new(extent, extent, extent);
    let bounds = Aabb {
        lower_bound: neg(corner),
        upper_bound: corner,
    };
    let t = Transform::new(VEC3_ZERO, Quat::new(raw_vec3(0, 0, 46341), raw(46341)));
    let bound = aabb_transform(t, bounds);
    let p = transform_point(t, Vec3::new(extent, Real::ZERO, Real::ZERO));
    let (lower, upper) = (bound.lower_bound, bound.upper_bound);
    assert!(lower.x <= p.x && p.x <= upper.x);
    assert!(lower.y <= p.y && p.y <= upper.y);
    assert!(lower.z <= p.z && p.z <= upper.z);
}

#[test]
fn sine_cosine_and_arc_tangent_sweep() {
    let mut t = -10.0;
    while t < 10.0 {
        let angle = from_f64(std::f64::consts::PI * t);
        let cs = compute_cos_sin(angle);
        assert_small(cs.cosine - from_f64(to_f64(angle).cos()), fix!(0.002));
        assert_small(cs.sine - from_f64(to_f64(angle).sin()), fix!(0.002));

        let mut difference = (atan2(cs.sine, cs.cosine) - unwind_angle(angle)).abs();
        if difference > PI {
            difference = (difference - (PI + PI)).abs();
        }
        assert_small(difference, fix!(0.002));
        t += 0.01;
    }
}

#[test]
fn arc_tangent_grid() {
    let check = |y: Real, x: Real| {
        let expected = from_f64(to_f64(y).atan2(to_f64(x)));
        assert_small(atan2(y, x) - expected, fix!(0.0001));
    };
    let mut y = -1.0;
    while y <= 1.0 {
        let mut x = -1.0;
        while x <= 1.0 {
            let (fy, fx) = (from_f64(y), from_f64(x));
            if fx != Real::ZERO || fy != Real::ZERO {
                check(fy, fx);
            }
            x += 0.01;
        }
        y += 0.01;
    }
    check(fix!(1.0), Real::ZERO);
    check(-fix!(1.0), Real::ZERO);
    check(Real::ZERO, fix!(1.0));
    check(Real::ZERO, -fix!(1.0));
    assert_eq!(atan2(Real::ZERO, Real::ZERO), Real::ZERO);
}

#[test]
fn vectors_and_transforms() {
    let one = VEC3_ONE;
    let two = Vec3::new(fix!(2.0), fix!(2.0), fix!(2.0));
    assert_eq!(add(one, two), Vec3::new(fix!(3.0), fix!(3.0), fix!(3.0)));
    assert_eq!(sub(VEC3_ZERO, two), neg(two));
    let four = add(two, two);
    assert!(four.x != fix!(5.0) && four.y != fix!(5.0));

    let axis = normalize(Vec3::new(-fix!(0.75), fix!(0.5), fix!(1.0)));
    let transform1 = Transform::new(Vec3::new(-fix!(2.0), fix!(3.0), fix!(0.0)), QUAT_IDENTITY);
    let transform2 = Transform::new(VEC3_AXIS_X, make_quat_from_axis_angle(axis, PI));
    let transform = mul_transforms(transform2, transform1);

    let v = transform_point(transform2, transform_point(transform1, two));
    let u = transform_point(transform, two);
    assert_small(u.x - v.x, raw(10));
    assert_small(u.y - v.y, raw(10));

    let v = inv_transform_point(transform1, transform_point(transform1, two));
    assert_small(v.x - two.x, raw(8));
    assert_small(v.y - two.y, raw(8));

    let relative = inv_mul_transforms(transform1, transform2);
    let v = inv_transform_point(transform1, transform_point(transform2, two));
    let u = transform_point(relative, two);
    assert_small(u.x - v.x, raw(10));
    assert_small(u.y - v.y, raw(10));
}

#[test]
fn quaternions() {
    let down = Vec3::new(fix!(0.0), -fix!(1.0), fix!(0.0));
    let q1 = make_quat_from_axis_angle(VEC3_AXIS_Z, -fix!(0.5) * PI);
    let q2 = compute_quat_between_unit_vectors(VEC3_AXIS_X, down);
    assert_near_quat(q1, q2, 8);

    let q3 = normalize_quat(Quat::new(
        Vec3::new(fix!(1.0), -fix!(2.0), fix!(3.0)),
        fix!(4.0),
    ));
    let q4 = inv_mul_quat(q3, q1);
    assert_near_quat(q1, mul_quat(q3, q4), 8);

    let q6 = compute_quat_between_unit_vectors(VEC3_AXIS_Y, down);
    assert_small(q6.s, raw(8));
}

#[test]
fn turns_between_unit_vectors() {
    let v = normalize(Vec3::new(fix!(0.2), -fix!(0.5), fix!(3.0)));
    let step = fix!(0.02);
    let grid: Vec<Real> = std::iter::successors(Some(-Real::ONE), |&a| Some(a + step))
        .take_while(|&a| a <= Real::ONE)
        .collect();
    let mut checked = 0;
    for &z in &grid {
        for &y in &grid {
            for &x in &grid {
                if x == Real::ZERO && y == Real::ZERO && z == Real::ZERO {
                    continue;
                }
                let u = normalize(Vec3::new(x, y, z));
                if !is_normalized(u) {
                    continue;
                }
                checked += 1;
                let r = compute_quat_between_unit_vectors(v, u);
                assert!(is_valid_quat(r));
                let w = rotate_vector(r, v);
                let triple = scalar_triple_product(r.v, u, w);
                assert_small(dot(r.v, cross(u, w)) - triple, raw(8));

                let half_length = (fix!(0.5) * (Real::ONE + dot(u, v)))
                    .max(Real::EPSILON)
                    .sqrt();
                let tolerance = fix!(0.001) + fix!(0.0008) / half_length;
                assert_small(w.x - u.x, tolerance);
                assert_small(w.y - u.y, tolerance);
                assert_small(w.z - u.z, tolerance);
                assert_small(get_twist_angle(r), PI + raw(2));
            }
        }
    }
    println!("turns: {checked} of {} points", grid.len().pow(3));
    assert_eq!(checked, 1_000_000);

    let q = Quat::new(
        Vec3::new(-fix!(0.0558656752), -fix!(0.188799798), fix!(0.00689807534)),
        -fix!(0.980401039),
    );
    assert_small(get_twist_angle(q), PI + raw(2));
}

#[test]
fn matrix3_inverse() {
    let m = Matrix3 {
        cx: Vec3::new(fix!(3.0), fix!(1.0), -fix!(1.0)),
        cy: Vec3::new(-fix!(1.0), fix!(3.0), fix!(1.0)),
        cz: Vec3::new(fix!(1.0), -fix!(1.0), fix!(3.0)),
    };
    let inverse = invert_matrix(m);
    let product = mul_mm(m, inverse);
    assert_near(product.cx, VEC3_AXIS_X, 32);
    assert_near(product.cy, VEC3_AXIS_Y, 32);
    assert_near(product.cz, VEC3_AXIS_Z, 32);

    let v = Vec3::new(fix!(1.0), -fix!(2.0), fix!(3.0));
    assert_near(v, mul_mv(inverse, mul_mv(m, v)), 32);
    assert_near(mul_mv(inverse, v), solve3(m, v), 32);
}

#[test]
fn matrix2_inverse() {
    let m = Mat2 {
        cx: Vec2::new(fix!(3.0), fix!(1.0)),
        cy: Vec2::new(-fix!(1.0), fix!(3.0)),
    };
    let inverse = invert2(m);
    let product = mul_mm2(m, inverse);
    assert_near2(product.cx, Vec2::new(fix!(1.0), fix!(0.0)), 8);
    assert_near2(product.cy, Vec2::new(fix!(0.0), fix!(1.0)), 8);

    let v = Vec2::new(fix!(1.0), -fix!(2.0));
    assert_near2(v, mul_mv2(inverse, mul_mv2(m, v)), 8);
    let u = solve2(m, v);
    assert_near2(mul_mv2(inverse, v), u, 8);
    assert_near2(mul_mv2(m, u), v, 10);
}

#[test]
fn numbers_survive_the_way_through_f64() {
    let mut seed = 12345u32;
    for _ in 0..100 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let integer = Real::from_int((seed % 32768) as i64);
        let a = fix!(2.0) * raw(integer.raw() / 32767) - fix!(1.0);
        assert_eq!(from_f64(to_f64(a)), a);
    }
}

#[test]
fn twist_follows_the_blend() {
    let q2 = make_quat_from_axis_angle(VEC3_AXIS_Z, fix!(0.5) * PI);
    for i in 0..=100 {
        let alpha = Real::from_int(i) / Real::from_int(100);
        let angle = get_twist_angle(nlerp(QUAT_IDENTITY, q2, alpha));
        assert_small(alpha * fix!(0.5) * PI - angle, DEG_TO_RAD);
    }
}

#[test]
fn perpendicular_of_a_unit_vector() {
    let normal = Vec3::new(fix!(0.504055440), fix!(0.621548057), fix!(0.599671543));
    assert_small(dot(normal, arbitrary_perp(normal)), raw(2));
}

#[test]
fn world_positions() {
    let a = Vec3::new(fix!(3.0), -fix!(5.0), fix!(2.0));
    let b = Vec3::new(fix!(1.0), fix!(4.0), -fix!(6.0));
    let (pa, pb) = (to_pos(a), to_pos(b));
    let difference = sub(a, b);
    assert_eq!(sub_pos(pa, pb), difference);
    assert_eq!(sub_pos(offset_pos(pb, difference), pa), VEC3_ZERO);
    assert_eq!(to_vec3(pa), a);
    assert!(is_valid_position(pa));

    let axis = normalize(Vec3::new(fix!(0.3), -fix!(0.7), fix!(0.5)));
    let ta = Transform::new(a, make_quat_from_axis_angle(axis, fix!(0.4)));
    let tb = Transform::new(b, make_quat_from_axis_angle(axis, -fix!(1.1)));
    let (wa, wb) = (make_world_transform(ta), make_world_transform(tb));
    assert!(is_valid_world_transform(wa));

    let expected = inv_mul_transforms(ta, tb);
    let relative = inv_mul_world_transforms(wa, wb);
    assert_near(relative.p, expected.p, 8);
    assert_small(relative.q.s - expected.q.s, raw(8));

    let local = Vec3::new(fix!(0.5), -fix!(0.25), fix!(1.5));
    let back = inv_transform_world_point(wa, transform_world_point(wa, local));
    assert_near(back, local, 8);

    let relative = inv_mul_world_transforms(wa, mul_world_transforms(wa, tb));
    assert_near(relative.p, tb.p, 8);
}

#[test]
fn exp2_log2_and_pow() {
    assert_eq!(log2(Real::ONE), Real::ZERO);
    assert_eq!(log2(fix!(2.0)), Real::ONE);
    assert_eq!(log2(fix!(0.5)), -Real::ONE);
    assert_eq!(exp2(Real::ZERO), Real::ONE);
    assert_eq!(exp2(Real::ONE), fix!(2.0));
    assert_eq!(exp2(-Real::ONE), fix!(0.5));
    assert_eq!(log2(Real::ZERO), Real::INVALID);
    assert_eq!(log2(-Real::ONE), Real::INVALID);
    assert_eq!(pow(Real::ZERO, Real::ONE), Real::ZERO);
    assert_eq!(pow(-Real::ONE, Real::ONE), Real::ZERO);
    assert_eq!(pow(fix!(1.5), Real::ZERO), Real::ONE);
    assert_eq!(exp2(fix!(47.0) + Real::EPSILON), Real::MAX);
    assert_eq!(exp2(fix!(-18.0)), Real::ZERO);

    for index in 0..=896 {
        let value = from_f64((-14.0 + index as f64 * 0.03125).exp2());
        if value > Real::ZERO {
            assert!((to_f64(log2(value)) - to_f64(value).log2()).abs() < 3.1e-5);
        }
    }
    for index in 0..=2048 {
        let t = from_f64(-16.0 + index as f64 * 0.015625);
        let expected = to_f64(t).exp2();
        let bound = 3.1e-5 * expected.max(1.0) + 3.1e-5;
        assert!((to_f64(exp2(t)) - expected).abs() < bound);
    }

    let mut worst_relative = 0.0f64;
    let mut worst_margin = 0.0f64;
    let mut base = 0.00006103515625;
    while base <= 2.0 {
        for index in 0..=60 {
            let fixed_base = from_f64(base);
            let exponent = from_f64(0.25 + index as f64 * 0.0625);
            if fixed_base <= Real::ZERO {
                continue;
            }
            let expected = to_f64(fixed_base).powf(to_f64(exponent));
            let error = (to_f64(pow(fixed_base, exponent)) - expected).abs();
            worst_margin = worst_margin.max(error / (2.0 / 65536.0 + 1.0e-4 * expected));
            if expected >= 0.5 {
                worst_relative = worst_relative.max(error / expected);
            }
        }
        base *= 1.0442737824274138;
    }
    println!("pow: worst {worst_relative:.3e} relative, {worst_margin:.2} of the bound");
    assert!(worst_relative < 1.0e-4);
    assert!(worst_margin < 1.0);
}

fn fixed30(value: f64) -> Fixed30 {
    let half = if value >= 0.0 { 0.5 } else { -0.5 };
    Fixed30::from_raw((value * FIXED30_ONE as f64 + half) as i32)
}

fn fixed30_to_f64(value: Fixed30) -> f64 {
    value.raw() as f64 / FIXED30_ONE as f64
}

fn quat30(raws: [i32; 4]) -> Quat30 {
    Quat30 {
        x: Fixed30::from_raw(raws[0]),
        y: Fixed30::from_raw(raws[1]),
        z: Fixed30::from_raw(raws[2]),
        w: Fixed30::from_raw(raws[3]),
    }
}

#[test]
fn quaternions_of_thirty_bits() {
    for index in 0..=1024 {
        let a = from_f64(-1.0 + index as f64 * 0.001953125);
        assert_eq!(Fixed30::from_real(a).to_real(), a);
    }
    assert_eq!(Fixed30::from_raw(1 << 13).to_real(), raw(1));
    assert_eq!(Fixed30::from_raw((1 << 13) - 1).to_real(), raw(0));
    assert_eq!(Fixed30::from_real(fix!(3.0)).raw(), i32::MAX);
    assert_eq!(Fixed30::from_real(fix!(-3.0)).raw(), i32::MIN);

    let third = fixed30(0.333333333333);
    assert!((fixed30_to_f64(third) - 0.333333333333).abs() < 1.0e-9);
    assert_eq!(fixed30(fixed30_to_f64(third)), third);

    let q = Quat30 {
        x: fixed30(0.3),
        y: fixed30(-0.5),
        z: fixed30(0.7),
        w: fixed30(0.4),
    };
    let n = normalize_quat30(q);
    assert!(is_normalized_quat30(n));
    let parts = [n.x, n.y, n.z, n.w].map(fixed30_to_f64);
    let length = parts.iter().map(|a| a * a).sum::<f64>().sqrt();
    assert!((length - 1.0).abs() < 1.0e-8);
    let scale = fixed30_to_f64(q.x) / parts[0];
    assert!((fixed30_to_f64(q.y) / parts[1] - scale).abs() < 1.0e-6);
    assert!(n.x.raw().abs() <= FIXED30_ONE && n.w.raw().abs() <= FIXED30_ONE);

    let identity = quat30([0, 0, 0, FIXED30_ONE]);
    assert_eq!(normalize_quat30(identity), identity);
    assert_eq!(normalize_quat30(quat30([0; 4])), identity);

    let extreme = quat30([i32::MIN; 4]);
    assert!(!is_normalized_quat30(extreme));
    let n = normalize_quat30(extreme);
    assert!(is_normalized_quat30(n));
    assert_eq!(n, quat30([-(FIXED30_ONE / 2); 4]));

    let q = make_quat_from_axis_angle(VEC3_AXIS_Y, fix!(0.7));
    assert_eq!(quat_from_quat30(quat30_from_quat(q)), q);
}

#[test]
fn smoothing() {
    let smooth_time = from_f64(0.25);
    let delta_time = from_f64(1.0 / 60.0);
    let dt = to_f64(delta_time);
    let w = 2.0 * to_f64(PI) / 0.25;
    let (mut current, mut velocity) = (0.0, 0.0);
    let (mut fixed_current, mut fixed_velocity) = (Real::ZERO, Real::ZERO);
    for i in 0..240 {
        let target = if i < 120 { 1.0 } else { -0.5 };
        velocity = (velocity - w * w * dt * (current - target)) / (1.0 + w * dt).powi(2);
        current += velocity * dt;
        fixed_current = smooth_critically_damped(
            fixed_current,
            from_f64(target),
            &mut fixed_velocity,
            smooth_time,
            delta_time,
        );
        assert!((to_f64(fixed_current) - current).abs() < 0.002);
    }
    assert!((to_f64(fixed_current) + 0.5).abs() < 0.01);

    let mut v = Real::ZERO;
    let at_once = smooth_critically_damped(Real::ZERO, Real::ONE, &mut v, Real::ZERO, delta_time);
    assert_eq!(at_once, Real::ONE);
    let no_time = smooth_critically_damped(Real::ZERO, Real::ONE, &mut v, smooth_time, Real::ZERO);
    assert_eq!(no_time, Real::ZERO);

    let (mut up, mut reference) = (Real::ZERO, Real::ZERO);
    assert_eq!(
        smooth_critically_damped_up_down(
            Real::ZERO,
            Real::ONE,
            &mut up,
            smooth_time,
            Real::ONE,
            delta_time
        ),
        smooth_critically_damped(
            Real::ZERO,
            Real::ONE,
            &mut reference,
            smooth_time,
            delta_time
        )
    );
}

#[test]
fn smoothing_of_vectors() {
    let smooth_time = from_f64(0.25);
    let delta_time = from_f64(1.0 / 60.0);
    let target = Vec3::new(fix!(0.5), -fix!(0.25), Real::ZERO);
    let (mut c, mut v) = (VEC3_ZERO, VEC3_ZERO);
    let (mut sx, mut sy, mut vx, mut vy) = (Real::ZERO, Real::ZERO, Real::ZERO, Real::ZERO);
    for _ in 0..60 {
        c = smooth_critically_damped_vec3(c, target, &mut v, smooth_time, delta_time);
        sx = smooth_critically_damped(sx, target.x, &mut vx, smooth_time, delta_time);
        sy = smooth_critically_damped(sy, target.y, &mut vy, smooth_time, delta_time);
    }
    assert_eq!(c, Vec3::new(sx, sy, Real::ZERO));

    let (mut v, mut reference) = (VEC3_ZERO, VEC3_ZERO);
    assert_eq!(
        smooth_critically_damped_up_down_vec3(
            VEC3_ZERO,
            target,
            &mut v,
            smooth_time,
            Real::ONE,
            delta_time
        ),
        smooth_critically_damped_vec3(VEC3_ZERO, target, &mut reference, smooth_time, delta_time)
    );
}

#[test]
fn random_quaternions() {
    let source =
        |mut state: u64| move || raw((xorshift(&mut state) % (2 * 65536 + 1)) as i64 - 65536);
    let mut random = source(0x123456789ABCDEF);
    for _ in 0..1000 {
        assert!(is_normalized_quat(make_random_quat(&mut random)));
    }
    assert_eq!(
        make_random_quat(&mut source(42)),
        make_random_quat(&mut source(42))
    );
}

fn random_vec3(state: &mut u64, limit: i64) -> Vec3 {
    let mut part = || common::random_raw(state, -limit, limit);
    raw_vec3(part(), part(), part())
}

fn random_matrix(state: &mut u64, limit: i64) -> Matrix3 {
    Matrix3 {
        cx: random_vec3(state, limit),
        cy: random_vec3(state, limit),
        cz: random_vec3(state, limit),
    }
}

#[test]
fn inverse_numbers_change_scale_and_back() {
    let mass = fix!(1000.0);
    let inverse = inv_from_ratio(mass);
    assert_eq!(inverse.raw(), (1 << 40) / 1000);
    assert_eq!(inv_from_ratio(Real::ZERO), Inverse::ZERO);
    assert_eq!(inv_reciprocal(Inverse::ZERO), Real::ZERO);
    assert_small(inv_reciprocal(inverse) - mass, raw(1));
    assert_small(inv_mul(inverse, mass) - Real::ONE, raw(1));
    assert_eq!(fixed_from_inv(inv_from_fixed(fix!(-0.42))), fix!(-0.42));
    assert_eq!(inverse * fix!(2.0) - inverse, inverse);
}

#[test]
fn inertia_and_its_inverse_undo_each_other() {
    let mut state = common::SEED;
    for _ in 0..4096 {
        let m = random_matrix(&mut state, 4 * 65536);
        let determinant = to_f64(det(m)).abs();
        if determinant < 8.0 {
            continue;
        }
        let inverse = inverse_of_matrix(m);
        let v = random_vec3(&mut state, 65536);
        assert_near(inv_mul_mv(inverse, mul_mv(m, v)), v, 24);
        assert_near(solve3_across_scales(inverse, v), mul_mv(m, v), 24);
        let back = matrix_of_inverse(inverse);
        assert_near(back.cx, m.cx, 2);
        assert_near(back.cy, m.cy, 2);
        assert_near(back.cz, m.cz, 2);
    }
    let zero = inverse_matrix([[0; 3]; 3]);
    assert_eq!(matrix_of_inverse(zero), MAT3_ZERO);

    let k = inverse_mat2([[3 << 40, 1 << 40], [-1 << 40, 3 << 40]]);
    let narrow = Mat2 {
        cx: Vec2::new(fix!(3.0), fix!(1.0)),
        cy: Vec2::new(-fix!(1.0), fix!(3.0)),
    };
    assert_eq!(invert2_across_scales(k), invert2(narrow));
}

#[test]
fn large_matrices_take_the_wide_path_to_the_same_answer() {
    let mut state = common::SEED;
    let mut checked = 0;
    for _ in 0..4096 {
        let m = random_matrix(&mut state, 1 << 24);
        let v = random_vec3(&mut state, 1 << 24);
        let lift = 8;
        let lifted = |v: Vec3| raw_vec3(v.x.raw() << lift, v.y.raw() << lift, v.z.raw() << lift);
        let large = Matrix3 {
            cx: lifted(m.cx),
            cy: lifted(m.cy),
            cz: lifted(m.cz),
        };
        assert_eq!(solve3(large, lifted(v)), solve3(m, v));

        let narrow = invert_matrix(m);
        let wide = invert_matrix(large);
        for (a, b) in [
            (narrow.cx, wide.cx),
            (narrow.cy, wide.cy),
            (narrow.cz, wide.cz),
        ] {
            for (a, b) in [(a.x, b.x), (a.y, b.y), (a.z, b.z)] {
                assert_eq!(a.raw() / (1 << lift), b.raw());
                checked += (b.raw() != 0) as u32;
            }
        }
    }
    assert!(checked > 1000, "{checked}");
}

#[test]
fn turned_bounds_hold_every_turned_point() {
    let mut state = common::SEED;
    let source = &mut || raw((xorshift(&mut state) % (2 * 65536 + 1)) as i64 - 65536);
    let mut turns = Vec::new();
    turns.resize_with(2048, || make_random_quat(source));
    let mut state = common::SEED;
    for q in turns {
        let t = Transform::new(random_vec3(&mut state, 1 << 32), q);
        let (a, b) = (
            random_vec3(&mut state, 1 << 24),
            random_vec3(&mut state, 1 << 24),
        );
        let bounds = Aabb {
            lower_bound: min(a, b),
            upper_bound: max(a, b),
        };
        let turned = aabb_transform(t, bounds);
        let size = sub(bounds.upper_bound, bounds.lower_bound);
        let widest = (size.x + size.y + size.z) * fix!(1.0001) + raw(16);
        assert!(max_element(sub(turned.upper_bound, turned.lower_bound)) <= widest);
        for alpha in 0..=8 {
            let point = lerp(a, b, Real::from_int(alpha) / Real::from_int(8));
            let point = max(bounds.lower_bound, min(point, bounds.upper_bound));
            let p = transform_point(t, point);
            assert!(turned.lower_bound.x <= p.x && p.x <= turned.upper_bound.x);
            assert!(turned.lower_bound.y <= p.y && p.y <= turned.upper_bound.y);
            assert!(turned.lower_bound.z <= p.z && p.z <= turned.upper_bound.z);
        }
    }
}

#[test]
fn distances_rays_and_inertia_of_simple_shapes() {
    let (a, b, c) = (
        VEC3_ZERO,
        Vec3::new(fix!(2.0), fix!(0.0), fix!(0.0)),
        Vec3::new(fix!(0.0), fix!(2.0), fix!(0.0)),
    );
    for (point, expected, feature) in [
        (
            (-fix!(1.0), -fix!(1.0)),
            (fix!(0.0), fix!(0.0)),
            TriangleFeature::Vertex1,
        ),
        (
            (fix!(3.0), -fix!(1.0)),
            (fix!(2.0), fix!(0.0)),
            TriangleFeature::Vertex2,
        ),
        (
            (-fix!(1.0), fix!(3.0)),
            (fix!(0.0), fix!(2.0)),
            TriangleFeature::Vertex3,
        ),
        (
            (fix!(1.0), -fix!(1.0)),
            (fix!(1.0), fix!(0.0)),
            TriangleFeature::Edge1,
        ),
        (
            (fix!(2.0), fix!(2.0)),
            (fix!(1.0), fix!(1.0)),
            TriangleFeature::Edge2,
        ),
        (
            (-fix!(1.0), fix!(1.0)),
            (fix!(0.0), fix!(1.0)),
            TriangleFeature::Edge3,
        ),
        (
            (fix!(0.5), fix!(0.5)),
            (fix!(0.5), fix!(0.5)),
            TriangleFeature::TriangleFace,
        ),
    ] {
        let q = Vec3::new(point.0, point.1, fix!(1.0));
        let closest = closest_point_on_triangle(a, b, c, q);
        assert_near(
            closest.point,
            Vec3::new(expected.0, expected.1, fix!(0.0)),
            2,
        );
        assert_eq!(closest.feature, feature);
    }

    let above = Vec3::new(fix!(0.5), fix!(0.5), fix!(1.0));
    let down = Vec3::new(fix!(0.0), fix!(0.0), -fix!(2.0));
    assert_eq!(intersect_ray_triangle(above, down, a, b, c), fix!(0.5));
    assert_eq!(intersect_ray_triangle(above, neg(down), a, b, c), fix!(1.0));
    assert_eq!(
        intersect_ray_triangle(add(above, b), down, a, b, c),
        fix!(1.0)
    );
    let extent = Vec3::new(fix!(0.5), fix!(0.5), fix!(0.5));
    assert!(test_bounds_triangle_overlap(a, extent, a, b, c));
    assert!(!test_bounds_triangle_overlap(
        Vec3::new(fix!(2.0), fix!(2.0), fix!(0.0)),
        extent,
        a,
        b,
        c
    ));

    let result = segment_distance(
        a,
        b,
        Vec3::new(fix!(1.0), fix!(1.0), -fix!(1.0)),
        Vec3::new(fix!(1.0), fix!(1.0), fix!(1.0)),
    );
    assert_eq!((result.fraction1, result.fraction2), (fix!(0.5), fix!(0.5)));
    assert_eq!(distance(result.point1, result.point2), fix!(1.0));
    let lines = line_distance(
        a,
        b,
        Vec3::new(fix!(1.0), fix!(1.0), -fix!(1.0)),
        Vec3::new(fix!(0.0), fix!(0.0), fix!(2.0)),
    );
    assert_eq!((lines.point1, lines.point2), (result.point1, result.point2));
    assert_eq!(
        point_to_segment_distance(a, b, above),
        Vec3::new(fix!(0.5), fix!(0.0), fix!(0.0))
    );

    let ball = sphere_inertia(fix!(10.0), fix!(0.5));
    assert_small(ball.cx.x - fix!(1.0), raw(4));
    let cube = box_inertia(fix!(12.0), neg(VEC3_ONE), VEC3_ONE);
    assert_eq!(cube, make_diagonal_matrix(fix!(8.0), fix!(8.0), fix!(8.0)));
    let rod = cylinder_inertia(fix!(12.0), fix!(1.0), fix!(3.0));
    assert_eq!(rod, make_diagonal_matrix(fix!(12.0), fix!(6.0), fix!(12.0)));
    let moved = steiner(fix!(2.0), Vec3::new(fix!(1.0), fix!(2.0), fix!(3.0)));
    assert_eq!(moved.cx, Vec3::new(fix!(26.0), -fix!(4.0), -fix!(6.0)));
}
