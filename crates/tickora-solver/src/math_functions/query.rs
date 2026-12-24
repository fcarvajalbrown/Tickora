use super::vector::dot_raw;
use super::*;
use crate::real::Real;

pub fn make_aabb(points: &[Vec3], radius: Real) -> Aabb {
    debug_assert!(!points.is_empty());
    let mut a = Aabb {
        lower_bound: points[0],
        upper_bound: points[0],
    };
    for point in &points[1..] {
        a.lower_bound = min(a.lower_bound, *point);
        a.upper_bound = max(a.upper_bound, *point);
    }

    let r = Vec3 {
        x: radius,
        y: radius,
        z: radius,
    };
    a.lower_bound = sub(a.lower_bound, r);
    a.upper_bound = add(a.upper_bound, r);

    a
}

pub fn aabb_contains(a: Aabb, b: Aabb) -> bool {
    if a.lower_bound.x > b.lower_bound.x || b.upper_bound.x > a.upper_bound.x {
        return false;
    }
    if a.lower_bound.y > b.lower_bound.y || b.upper_bound.y > a.upper_bound.y {
        return false;
    }
    if a.lower_bound.z > b.lower_bound.z || b.upper_bound.z > a.upper_bound.z {
        return false;
    }

    true
}

pub fn aabb_area(a: Aabb) -> Real {
    let delta = sub(a.upper_bound, a.lower_bound);
    fix!(2.0) * (delta.x * delta.y + delta.y * delta.z + delta.z * delta.x)
}

fn half_sum(a: Real, b: Real) -> Real {
    let (a, b) = (a.raw(), b.raw());
    Real::from_raw((a >> 1) + (b >> 1) + ((a | b) & 1))
}

fn half_difference(a: Real, b: Real) -> Real {
    let (a, b) = (a.raw(), b.raw());
    Real::from_raw((a >> 1) - (b >> 1) + (a & 1 & !(b & 1)))
}

pub fn aabb_center(a: Aabb) -> Vec3 {
    Vec3 {
        x: half_sum(a.upper_bound.x, a.lower_bound.x),
        y: half_sum(a.upper_bound.y, a.lower_bound.y),
        z: half_sum(a.upper_bound.z, a.lower_bound.z),
    }
}

pub fn aabb_extents(a: Aabb) -> Vec3 {
    Vec3 {
        x: half_difference(a.upper_bound.x, a.lower_bound.x),
        y: half_difference(a.upper_bound.y, a.lower_bound.y),
        z: half_difference(a.upper_bound.z, a.lower_bound.z),
    }
}

pub fn aabb_union(a: Aabb, b: Aabb) -> Aabb {
    Aabb {
        lower_bound: min(a.lower_bound, b.lower_bound),
        upper_bound: max(a.upper_bound, b.upper_bound),
    }
}

pub fn aabb_add_point(a: Aabb, point: Vec3) -> Aabb {
    Aabb {
        lower_bound: min(a.lower_bound, point),
        upper_bound: max(a.upper_bound, point),
    }
}

pub fn aabb_inflate(a: Aabb, extension: Real) -> Aabb {
    let radius = Vec3 {
        x: extension,
        y: extension,
        z: extension,
    };

    Aabb {
        lower_bound: sub(a.lower_bound, radius),
        upper_bound: add(a.upper_bound, radius),
    }
}

pub fn aabb_overlaps(a: Aabb, b: Aabb) -> bool {
    if a.upper_bound.x < b.lower_bound.x || a.lower_bound.x > b.upper_bound.x {
        return false;
    }
    if a.upper_bound.y < b.lower_bound.y || a.lower_bound.y > b.upper_bound.y {
        return false;
    }
    if a.upper_bound.z < b.lower_bound.z || a.lower_bound.z > b.upper_bound.z {
        return false;
    }

    true
}

fn transform_aabb_axis(
    row: Vec3,
    center: Vec3,
    extent: Vec3,
    translation: Real,
    error: i128,
) -> (Real, Real) {
    let c = dot_raw(row, center);
    let r = dot_raw(abs(row), extent);
    let translation = translation.raw() as i128;
    let narrow = |value: i128| {
        Real::from_raw(value.clamp(Real::MIN.raw() as i128, Real::MAX.raw() as i128) as i64)
    };
    let lower = c.wrapping_sub(r) >> 32;
    let upper = c.wrapping_add(r).wrapping_add(u32::MAX as i128) >> 32;
    (
        narrow(lower + translation - error),
        narrow(upper + translation + error),
    )
}

