use std::hint::black_box;
use std::time::Instant;
use tickora_solver::real::Real;
use tickora_solver::trig::{atan2, compute_cos_sin};
use tickora_solver::wide::{U256, div_i128, isqrt_u128};

const COUNT: usize = 4096;
const ROUNDS: usize = 200;

fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

fn wide(state: &mut u64, bits: u32) -> i128 {
    let value = (next(state) as u128) << 64 | next(state) as u128;
    (value >> (128 - bits)) as i128 | 1
}

fn measure<T>(name: &str, inputs: &[T], work: impl Fn(&T) -> i64) {
    let mut best = f64::MAX;
    for _ in 0..ROUNDS {
        let start = Instant::now();
        let mut sum = 0i64;
        for input in inputs {
            sum = sum.wrapping_add(work(black_box(input)));
        }
        black_box(sum);
        best = best.min(start.elapsed().as_nanos() as f64 / inputs.len() as f64);
    }
    println!("{name:<46} {best:6.1} ns");
}

fn main() {
    let mut state = 0x9E3779B97F4A7C15;
    let mut pairs = |a: u32, b: u32| -> Vec<(i128, i128)> {
        (0..COUNT)
            .map(|_| (wide(&mut state, a), wide(&mut state, b)))
            .collect()
    };
    let reals = |pairs: &[(i128, i128)]| -> Vec<(Real, Real)> {
        pairs
            .iter()
            .map(|&(a, b)| (Real::from_raw(a as i64), Real::from_raw(b as i64)))
            .collect()
    };
    let small = reals(&pairs(30, 24));
    let large = reals(&pairs(60, 40));
    measure("product", &small, |&(a, b)| (a * b).raw());
    measure("quotient, 64-bit path", &small, |&(a, b)| (a / b).raw());
    measure("quotient, 128-bit path", &large, |&(a, b)| (a / b).raw());
    measure("square root", &small, |&(a, _)| a.sqrt().raw());
    measure("sine and cosine", &small, |&(a, _)| {
        compute_cos_sin(a).sine.raw()
    });
    measure("arc tangent", &small, |&(a, b)| atan2(a, b).raw());
    for (a, b) in [(60, 40), (100, 60), (120, 64), (126, 90)] {
        let inputs = pairs(a, b);
        measure(
            &format!("{a} bits by {b} bits, div_i128"),
            &inputs,
            |&(a, b)| div_i128(a, b) as i64,
        );
        measure(
            &format!("{a} bits by {b} bits, plain"),
            &inputs,
            |&(a, b)| (a / b) as i64,
        );
    }
    for bits in [60, 100] {
        let inputs = pairs(bits, 1);
        measure(
            &format!("root of {bits} bits, isqrt_u128"),
            &inputs,
            |&(a, _)| isqrt_u128(a as u128) as i64,
        );
        measure(
            &format!("root of {bits} bits, standard library"),
            &inputs,
            |&(a, _)| (a as u128).isqrt() as i64,
        );
    }
    let inputs = pairs(120, 120);
    measure("256 bits by 128 bits", &inputs, |&(a, b)| {
        U256::from_i128(a).shl(56).div_rem(U256::from_i128(b)).0.low as i64
    });
}
