mod common;

use common::{SEED, Worst, from_f64, hard_cases, nearest, random_raw, to_f64, xorshift};
use tickora_solver::fix;
use tickora_solver::real::{Fixed30, Real};
use tickora_solver::trig::{PI, TWO_PI, atan2, compute_cos_sin, exp2, log2, pow, unwind_angle};
use tickora_solver::wide::{
    U256, cofactor_i128, div_i128, div_shifted, div_shifted_256, div_shifted_wide, isqrt_u128,
};

const SMALL_ANGLE: i64 = 32 * 65536;
const MIDDLE_ANGLE: i64 = 1 << 37;

fn raw(value: i64) -> Real {
    Real::from_raw(value)
}

fn random_u128(state: &mut u64) -> u128 {
    let bits = (xorshift(state) % 128) as u32;
    ((xorshift(state) as u128) << 64 | xorshift(state) as u128) >> bits
}

fn random_u256(state: &mut u64) -> U256 {
    let bits = (xorshift(state) % 256) as u32;
    let limb = |state: &mut u64| match xorshift(state) % 4 {
        0 => 0,
        1 => u64::MAX,
        _ => xorshift(state),
    };
    let mut half = || (limb(state) as u128) << 64 | limb(state) as u128;
    U256 {
        high: half(),
        low: half(),
    }
    .shr(bits)
}

#[test]
fn constants_round_to_the_nearest_step() {
    assert_eq!(fix!(1.0).raw(), 65536);
    assert_eq!(fix!(0.5), Real::HALF);
    assert_eq!(fix!(-0.42), -fix!(0.42));
    assert_eq!(fix!(0.42).raw(), 27525);
    assert_eq!(fix!(1.0e5).raw(), 6_553_600_000);
    assert_eq!(fix!(0.0000076).raw(), 0);
    assert_eq!(fix!(0.0000077).raw(), 1);
    assert_eq!(PI.raw(), 205887);
    assert_eq!(TWO_PI.raw(), 411775);
}

#[test]
fn limits_are_symmetric_and_the_lowest_number_is_invalid() {
    assert_eq!(Real::MAX.raw(), i64::MAX);
    assert_eq!(Real::MIN, -Real::MAX);
    assert!(Real::MIN.is_valid() && Real::MAX.is_valid());
    assert!(!Real::INVALID.is_valid());
    assert_eq!(Real::MAX.saturating_add(Real::EPSILON), Real::MAX);
    assert_eq!(Real::MIN.saturating_sub(Real::EPSILON), Real::MIN);
    assert_eq!(Real::MIN.saturating_add(Real::MIN), Real::MIN);
    assert_eq!(Real::MAX.wrapping_add(raw(2)), Real::MIN);
}

#[test]
#[cfg(debug_assertions)]
fn a_product_out_of_range_stops_unless_it_wraps_on_purpose() {
    let large = fix!(1.2e7);
    assert!(std::panic::catch_unwind(|| large * large).is_err());
    assert!(std::panic::catch_unwind(|| Real::MAX + Real::EPSILON).is_err());
    let exact = large.raw() as i128 * large.raw() as i128 >> 16;
    assert_eq!(large.wrapping_mul(large).raw(), exact as i64);
}

#[test]
fn products_round_half_up() {
    assert_eq!(raw(1) * fix!(0.5), raw(1));
    assert_eq!(raw(-1) * fix!(0.5), raw(0));
    assert_eq!(raw(-3) * fix!(0.5), raw(-1));
    assert_eq!(raw(255) * raw(128), raw(0));
    assert_eq!(raw(256) * raw(128), raw(1));
    assert_eq!(raw(-256) * raw(128), raw(0));
    assert_eq!(raw(-257) * raw(128), raw(-1));
}

#[test]
fn quotients_round_towards_zero() {
    assert_eq!(fix!(1.0) / fix!(3.0), raw(21845));
    assert_eq!(fix!(-1.0) / fix!(3.0), raw(-21845));
    assert_eq!(fix!(1.0) / fix!(-3.0), raw(-21845));
    let mut state = SEED;
    for _ in 0..1 << 18 {
        let (a_bits, b_bits) = (xorshift(&mut state) % 63, xorshift(&mut state) % 63);
        let a = random_raw(&mut state, -i64::MAX, i64::MAX) >> a_bits;
        let b = random_raw(&mut state, -i64::MAX, i64::MAX) >> b_bits;
        if b != 0 {
            let exact = ((a as i128) << 16) / b as i128;
            let expected = exact.clamp(-(i64::MAX as i128), i64::MAX as i128);
            assert_eq!((raw(a) / raw(b)).raw() as i128, expected, "{a} / {b}");
            let factor = random_raw(&mut state, -i64::MAX, i64::MAX);
            let exact = a as i128 * factor as i128 / b as i128;
            let expected = exact.clamp(-(i64::MAX as i128), i64::MAX as i128);
            assert_eq!(raw(a).mul_div(raw(factor), raw(b)).raw() as i128, expected);
        }
    }
}