pub fn aabb_transform(transform: Transform, a: Aabb) -> Aabb {
    debug_assert!(is_normalized_quat(transform.q));
    const TURNED_AXIS_ERROR: i128 = 7;
    let center = aabb_center(a);
    let extent = aabb_extents(a);
    let Quat { v, s } = transform.q;
    let (x, y, z, w) = (v.x.raw(), v.y.raw(), v.z.raw(), s.raw());
    let one = 1i64 << 32;
    let row = |x: i64, y: i64, z: i64| Vec3 {
        x: Real::from_raw(x),
        y: Real::from_raw(y),
        z: Real::from_raw(z),
    };
    let row_x = row(
        one - 2 * (y * y + z * z),
        2 * (x * y - z * w),
        2 * (x * z + y * w),
    );
    let row_y = row(
        2 * (x * y + z * w),
        one - 2 * (x * x + z * z),
        2 * (y * z - x * w),
    );
    let row_z = row(
        2 * (x * z - y * w),
        2 * (y * z + x * w),
        one - 2 * (x * x + y * y),
    );
    let error = |bits: i64| if bits == 0 { 0 } else { TURNED_AXIS_ERROR };
    let p = transform.p;
    let (lower_x, upper_x) = transform_aabb_axis(row_x, center, extent, p.x, error(y | z));
    let (lower_y, upper_y) = transform_aabb_axis(row_y, center, extent, p.y, error(x | z));
    let (lower_z, upper_z) = transform_aabb_axis(row_z, center, extent, p.z, error(x | y));
    Aabb {
        lower_bound: Vec3::new(lower_x, lower_y, lower_z),
        upper_bound: Vec3::new(upper_x, upper_y, upper_z),
    }
}

pub fn closest_point_to_aabb(point: Vec3, a: Aabb) -> Vec3 {
    clamp(point, a.lower_bound, a.upper_bound)
}

pub fn point_to_segment_distance(a: Vec3, b: Vec3, q: Vec3) -> Vec3 {
    let ab = sub(b, a);
    let aq = sub(q, a);

    let alpha = dot(ab, aq);

    if alpha <= fix!(0.0) {
        a
    } else {
        let denominator = dot(ab, ab);
        if alpha > denominator {
            b
        } else {
            let alpha = alpha / denominator;
            mul_add(a, alpha, ab)
        }
    }
}

pub fn line_distance(p1: Vec3, d1: Vec3, p2: Vec3, d2: Vec3) -> SegmentDistanceResult {
    let a11 = dot(d1, d1);
    let a12 = -dot(d1, d2);
    let a21 = dot(d2, d1);
    let a22 = -dot(d2, d2);

    let w = sub(p1, p2);
    let b1 = -dot(d1, w);
    let b2 = -dot(d2, w);

    let det = a11 * a22 - a12 * a21;
    if det == Real::ZERO {
        let s1 = dot(sub(p2, p1), d1) / dot(d1, d1);
        let s2 = fix!(0.0);

        return SegmentDistanceResult {
            point1: mul_add(p1, s1, d1),
            fraction1: s1,
            point2: mul_add(p2, s2, d2),
            fraction2: s2,
        };
    }

    let s1 = (a22 * b1 - a12 * b2) / det;
    let s2 = (a11 * b2 - a21 * b1) / det;

    SegmentDistanceResult {
        point1: mul_add(p1, s1, d1),
        fraction1: s1,
        point2: mul_add(p2, s2, d2),
        fraction2: s2,
    }
}

pub fn segment_distance(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> SegmentDistanceResult {
    let d1 = sub(q1, p1);
    let d2 = sub(q2, p2);
    let r = sub(p1, p2);

    let a = dot(d1, d1);
    let b = dot(d1, d2);
    let c = dot(d1, r);
    let e = dot(d2, d2);
    let f = dot(d2, r);

    if a < fix!(100.0) * Real::EPSILON && e < fix!(100.0) * Real::EPSILON {
        return SegmentDistanceResult {
            point1: p1,
            fraction1: fix!(0.0),
            point2: p2,
            fraction2: fix!(0.0),
        };
    }

    if a < fix!(100.0) * Real::EPSILON {
        let s2 = clamp_float(f / e, fix!(0.0), fix!(1.0));

        return SegmentDistanceResult {
            point1: p1,
            fraction1: fix!(0.0),
            point2: mul_add(p2, s2, d2),
            fraction2: s2,
        };
    }

    if e < fix!(100.0) * Real::EPSILON {
        let s1 = clamp_float(-c / a, fix!(0.0), fix!(1.0));

        return SegmentDistanceResult {
            point1: mul_add(p1, s1, d1),
            fraction1: s1,
            point2: p2,
            fraction2: fix!(0.0),
        };
    }

    let denom = a * e - b * b;
    let mut s1 = if denom > Real::ZERO {
        clamp_float((b * f - c * e) / denom, fix!(0.0), fix!(1.0))
    } else {
        fix!(0.0)
    };
    let mut s2 = (b * s1 + f) / e;

    if s2 < fix!(0.0) {
        s1 = clamp_float(-c / a, fix!(0.0), fix!(1.0));
        s2 = fix!(0.0);
    } else if s2 > fix!(1.0) {
        s1 = clamp_float((b - c) / a, fix!(0.0), fix!(1.0));
        s2 = fix!(1.0);
    }

    SegmentDistanceResult {
        point1: mul_add(p1, s1, d1),
        fraction1: s1,
        point2: mul_add(p2, s2, d2),
        fraction2: s2,
    }
}
