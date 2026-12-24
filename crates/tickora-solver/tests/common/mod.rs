#![allow(dead_code)]

pub mod scene;

use tickora_solver::math_functions::{Quat, Vec3, mul_sv};
use tickora_solver::real::Real;

pub const SEED: u64 = 0x9E3779B97F4A7C15;

pub fn to_f64(value: Real) -> f64 {
    value.raw() as f64 / 65536.0
}

pub fn from_f64(value: f64) -> Real {
    let half = if value >= 0.0 { 0.5 } else { -0.5 };
    Real::from_raw((value * 65536.0 + half) as i64)
}

pub fn nearest(value: f64) -> i64 {
    (value * 65536.0).round_ties_even() as i64
}

pub fn xorshift(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

pub fn random_raw(state: &mut u64, low: i64, high: i64) -> i64 {
    let span = (high as u64).wrapping_sub(low as u64);
    let value = xorshift(state);
    let offset = if span == u64::MAX {
        value
    } else {
        value % (span + 1)
    };
    (low as u64).wrapping_add(offset) as i64
}

pub fn hard_cases(edges: &[i64]) -> Vec<i64> {
    let mut raws = vec![0, 1, -1, 2, -2];
    for quarter in -64..=64 {
        let centre = nearest(quarter as f64 * std::f64::consts::FRAC_PI_2);
        raws.extend((-4096..=4096).map(|offset| centre + offset));
    }
    for power in 20..=62 {
        raws.extend([1i64 << power, -(1i64 << power)]);
    }
    raws.extend([i64::MAX, i64::MIN + 1]);
    for &edge in edges {
        raws.extend([edge - 1, edge, edge + 1]);
    }
    raws
}

pub struct Worst {
    pub name: &'static str,
    pub distance: u64,
    pub input: i64,
    pub count: u64,
}

impl Worst {
    pub fn new(name: &'static str) -> Worst {
        Worst {
            name,
            distance: 0,
            input: 0,
            count: 0,
        }
    }

    pub fn add(&mut self, input: i64, got: i64, want: i64) {
        let distance = got.abs_diff(want);
        if distance > self.distance {
            self.distance = distance;
            self.input = input;
        }
        self.count += 1;
    }

    pub fn check(&self, bound: u64) {
        println!(
            "{}: {} inputs, worst {} steps at {}",
            self.name, self.count, self.distance, self.input
        );
        assert!(
            self.distance <= bound,
            "{}: {} steps at {}, bound {bound}",
            self.name,
            self.distance,
            self.input
        );
    }
}

pub fn turn(axis: Vec3, radians: f64) -> Quat {
    let half = 0.5 * radians;
    Quat::new(mul_sv(from_f64(half.sin()), axis), from_f64(half.cos()))
}

const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

pub struct Hash(pub u64);

impl Hash {
    pub fn new() -> Hash {
        Hash(FNV_OFFSET)
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ byte as u64).wrapping_mul(FNV_PRIME);
        }
    }

    pub fn whole(&mut self, value: i64) {
        self.bytes(&value.to_le_bytes());
    }

    pub fn vector(&mut self, value: Vec3) {
        for part in [value.x, value.y, value.z] {
            self.whole(part.raw());
        }
    }
}