#[test]
fn division_by_zero_gives_the_limit_with_the_sign() {
    assert_eq!(fix!(1.0) / Real::ZERO, Real::MAX);
    assert_eq!(fix!(-1.0) / Real::ZERO, Real::MIN);
    assert_eq!(Real::ZERO / Real::ZERO, Real::ZERO);
    assert_eq!(fix!(1.0).mul_div(fix!(-2.0), Real::ZERO), Real::MIN);
    assert_eq!(Real::MAX / Real::EPSILON, Real::MAX);
    assert_eq!(Real::MIN / Real::EPSILON, Real::MIN);
}

#[test]
fn whole_numbers() {
    for (value, truncated, floored, rounded) in [
        (fix!(2.5), 2, 2, 3),
        (fix!(-2.5), -2, -3, -2),
        (fix!(-2.75), -2, -3, -3),
        (fix!(2.0), 2, 2, 2),
        (raw(-1), 0, -1, 0),
    ] {
        assert_eq!(value.trunc_to_int(), truncated);
        assert_eq!(value.floor_to_int(), floored);
        assert_eq!(value.round_to_int(), rounded);
        assert_eq!(value.floor(), Real::from_int(floored as i64));
        assert_eq!(value.ceil(), -(-value).floor());
    }
}

#[test]
fn square_root_is_the_exact_root_rounded_down() {
    assert_eq!(raw(10).sqrt(), raw(809));
    assert_eq!(fix!(4.0).sqrt(), fix!(2.0));
    assert_eq!(raw(-1).sqrt(), Real::ZERO);
    assert_eq!(Real::MAX.sqrt().raw(), 777472127993);

    let exact = |input: i64| ((input.max(0) as u128) << 16).isqrt() as i64;
    let mut worst = Worst::new("sqrt");
    for input in hard_cases(&[1, 1 << 48]).into_iter().chain(1..=1 << 20) {
        worst.add(input, raw(input).sqrt().raw(), exact(input));
    }
    let mut state = SEED;
    for _ in 0..1 << 20 {
        let input = random_raw(&mut state, 1, i64::MAX);
        worst.add(input, raw(input).sqrt().raw(), exact(input));
    }
    worst.check(0);
}

#[test]
fn wide_square_root_is_exact() {
    let mut state = SEED;
    for _ in 0..1 << 20 {
        let value = random_u128(&mut state);
        let root = isqrt_u128(value);
        assert_eq!(root as u128, value.isqrt());
        let square = root as u128 * root as u128;
        assert_eq!(isqrt_u128(square), root);
        if square > 0 {
            assert_eq!(isqrt_u128(square - 1), root - 1);
        }
    }
    assert_eq!(isqrt_u128(u128::MAX), u64::MAX);
    assert_eq!(isqrt_u128(0), 0);
}

#[test]
fn wide_division_matches_the_language() {
    let mut state = SEED;
    for _ in 0..1 << 18 {
        let a = random_u128(&mut state) as i128;
        let b = random_u128(&mut state) as i128;
        if b != 0 && !(a == i128::MIN && b == -1) {
            assert_eq!(div_i128(a, b), a / b, "{a} / {b}");
        }
    }
}

#[test]
fn numbers_of_256_bits_divide_back() {
    let mut state = SEED;
    let mut long = 0;
    for _ in 0..1 << 19 {
        let dividend = random_u256(&mut state);
        let divisor = random_u256(&mut state);
        let (quotient, remainder) = dividend.div_rem(divisor);
        if divisor.is_zero() {
            assert!(quotient.is_zero() && remainder.is_zero());
            continue;
        }
        assert!(remainder < divisor);
        assert_eq!(
            multiply_low(quotient, divisor).wrapping_add(remainder),
            dividend
        );
        long += (divisor.low >> 64 != 0 && !quotient.is_zero()) as u32;
    }
    assert!(long > 50_000, "{long}");
}

fn multiply_low(a: U256, b: U256) -> U256 {
    let part = |value: u128, factor: u128| {
        U256::mul_u128_by_u64(value, factor as u64)
            .wrapping_add(U256::mul_u128_by_u64(value, (factor >> 64) as u64).shl(64))
    };
    part(a.low, b.low)
        .wrapping_add(part(a.low, b.high).shl(128))
        .wrapping_add(part(a.high, b.low).shl(128))
}

