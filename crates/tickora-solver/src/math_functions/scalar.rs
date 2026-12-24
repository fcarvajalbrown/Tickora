use crate::real::Real;

pub use crate::trig::{
    atan2, compute_cos_sin, cos, sin, smooth_critically_damped, smooth_critically_damped_up_down,
    unwind_angle,
};

pub fn min_int(a: i32, b: i32) -> i32 {
    a.min(b)
}

pub fn max_int(a: i32, b: i32) -> i32 {
    a.max(b)
}

pub fn clamp_int(a: i32, lower: i32, upper: i32) -> i32 {
    if a < lower {
        lower
    } else if upper < a {
        upper
    } else {
        a
    }
}

pub fn abs_float(a: Real) -> Real {
    a.abs()
}

pub fn min_float(a: Real, b: Real) -> Real {
    a.min(b)
}

pub fn max_float(a: Real, b: Real) -> Real {
    a.max(b)
}

pub fn clamp_float(a: Real, lower: Real, upper: Real) -> Real {
    a.clamp(lower, upper)
}

pub fn lerp_float(a: Real, b: Real, alpha: Real) -> Real {
    (Real::ONE - alpha) * a + alpha * b
}
