use std::f64::consts::PI;

use crate::format::MAX_SAMPLE;

const ZERO_CROSSINGS: f64 = 32.0;
const PASS: f64 = 0.92;
const KAISER_BETA: f64 = 8.0;
const MOST_PHASES: u64 = 1024;
const MOST_TAPS: usize = 1024;
const ONE: i64 = 1 << 30;

fn greatest_common_divisor(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn bessel(x: f64) -> f64 {
    let quarter = x * x / 4.0;
    let mut term = 1.0;
    let mut sum = 1.0;
    for step in 1..64 {
        term *= quarter / f64::from(step * step);
        sum += term;
    }
    sum
}

fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        libm::sin(PI * x) / (PI * x)
    }
}

fn weights(taps: usize, cutoff: f64, fraction: f64) -> Vec<i64> {
    let half = taps as f64 / 2.0;
    let shape = bessel(KAISER_BETA);
    let raw: Vec<f64> = (0..taps)
        .map(|tap| {
            let away = tap as f64 - (half - 1.0) - fraction;
            let edge = (1.0 - (away / half).powi(2)).max(0.0);
            sinc(away * cutoff) * bessel(KAISER_BETA * edge.sqrt()) / shape
        })
        .collect();
    let sum: f64 = raw.iter().sum();
    let mut whole: Vec<i64> = raw
        .iter()
        .map(|weight| (weight / sum * ONE as f64).round() as i64)
        .collect();
    let left = ONE - whole.iter().sum::<i64>();
    whole[taps / 2 - 1 + usize::from(fraction > 0.5)] += left;
    whole
}

pub fn resample(samples: &[i32], from: u32, to: u32) -> Vec<i32> {
    if from == to || from == 0 || to == 0 {
        return samples.to_vec();
    }
    let (from, to) = (u64::from(from), u64::from(to));
    let shared = greatest_common_divisor(from, to);
    let (step, parts) = (from / shared, to / shared);
    let shrink = (from as f64 / to as f64).max(1.0);
    let taps = ((2.0 * ZERO_CROSSINGS * shrink) as usize).min(MOST_TAPS) & !1;
    let phases = parts.min(MOST_PHASES);
    let table: Vec<Vec<i64>> = (0..phases)
        .map(|phase| weights(taps, PASS / shrink, phase as f64 / phases as f64))
        .collect();
    let count = (samples.len() as u64 * parts).div_ceil(step);
    let before = taps as i64 / 2 - 1;
    (0..count)
        .map(|index| {
            let at = index * step;
            let phase = (at % parts) * phases / parts;
            let first = (at / parts) as i64 - before;
            let skipped = first.min(0).unsigned_abs() as usize;
            let start = first.max(0) as usize;
            let there = samples.get(start..).unwrap_or(&[]);
            let sum: i64 = table[phase as usize]
                .iter()
                .skip(skipped)
                .zip(there)
                .map(|(weight, sample)| weight * i64::from(*sample))
                .sum();
            let rounded = (sum + ONE / 2) >> 30;
            rounded.clamp(-i64::from(MAX_SAMPLE), i64::from(MAX_SAMPLE)) as i32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOUD: f64 = 4_000_000.0;

    fn tone(hz: f64, rate: u32, seconds: f64) -> Vec<i32> {
        let count = (f64::from(rate) * seconds) as usize;
        (0..count)
            .map(|at| (LOUD * (2.0 * PI * hz * at as f64 / f64::from(rate)).sin()) as i32)
            .collect()
    }

    fn worst(found: &[i32], wanted: &[i32]) -> f64 {
        let middle = 2_000..found.len().min(wanted.len()) - 2_000;
        let apart = middle.map(|at| (found[at] - wanted[at]).abs()).max();
        f64::from(apart.unwrap()) / LOUD
    }

    #[test]
    fn a_tone_keeps_its_pitch_level_and_length_from_every_common_rate() {
        for rate in [
            8_000, 11_025, 22_050, 32_000, 44_100, 88_200, 96_000, 192_000,
        ] {
            let found = resample(&tone(1_000.0, rate, 0.5), rate, 48_000);
            assert!(found.len().abs_diff(24_000) < 7, "{rate}: {}", found.len());
            let error = worst(&found, &tone(1_000.0, 48_000, 0.5));
            assert!(error < 0.002, "{rate}: {error}");
        }
    }

    #[test]
    fn what_the_new_rate_cannot_hold_is_removed_instead_of_folding_back() {
        let found = resample(&tone(30_000.0, 96_000, 0.5), 96_000, 48_000);
        let silence = vec![0; found.len()];
        assert!(worst(&found, &silence) < 0.001);
    }

    #[test]
    fn a_steady_level_stays_exact_and_full_scale_never_overflows() {
        let steady = resample(&[1_000; 4_000], 44_100, 48_000);
        assert!(steady[200..4_000].iter().all(|sample| *sample == 1_000));
        let square: Vec<i32> = (0..4_000)
            .map(|at| {
                if at / 20 % 2 == 0 {
                    MAX_SAMPLE
                } else {
                    -MAX_SAMPLE
                }
            })
            .collect();
        let found = resample(&square, 44_100, 48_000);
        assert!(found.iter().all(|sample| sample.abs() <= MAX_SAMPLE));
    }

    #[test]
    fn odd_rates_and_tiny_files_do_not_panic() {
        for rate in [1, 7, 4_001, 44_056, 47_999, 384_000] {
            assert!(!resample(&[5, -5, 5], rate, 48_000).is_empty(), "{rate}");
        }
        assert!(resample(&[], 44_100, 48_000).is_empty());
    }
}
