use crate::math_functions::{Vec2, Vec3};
use crate::real::{FRACTION_BITS, Real};
use crate::wide::isqrt_u128;

fn square(value: Real) -> u128 {
    let size = value.raw().unsigned_abs() as u128;
    size * size
}

fn rounded(square: u128) -> u128 {
    (square + Real::HALF.raw() as u128) >> FRACTION_BITS
}

fn impulse_length(length_squared: u128, exact_square: u128) -> Real {
    match i64::try_from(length_squared) {
        Ok(raw) => Real::from_raw(raw).sqrt(),
        Err(_) => Real::from_raw(isqrt_u128(exact_square) as i64),
    }
}

pub fn friction_scale(impulse: Vec2, max_impulse: Real, extra_length: Real) -> Option<Real> {
    let (x, y) = (square(impulse.x), square(impulse.y));
    let length_squared = rounded(x) + rounded(y);
    if length_squared <= rounded(square(max_impulse)) {
        return None;
    }
    Some(max_impulse / (impulse_length(length_squared, x + y) + extra_length))
}

pub fn rolling_scale(impulse: Vec3, max_impulse: Real, extra_length: Real) -> Option<Real> {
    let exact_square = square(impulse.x) + square(impulse.y) + square(impulse.z);
    let length_squared = rounded(exact_square);
    if length_squared <= rounded(square(max_impulse)) + Real::EPSILON.raw() as u128 {
        return None;
    }
    Some(max_impulse / (impulse_length(length_squared, exact_square) + extra_length))
}
