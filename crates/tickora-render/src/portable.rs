use std::f64::consts::{LN_2, SQRT_2};

const TAYLOR_TERMS: u32 = 18;
const MANTISSA_BITS: u32 = 52;
const EXPONENT_BIAS: i64 = 1023;
const MIN_EXPONENT: f64 = -1022.0;
const MAX_EXPONENT: f64 = 1023.0;

fn sine(radians: f64) -> f64 {
    let square = radians * radians;
    let mut term = radians;
    let mut sum = radians;
    for step in 1..TAYLOR_TERMS / 2 {
        let at = f64::from(2 * step);
        term = -term * square / (at * (at + 1.0));
        sum += term;
    }
    sum
}

fn cosine(radians: f64) -> f64 {
    let square = radians * radians;
    let mut term = 1.0;
    let mut sum = 1.0;
    for step in 1..=TAYLOR_TERMS / 2 {
        let at = f64::from(2 * step);
        term = -term * square / (at * (at - 1.0));
        sum += term;
    }
    sum
}

pub(crate) fn sin_cos_degrees(degrees: f64) -> (f64, f64) {
    let turned = degrees % 360.0;
    let quarter = (turned / 90.0 + 0.5).floor();
    let radians = (turned - quarter * 90.0) / 180.0 * std::f64::consts::PI;
    let (sin, cos) = (sine(radians), cosine(radians));
    match (quarter as i64).rem_euclid(4) {
        0 => (sin, cos),
        1 => (cos, -sin),
        2 => (-sin, -cos),
        _ => (-cos, sin),
    }
}

fn log2(value: f64) -> f64 {
    let bits = value.to_bits();
    let mut exponent = (bits >> MANTISSA_BITS) as i64 - EXPONENT_BIAS;
    let fraction = bits & ((1 << MANTISSA_BITS) - 1);
    let mut mantissa = f64::from_bits(fraction | (EXPONENT_BIAS as u64) << MANTISSA_BITS);
    if mantissa > SQRT_2 {
        mantissa /= 2.0;
        exponent += 1;
    }
    let ratio = (mantissa - 1.0) / (mantissa + 1.0);
    let square = ratio * ratio;
    let mut power = ratio;
    let mut sum = ratio;
    for step in 1..TAYLOR_TERMS {
        power *= square;
        sum += power / f64::from(2 * step + 1);
    }
    exponent as f64 + 2.0 * sum / LN_2
}

fn exp2(value: f64) -> f64 {
    if value < MIN_EXPONENT {
        return 0.0;
    }
    let value = if value > MAX_EXPONENT {
        MAX_EXPONENT
    } else {
        value
    };
    let whole = (value + 0.5).floor();
    let rest = (value - whole) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for step in 1..=TAYLOR_TERMS {
        term = term * rest / f64::from(step);
        sum += term;
    }
    let scale = f64::from_bits(((whole as i64 + EXPONENT_BIAS) as u64) << MANTISSA_BITS);
    sum * scale
}

pub(crate) fn power(base: f64, exponent: f64) -> f64 {
    if base < f64::MIN_POSITIVE {
        0.0
    } else if exponent == 1.0 {
        base
    } else {
        exp2(exponent * log2(base))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agrees(value: f64, wanted: f64) -> bool {
        (value - wanted).abs() <= 1e-13 * wanted.abs().max(1.0)
    }

    #[test]
    fn angles_agree_with_the_standard_library() {
        for step in -4_000..4_000 {
            let degrees = f64::from(step) * 0.37;
            let (sin, cos) = sin_cos_degrees(degrees);
            let (wanted_sin, wanted_cos) = degrees.to_radians().sin_cos();
            assert!(agrees(sin, wanted_sin), "{degrees} {sin} {wanted_sin}");
            assert!(agrees(cos, wanted_cos), "{degrees} {cos} {wanted_cos}");
        }
    }

    #[test]
    fn right_angles_are_exact() {
        for (degrees, sin, cos) in [
            (0.0, 0.0, 1.0),
            (90.0, 1.0, 0.0),
            (180.0, 0.0, -1.0),
            (-90.0, -1.0, 0.0),
            (270.0, -1.0, 0.0),
            (-180.0, 0.0, -1.0),
            (720.0, 0.0, 1.0),
        ] {
            assert_eq!(sin_cos_degrees(degrees), (sin, cos), "{degrees}");
        }
    }

    #[test]
    fn powers_agree_with_the_standard_library() {
        for exponent in [0.25, 0.5, 1.0, 1.7, 2.0, 2.2, 4.0, 8.0] {
            for step in 0..=2_000 {
                let base = f64::from(step) / 1_000.0;
                let value = power(base, exponent);
                let wanted = base.powf(exponent);
                assert!(agrees(value, wanted), "{base} {exponent} {value} {wanted}");
            }
        }
        assert_eq!(power(1e-300, 8.0), 0.0);
    }

    #[test]
    fn the_last_bit_is_the_same_on_every_machine() {
        let mut hasher = tickora_core::hash::StateHasher::new();
        for step in 1..500 {
            let (sin, cos) = sin_cos_degrees(f64::from(step) * 0.731);
            for value in [sin, cos, power(f64::from(step) / 500.0, 2.2)] {
                hasher.write_u64(value.to_bits());
            }
        }
        assert_eq!(hasher.finish(), 3_940_939_190_154_073_536);
    }
}