#[test]
fn a_quotient_digit_that_is_one_too_large_is_put_back() {
    let dividend = U256 {
        high: 0x7FFF_FFFF_FFFF_FFFF_8000_0000_0000_0000,
        low: 0,
    };
    let divisor = U256 {
        high: 0x8000_0000_0000_0000,
        low: 1,
    };
    let (quotient, remainder) = dividend.div_rem(divisor);
    assert_eq!(quotient, U256::from_u128(0xFFFF_FFFF_FFFF_FFFE));
    assert_eq!(
        multiply_low(quotient, divisor).wrapping_add(remainder),
        dividend
    );
    assert!(remainder < divisor);
}

#[test]
fn signed_products_of_256_bits() {
    let mut state = SEED;
    for _ in 0..1 << 16 {
        let a = random_u128(&mut state) as i128;
        let b = xorshift(&mut state) as i64;
        assert_eq!(U256::mul_i128_by_i64(a, b), U256::mul_i128(a, b as i128));
        assert_eq!(
            U256::mul_i128(a, b as i128).wrapping_neg(),
            U256::mul_i128(-(a >> 1) * 2 - (a & 1), b as i128)
        );
        let small = a >> 64;
        assert_eq!(
            U256::mul_i128_by_i64(small, b),
            U256::from_i128(small * b as i128)
        );
        assert_eq!(
            U256::from_i128(a).signed_abs(),
            U256::from_u128(a.unsigned_abs())
        );
    }
}

#[test]
fn shifted_quotients_agree_and_stop_at_the_limits() {
    let mut state = SEED;
    for _ in 0..1 << 17 {
        let numerator = random_raw(&mut state, -(1 << 62), 1 << 62) as i128;
        let denominator = random_raw(&mut state, -(1 << 50), 1 << 50) as i128;
        if denominator != 0 {
            let narrow = div_shifted(numerator, 32, denominator);
            let wide = U256::from_i128(denominator);
            assert_eq!(narrow, div_shifted_wide(numerator, 32, wide));
            assert_eq!(
                narrow,
                div_shifted_256(U256::from_i128(numerator), 32, wide)
            );
        }
    }
    assert_eq!(div_shifted(1, 100, 1), i64::MAX);
    assert_eq!(div_shifted(-1, 100, 1), -i64::MAX);
    assert_eq!(div_shifted_wide(-1, 100, U256::from_u128(1)), -i64::MAX);
    assert_eq!(
        cofactor_i128(i64::MAX, i64::MAX, -i64::MAX, i64::MAX),
        2 * (i64::MAX as i128).pow(2)
    );
}

#[test]
fn sine_and_cosine_within_the_bounds_of_the_c_tests() {
    let mut small = Worst::new("sine and cosine below 32");
    let mut middle_excess = i64::MIN;
    let mut state = SEED;
    let step = 2 * SMALL_ANGLE / (1 << 20);
    let sweep = (0..1 << 20).map(|index| -SMALL_ANGLE + step / 2 + index * step);
    let mut inputs: Vec<i64> =
        hard_cases(&[-MIDDLE_ANGLE, -SMALL_ANGLE, SMALL_ANGLE, MIDDLE_ANGLE]);
    inputs.extend(sweep);
    for octave in 5..=20 {
        for index in 0..1 << 16 {
            let base = 1i64 << (octave + 16);
            let input = base + (xorshift(&mut state) & (base as u64 - 1)) as i64;
            inputs.push(if index % 2 == 0 { input } else { -input });
        }
    }
    for input in inputs {
        let got = compute_cos_sin(raw(input));
        let angle = to_f64(raw(input));
        let magnitude = input.unsigned_abs();
        for (got, want) in [
            (got.sine.raw(), nearest(angle.sin())),
            (got.cosine.raw(), nearest(angle.cos())),
        ] {
            if magnitude < SMALL_ANGLE as u64 {
                small.add(input, got, want);
            } else if magnitude < MIDDLE_ANGLE as u64 {
                let bound = 108 + magnitude.div_ceil(16 * 65536) as i64;
                middle_excess = middle_excess.max(got.abs_diff(want) as i64 - bound);
            }
        }
    }
    small.check(107);
    assert!(middle_excess <= 0, "{middle_excess}");
}

#[test]
fn unwound_angles_stay_within_half_a_turn() {
    let mut state = SEED;
    for _ in 0..1 << 18 {
        let input = random_raw(&mut state, -i64::MAX, i64::MAX) >> (xorshift(&mut state) % 60);
        let angle = unwind_angle(raw(input));
        assert!(
            angle.abs().raw() <= TWO_PI.raw() / 2 + (input.unsigned_abs() >> 16) as i64 / 4 + 3
        );
        assert_eq!(
            (input as i128 - angle.raw() as i128) % TWO_PI.raw() as i128,
            0
        );
    }
}

