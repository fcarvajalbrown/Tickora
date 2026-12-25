use crate::real::{FIXED30_ONE, FRACTION_BITS, Fixed30, Real};
use crate::wide::{div_i128, isqrt_u128};

pub const PI: Real = fix!(3.14159265359);
pub const TWO_PI: Real = fix!(6.283185307);

const Q32_PI: i64 = 13493037705;
const Q32_HALF_PI: i64 = 6746518852;
const Q32_PI_SQUARED: i64 = 42389628127;
const Q32_FIVE_PI_SQUARED: i64 = 211948140636;

const EXP2_TABLE: [u64; 16] = [
    0x16A09E668,
    0x1306FE0A3,
    0x1172B83C8,
    0x10B5586D0,
    0x1059B0D31,
    0x102C9A3E7,
    0x10163DAA0,
    0x100B1AFA6,
    0x10058C86E,
    0x1002C605E,
    0x100162F39,
    0x1000B175F,
    0x100058BA0,
    0x10002C5CC,
    0x1000162E5,
    0x10000B172,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CosSin {
    pub cosine: Real,
    pub sine: Real,
}

fn q32_mul(a: i64, b: i64) -> i64 {
    ((a as i128 * b as i128) >> 32) as i64
}

fn q32_div(a: i64, b: i64) -> i64 {
    div_i128((a as i128) << 32, b as i128) as i64
}

fn q32_sqrt(a: i64) -> i64 {
    if a <= 0 {
        return 0;
    }
    isqrt_u128((a as u128) << 32) as i64
}

fn q32_to_real(a: i64) -> Real {
    Real::from_raw((a + (1 << 15)) >> 16)
}

pub fn unwind_angle(radians: Real) -> Real {
    let turns = ((radians / TWO_PI).raw() + Real::HALF.raw()) >> FRACTION_BITS;
    Real::from_raw((radians.raw() as i128 - turns as i128 * TWO_PI.raw() as i128) as i64)
}

pub fn atan2(y: Real, x: Real) -> Real {
    if x == Real::ZERO && y == Real::ZERO {
        return Real::ZERO;
    }
    let ax = x.abs();
    let ay = y.abs();
    let mx = ay.max(ax);
    let mn = ay.min(ax);
    let a = q32_div(mn.raw(), mx.raw());
    let s = q32_mul(a, a);
    let c = q32_mul(s, a);
    let q = q32_mul(s, s);
    let mut r = q32_mul(106688212, q) + 802360794;
    let t = q32_mul(-404147609, q) - 1426490580;
    r = q32_mul(r, s) + t;
    r = q32_mul(r, c) + a;
    if ay > ax {
        r = Q32_HALF_PI - r;
    }
    if x < Real::ZERO {
        r = Q32_PI - r;
    }
    if y < Real::ZERO {
        r = -r;
    }
    q32_to_real(r)
}

pub fn compute_cos_sin(radians: Real) -> CosSin {
    let x = (unwind_angle(radians).raw() << 16).clamp(-Q32_PI, Q32_PI);

    let cosine_ratio = |y: i64| {
        let y2 = q32_mul(y, y);
        q32_div(Q32_PI_SQUARED - 4 * y2, Q32_PI_SQUARED + y2)
    };
    let mut c = if x < -Q32_HALF_PI {
        -cosine_ratio(x + Q32_PI)
    } else if x > Q32_HALF_PI {
        -cosine_ratio(x - Q32_PI)
    } else {
        cosine_ratio(x)
    };

    let sine_ratio = |y: i64| {
        let u = q32_mul(y, Q32_PI - y);
        q32_div(16 * u, Q32_FIVE_PI_SQUARED - 4 * u)
    };
    let mut s = if x < 0 {
        -sine_ratio(x + Q32_PI)
    } else {
        sine_ratio(x)
    };

    let magnitude = q32_sqrt(q32_mul(s, s) + q32_mul(c, c));
    if magnitude > 0 {
        c = q32_div(c, magnitude);
        s = q32_div(s, magnitude);
    }
    CosSin {
        cosine: q32_to_real(c),
        sine: q32_to_real(s),
    }
}

pub fn sin(radians: Real) -> Real {
    compute_cos_sin(radians).sine
}

pub fn cos(radians: Real) -> Real {
    compute_cos_sin(radians).cosine
}

pub fn log2(a: Real) -> Real {
    if a <= Real::ZERO {
        return Real::INVALID;
    }
    let exponent = 63 - a.raw().leading_zeros();
    let mut mantissa = (a.raw() as u64) << (62 - exponent);
    let mut fraction = 0u64;
    for _ in 0..32 {
        let square = mantissa as u128 * mantissa as u128;
        let above_two = square >= 1 << 125;
        fraction = fraction << 1 | above_two as u64;
        mantissa = (square >> (62 + above_two as u32)) as u64;
    }
    let whole = Real::from_int(exponent as i64 - FRACTION_BITS as i64);
    whole + Real::from_raw(((fraction + (1 << 15)) >> 16) as i64)
}

pub fn exp2(a: Real) -> Real {
    let whole = a.raw() >> FRACTION_BITS;
    if whole >= 47 {
        return Real::MAX;
    }
    if whole < -17 {
        return Real::ZERO;
    }
    let fraction = a.raw() & (Real::ONE.raw() - 1);
    let mut result = 1u64 << 32;
    for (index, &factor) in EXP2_TABLE.iter().enumerate() {
        if fraction & (1 << (15 - index)) != 0 {
            result = ((result as u128 * factor as u128) >> 32) as u64;
        }
    }
    let shift = 16 - whole;
    if shift <= 0 {
        Real::from_raw((result << -shift) as i64)
    } else {
        Real::from_raw(((result + (1 << (shift - 1))) >> shift) as i64)
    }
}

pub fn pow(base: Real, exponent: Real) -> Real {
    if base <= Real::ZERO {
        return Real::ZERO;
    }
    if exponent == Real::ZERO {
        return Real::ONE;
    }
    exp2(exponent * log2(base))
}

pub fn normalize_component30(raw: i32, length: u64) -> Fixed30 {
    debug_assert!(length != 0);
    let numerator = ((raw.unsigned_abs() as u128) << 30) + (length >> 1) as u128;
    let magnitude = (numerator / length as u128).min(FIXED30_ONE as u128) as i32;
    Fixed30::from_raw(if raw < 0 { -magnitude } else { magnitude })
}

pub fn smooth_critically_damped(
    current: Real,
    target: Real,
    velocity: &mut Real,
    smooth_time: Real,
    delta_time: Real,
) -> Real {
    if smooth_time <= Real::ZERO {
        return target;
    }
    if delta_time <= Real::ZERO {
        return current;
    }
    let omega = (PI + PI) / smooth_time;
    let one_plus = Real::ONE + omega * delta_time;
    let denominator = one_plus * one_plus;
    let spring = omega * omega * delta_time * (current - target);
    *velocity = (*velocity - spring) / denominator;
    current + *velocity * delta_time
}

pub fn smooth_critically_damped_up_down(
    current: Real,
    target: Real,
    velocity: &mut Real,
    smooth_time_up: Real,
    smooth_time_down: Real,
    delta_time: Real,
) -> Real {
    let smooth_time = if target.abs() >= current.abs() {
        smooth_time_up
    } else {
        smooth_time_down
    };
    smooth_critically_damped(current, target, velocity, smooth_time, delta_time)
}
