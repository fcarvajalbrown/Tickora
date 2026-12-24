use super::*;
use crate::real::Real;
use crate::real::{FRACTION_BITS, round_product};
use crate::wide::{div_i128, isqrt_u128};

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x + b.x,
        y: a.y + b.y,
        z: a.z + b.z,
    }
}

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x - b.x,
        y: a.y - b.y,
        z: a.z - b.z,
    }
}

pub fn mul(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x * b.x,
        y: a.y * b.y,
        z: a.z * b.z,
    }
}

pub fn neg(a: Vec3) -> Vec3 {
    Vec3 {
        x: -a.x,
        y: -a.y,
        z: -a.z,
    }
}

pub(crate) fn dot_raw(a: Vec3, b: Vec3) -> i128 {
    let product = |a: Real, b: Real| a.raw() as i128 * b.raw() as i128;
    product(a.x, b.x)
        .wrapping_add(product(a.y, b.y))
        .wrapping_add(product(a.z, b.z))
}

pub(crate) fn real_from_dot_raw(raw: i128) -> Real {
    let rounded = round_product(raw);
    debug_assert!(
        rounded as i64 as i128 == rounded,
        "dot product out of range"
    );
    Real::from_raw(rounded as i64)
}

pub fn dot(a: Vec3, b: Vec3) -> Real {
    real_from_dot_raw(dot_raw(a, b))
}

pub fn is_faster_than(v: Vec3, limit: Real) -> bool {
    let limit = limit.raw() as i128;
    round_product(dot_raw(v, v)) as u128 > round_product(limit * limit) as u128
}

pub fn length(v: Vec3) -> Real {
    real_from_length(isqrt_u128(dot_raw(v, v) as u128))
}

fn real_from_length(length: u64) -> Real {
    Real::from_raw(length.min(i64::MAX as u64) as i64)
}

pub fn length_squared(a: Vec3) -> Real {
    dot(a, a)
}

pub fn distance(a: Vec3, b: Vec3) -> Real {
    let dv = Vec3 {
        x: b.x - a.x,
        y: b.y - a.y,
        z: b.z - a.z,
    };
    length(dv)
}

pub fn distance_squared(a: Vec3, b: Vec3) -> Real {
    let dv = Vec3 {
        x: b.x - a.x,
        y: b.y - a.y,
        z: b.z - a.z,
    };
    length_squared(dv)
}

pub(crate) fn normalization_lift(components: u64) -> u32 {
    const LIFT_BITS: u32 = 46;
    LIFT_BITS.saturating_sub(64 - components.leading_zeros())
}

pub(crate) fn normalize_by_length(component: i64, length: u64) -> Real {
    if length <= i64::MAX as u64 {
        return Real::from_raw(component) / Real::from_raw(length as i64);
    }
    Real::from_raw(div_i128((component as i128) << FRACTION_BITS, length as i128) as i64)
}

fn normalize_with_length(a: Vec3) -> (Vec3, Real) {
    let bits = a.x.raw().unsigned_abs() | a.y.raw().unsigned_abs() | a.z.raw().unsigned_abs();
    if bits == 0 {
        return (VEC3_ZERO, Real::ZERO);
    }
    let lift = normalization_lift(bits);
    let lifted = Vec3 {
        x: Real::from_raw(a.x.raw() << lift),
        y: Real::from_raw(a.y.raw() << lift),
        z: Real::from_raw(a.z.raw() << lift),
    };
    let length = isqrt_u128(dot_raw(lifted, lifted) as u128);
    (
        divide_by_length(lifted, length),
        real_from_length(length >> lift),
    )
}

fn divide_by_length(a: Vec3, length: u64) -> Vec3 {
    Vec3 {
        x: normalize_by_length(a.x.raw(), length),
        y: normalize_by_length(a.y.raw(), length),
        z: normalize_by_length(a.z.raw(), length),
    }
}

pub fn normalize(a: Vec3) -> Vec3 {
    normalize_with_length(a).0
}

pub fn get_length_and_normalize(length_out: &mut Real, a: Vec3) -> Vec3 {
    let length = isqrt_u128(dot_raw(a, a) as u128);
    if length >= Real::HALF.raw() as u64 {
        *length_out = real_from_length(length);
        return divide_by_length(a, length);
    }
    let (normal, length) = normalize_with_length(a);
    *length_out = length;
    normal
}

pub fn perp(a: Vec3) -> Vec3 {
    let p = if a.x < -fix!(0.5) || fix!(0.5) < a.x {
        Vec3 {
            x: a.y,
            y: -a.x,
            z: fix!(0.0),
        }
    } else {
        Vec3 {
            x: fix!(0.0),
            y: a.z,
            z: -a.y,
        }
    };

    normalize(p)
}