#[test]
fn arc_tangent_within_the_bounds_of_the_c_tests() {
    assert_eq!(atan2(raw(0), raw(0)), Real::ZERO);
    assert_eq!(atan2(raw(0), raw(-1)).raw(), 205887);
    let mut worst = Worst::new("atan2");
    let mut add = |y: i64, x: i64| {
        if x != 0 || y != 0 {
            worst.add(
                y,
                atan2(raw(y), raw(x)).raw(),
                nearest((y as f64).atan2(x as f64)),
            );
        }
    };
    let hard = hard_cases(&[]);
    let subset: Vec<i64> = hard
        .iter()
        .step_by(hard.len() / 256)
        .copied()
        .take(256)
        .collect();
    for &y in &subset {
        for &x in &subset {
            add(y, x);
        }
    }
    let mut state = SEED;
    for (count, bits) in [(1 << 20, 20), (1 << 18, 46)] {
        for _ in 0..count {
            let y = random_raw(&mut state, -(1 << bits), 1 << bits);
            let x = random_raw(&mut state, -(1 << bits), 1 << bits);
            add(y, x);
        }
    }
    for index in 0..4096 {
        let angle = std::f64::consts::TAU / 2.0 * index as f64 / 4096.0;
        add(nearest(angle.sin()), nearest(angle.cos()));
    }
    worst.check(2);
}

#[test]
fn logarithm_is_the_nearest_step() {
    assert_eq!(log2(Real::ZERO), Real::INVALID);
    assert_eq!(log2(Real::MIN), Real::INVALID);
    let mut worst = Worst::new("log2");
    let mut state = SEED;
    let inputs = hard_cases(&[]).into_iter().filter(|&input| input > 0);
    let powers = (0..=62).map(|power| 1i64 << power);
    let mut random = Vec::new();
    random.resize_with(1 << 20, || random_raw(&mut state, 1, i64::MAX));
    for input in inputs.chain(1..=1 << 20).chain(powers).chain(random) {
        worst.add(
            input,
            log2(raw(input)).raw(),
            nearest(to_f64(raw(input)).log2()),
        );
    }
    worst.check(0);
}

#[test]
fn power_of_two_within_the_bounds_of_the_c_tests() {
    assert_eq!(exp2(fix!(47.0)), Real::MAX);
    assert_eq!(exp2(Real::MAX), Real::MAX);
    let add = |worst: &mut Worst, input: i64| {
        worst.add(
            input,
            exp2(raw(input)).raw(),
            nearest(to_f64(raw(input)).exp2()),
        );
    };
    let mut low = Worst::new("exp2 below 8");
    (-17 * 65536..8 * 65536).for_each(|input| add(&mut low, input));
    let mut state = SEED;
    for _ in 0..1 << 18 {
        add(
            &mut low,
            random_raw(&mut state, -48 * 65536, -17 * 65536 - 1),
        );
    }
    low.check(1);
    let mut middle = Worst::new("exp2 from 8 to 16");
    (8 * 65536..16 * 65536).for_each(|input| add(&mut middle, input));
    middle.check(5);
    let mut state = SEED;
    for _ in 0..1 << 20 {
        let input = random_raw(&mut state, 16 * 65536, 47 * 65536 - 1);
        let want = nearest(to_f64(raw(input)).exp2());
        let relative = exp2(raw(input)).raw().abs_diff(want) as f64 / want as f64;
        assert!(relative <= 2.0f64.powi(-29), "{input}: {relative}");
    }
    assert_eq!(pow(raw(-1), fix!(2.0)), Real::ZERO);
    assert_eq!(pow(fix!(1.5), Real::ZERO), Real::ONE);
    assert!((to_f64(pow(fix!(1.5), fix!(2.0))) - 2.25).abs() < 2.0e-4);
}

#[test]
fn thirty_bit_numbers_come_back_exactly() {
    for index in -1024..=1024 {
        let value = from_f64(index as f64 / 512.0);
        if value < fix!(2.0) {
            assert_eq!(Fixed30::from_real(value).to_real(), value);
        }
    }
    assert_eq!(Fixed30::from_raw(1 << 13).to_real(), raw(1));
    assert_eq!(Fixed30::from_raw((1 << 13) - 1).to_real(), raw(0));
    assert_eq!(Fixed30::from_real(fix!(3.0)).raw(), i32::MAX);
    assert_eq!(Fixed30::from_real(fix!(-3.0)).raw(), i32::MIN);
}
