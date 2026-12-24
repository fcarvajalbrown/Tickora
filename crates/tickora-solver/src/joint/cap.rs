use crate::math_functions::{Vec2, Vec3};
use crate::real::{FRACTION_BITS, Real};

const HALF: u128 = Real::HALF.raw() as u128;

fn square(value: Real) -> u128 {
    let size = value.raw().unsigned_abs() as u128;
    size * size
}

fn rounded(square: u128) -> u128 {
    (square + HALF) >> FRACTION_BITS
}

pub fn impulse_over_cap2(impulse: Vec2, max_impulse: Real) -> bool {
    rounded(square(impulse.x)) + rounded(square(impulse.y)) > rounded(square(max_impulse))
}

pub fn impulse_over_cap3(impulse: Vec3, max_impulse: Real) -> bool {
    let sum = square(impulse.x) + square(impulse.y) + square(impulse.z);
    rounded(sum) > rounded(square(max_impulse))
}