pub(crate) fn in_unit_component_range(a: Real) -> bool {
    a.raw() >= -Real::ONE.raw() - 100 && a.raw() <= Real::ONE.raw() + 100
}

pub fn is_normalized(a: Vec3) -> bool {
    if !in_unit_component_range(a.x)
        || !in_unit_component_range(a.y)
        || !in_unit_component_range(a.z)
    {
        return false;
    }
    (Real::ONE - dot(a, a)).abs().raw() < 100
}

pub fn mul_add(a: Vec3, s: Real, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x + s * b.x,
        y: a.y + s * b.y,
        z: a.z + s * b.z,
    }
}

pub fn mul_sub(a: Vec3, s: Real, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x - s * b.x,
        y: a.y - s * b.y,
        z: a.z - s * b.z,
    }
}

pub fn mul_sv(s: Real, a: Vec3) -> Vec3 {
    Vec3 {
        x: s * a.x,
        y: s * a.y,
        z: s * a.z,
    }
}

pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.y * b.z - a.z * b.y,
        y: a.z * b.x - a.x * b.z,
        z: a.x * b.y - a.y * b.x,
    }
}

pub fn lerp(a: Vec3, b: Vec3, alpha: Real) -> Vec3 {
    Vec3 {
        x: (fix!(1.0) - alpha) * a.x + alpha * b.x,
        y: (fix!(1.0) - alpha) * a.y + alpha * b.y,
        z: (fix!(1.0) - alpha) * a.z + alpha * b.z,
    }
}

pub fn blend2(s: Real, a: Vec3, t: Real, b: Vec3) -> Vec3 {
    Vec3 {
        x: s * a.x + t * b.x,
        y: s * a.y + t * b.y,
        z: s * a.z + t * b.z,
    }
}

pub fn blend3(s: Real, a: Vec3, t: Real, b: Vec3, u: Real, c: Vec3) -> Vec3 {
    Vec3 {
        x: s * a.x + t * b.x + u * c.x,
        y: s * a.y + t * b.y + u * c.y,
        z: s * a.z + t * b.z + u * c.z,
    }
}

pub fn abs(a: Vec3) -> Vec3 {
    Vec3 {
        x: abs_float(a.x),
        y: abs_float(a.y),
        z: abs_float(a.z),
    }
}

pub fn sign(a: Vec3) -> Vec3 {
    Vec3 {
        x: if a.x >= fix!(0.0) {
            fix!(1.0)
        } else {
            -fix!(1.0)
        },
        y: if a.y >= fix!(0.0) {
            fix!(1.0)
        } else {
            -fix!(1.0)
        },
        z: if a.z >= fix!(0.0) {
            fix!(1.0)
        } else {
            -fix!(1.0)
        },
    }
}

pub fn min(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: min_float(a.x, b.x),
        y: min_float(a.y, b.y),
        z: min_float(a.z, b.z),
    }
}

pub fn max(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: max_float(a.x, b.x),
        y: max_float(a.y, b.y),
        z: max_float(a.z, b.z),
    }
}

pub fn clamp(a: Vec3, lower: Vec3, upper: Vec3) -> Vec3 {
    Vec3 {
        x: clamp_float(a.x, lower.x, upper.x),
        y: clamp_float(a.y, lower.y, upper.y),
        z: clamp_float(a.z, lower.z, upper.z),
    }
}

pub fn safe_scale(a: Vec3) -> Vec3 {
    let abs_scale = abs(a);
    let min_scale = Vec3 {
        x: MIN_SCALE,
        y: MIN_SCALE,
        z: MIN_SCALE,
    };
    mul(sign(a), max(abs_scale, min_scale))
}

pub fn smooth_critically_damped_vec3(
    current: Vec3,
    target: Vec3,
    velocity: &mut Vec3,
    smooth_time: Real,
    delta_time: Real,
) -> Vec3 {
    let smooth = |current: Real, target: Real, velocity: &mut Real| {
        smooth_critically_damped(current, target, velocity, smooth_time, delta_time)
    };
    Vec3 {
        x: smooth(current.x, target.x, &mut velocity.x),
        y: smooth(current.y, target.y, &mut velocity.y),
        z: smooth(current.z, target.z, &mut velocity.z),
    }
}

pub fn smooth_critically_damped_up_down_vec3(
    current: Vec3,
    target: Vec3,
    velocity: &mut Vec3,
    smooth_time_up: Real,
    smooth_time_down: Real,
    delta_time: Real,
) -> Vec3 {
    let smooth_time = if length(target) >= length(current) {
        smooth_time_up
    } else {
        smooth_time_down
    };
    smooth_critically_damped_vec3(current, target, velocity, smooth_time, delta_time)
}
