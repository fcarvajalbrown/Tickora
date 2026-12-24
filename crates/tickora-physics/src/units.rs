use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_solver::math_functions::Vec3;
use tickora_solver::real::Real;

const CENTIMETRES_PER_METRE: i64 = 100;
const EXTRA_BITS: u32 = tickora_core::fx::FRAC_BITS - tickora_solver::real::FRACTION_BITS;
const STEPS_PER_METRE_STEP: i64 = CENTIMETRES_PER_METRE << EXTRA_BITS;

fn nearest(value: i64, divisor: i64) -> i64 {
    let value = i128::from(value);
    let divisor = i128::from(divisor);
    let half = divisor / 2;
    ((value + half).div_euclid(divisor)) as i64
}

pub fn to_metres(centimetres: Fx) -> Real {
    Real::from_raw(nearest(centimetres.raw(), STEPS_PER_METRE_STEP))
}

pub fn to_centimetres(metres: Real) -> Fx {
    Fx::from_raw(metres.raw().saturating_mul(STEPS_PER_METRE_STEP))
}

pub fn to_real(plain: Fx) -> Real {
    Real::from_raw(nearest(plain.raw(), 1 << EXTRA_BITS))
}

pub fn to_fx(plain: Real) -> Fx {
    Fx::from_raw(plain.raw().saturating_mul(1 << EXTRA_BITS))
}

pub fn metres(at: Location) -> Vec3 {
    Vec3 {
        x: to_metres(at.x),
        y: to_metres(at.y),
        z: to_metres(at.z),
    }
}

pub fn centimetres(at: Vec3) -> Location {
    Location::new(
        to_centimetres(at.x),
        to_centimetres(at.y),
        to_centimetres(at.z),
    )
}

pub fn plain(of: Vec3) -> Location {
    Location::new(to_fx(of.x), to_fx(of.y), to_fx(of.z))
}

pub fn solver_plain(of: Location) -> Vec3 {
    Vec3 {
        x: to_real(of.x),
        y: to_real(of.y),
        z: to_real(of.z),
    }
}
