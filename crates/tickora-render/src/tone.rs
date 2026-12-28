use crate::light::ShadowQuality;
use crate::relief::Relief;

pub const CONTENT_GAMMA: f64 = 2.2;
pub const DEFAULT_GAMMA: f64 = 2.2;
pub const DEFAULT_EXPOSURE: f64 = 1.0;
pub const DEFAULT_WHITE_POINT: f64 = 11.2;
pub const LEAST_RESOLUTION: u32 = 25;
pub const WHOLE_RESOLUTION: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    pub gamma: f32,
    pub shadow_quality: ShadowQuality,
    pub relief: Relief,
    pub resolution_scale: u32,
}

impl Default for Display {
    fn default() -> Self {
        Display {
            gamma: DEFAULT_GAMMA as f32,
            shadow_quality: ShadowQuality::default(),
            relief: Relief::default(),
            resolution_scale: WHOLE_RESOLUTION,
        }
    }
}

impl Display {
    pub fn drawn_size(&self, (width, height): (u32, u32)) -> (u32, u32) {
        let part = |side: u32| {
            let scaled = u64::from(side) * u64::from(self.resolution_scale);
            let whole = u64::from(WHOLE_RESOLUTION);
            ((scaled + whole / 2) / whole).max(1) as u32
        };
        (part(width), part(height))
    }

    pub fn check(&self) -> Result<(), String> {
        check_positive("gamma", f64::from(self.gamma))?;
        let scale = self.resolution_scale;
        if !(LEAST_RESOLUTION..=WHOLE_RESOLUTION).contains(&scale) {
            return Err(format!(
                "resolution scale must be from {LEAST_RESOLUTION} to {WHOLE_RESOLUTION}, got {scale}"
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Encode {
    #[default]
    Power,
    Srgb,
}

const SRGB_LINEAR_END: f64 = 0.003_130_8;
const SRGB_LINEAR_SLOPE: f64 = 12.92;
const SRGB_SCALE: f64 = 1.055;
const SRGB_POWER: f64 = 2.4;

const A: f64 = 0.15;
const B: f64 = 0.50;
const C: f64 = 0.10;
const D: f64 = 0.20;
const E: f64 = 0.02;
const F: f64 = 0.30;

pub fn decode(encoded: f64) -> f64 {
    encoded.max(0.0).powf(CONTENT_GAMMA)
}

pub fn decode_byte(byte: u8) -> f64 {
    decode(f64::from(byte) / 255.0)
}

pub fn hable(x: f64) -> f64 {
    (x * (A * x + C * B) + D * E) / (x * (A * x + B) + D * F) - E / F
}

pub fn tone_map(linear: f64, exposure: f64, white_point: f64) -> f64 {
    (hable(linear * exposure) / hable(white_point)).clamp(0.0, 1.0)
}

pub fn encode(linear: f64, gamma: f64) -> f64 {
    linear.clamp(0.0, 1.0).powf(1.0 / gamma)
}

pub fn encode_byte(linear: f64, gamma: f64) -> u8 {
    (encode(linear, gamma) * 255.0).round() as u8
}

pub fn encode_srgb(linear: f64) -> f64 {
    let linear = linear.clamp(0.0, 1.0);
    if linear <= SRGB_LINEAR_END {
        SRGB_LINEAR_SLOPE * linear
    } else {
        SRGB_SCALE * linear.powf(1.0 / SRGB_POWER) - (SRGB_SCALE - 1.0)
    }
}

pub fn encode_as(linear: f64, encode: Encode, gamma: f64) -> f64 {
    match encode {
        Encode::Power => self::encode(linear, gamma),
        Encode::Srgb => encode_srgb(linear).powf(DEFAULT_GAMMA / gamma),
    }
}

pub fn encode_byte_as(linear: f64, encode: Encode, gamma: f64) -> u8 {
    (encode_as(linear, encode, gamma) * 255.0).round() as u8
}

pub fn check_positive(name: &str, value: f64) -> Result<(), String> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(format!("{name} must be finite and above 0, got {value}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hable_starts_at_zero() {
        assert!(hable(0.0).abs() < 1e-15);
    }

    #[test]
    fn white_point_maps_to_one() {
        assert_eq!(tone_map(DEFAULT_WHITE_POINT, 1.0, DEFAULT_WHITE_POINT), 1.0);
        assert_eq!(tone_map(4.0, 1.0, 4.0), 1.0);
    }

    #[test]
    fn curve_rises_up_to_the_white_point() {
        let mut previous = tone_map(0.0, 1.0, DEFAULT_WHITE_POINT);
        for step in 1..=6400 {
            let next = tone_map(f64::from(step) / 100.0, 1.0, DEFAULT_WHITE_POINT);
            assert!(next >= previous, "{step}");
            previous = next;
        }
        assert_eq!(previous, 1.0);
    }

    #[test]
    fn exposure_scales_the_input() {
        for x in [0.01, 0.25, 1.0, 3.0] {
            assert_eq!(
                tone_map(x, 2.0, DEFAULT_WHITE_POINT),
                tone_map(x * 2.0, 1.0, DEFAULT_WHITE_POINT)
            );
        }
    }

    #[test]
    fn every_byte_round_trips_at_the_default_gamma() {
        for byte in 0..=255u8 {
            assert_eq!(encode_byte(decode_byte(byte), DEFAULT_GAMMA), byte);
        }
    }

    #[test]
    fn defaults_give_the_design_values() {
        let byte = |x: f64| encode_byte(tone_map(x, 1.0, DEFAULT_WHITE_POINT), DEFAULT_GAMMA);
        assert_eq!(byte(0.05), 42);
        assert_eq!(byte(0.25), 86);
        assert_eq!(byte(0.5), 115);
        assert_eq!(byte(1.0), 148);
        assert_eq!(byte(4.0), 219);
    }

    #[test]
    fn encode_clamps_out_of_range_values() {
        assert_eq!(encode_byte(-1.0, DEFAULT_GAMMA), 0);
        assert_eq!(encode_byte(7.0, DEFAULT_GAMMA), 255);
    }

    #[test]
    fn the_srgb_curve_is_straight_near_black_and_meets_its_power_part() {
        assert_eq!(encode_srgb(0.0), 0.0);
        assert!((encode_srgb(1.0) - 1.0).abs() < 1e-12);
        assert!((encode_srgb(0.001) - 0.012_92).abs() < 1e-12);
        let below = encode_srgb(SRGB_LINEAR_END);
        let above = encode_srgb(SRGB_LINEAR_END + 1e-9);
        assert!((above - below).abs() < 1e-6);
        assert!((encode_srgb(0.5) - 0.735_356_983).abs() < 1e-8);
        assert_eq!(encode_srgb(-2.0), 0.0);
        assert_eq!(encode_srgb(9.0), 1.0);
    }

    #[test]
    fn srgb_holds_near_black_lower_than_the_power_does() {
        for linear in [0.0001, 0.0005, 0.001, 0.002] {
            let srgb = encode_as(linear, Encode::Srgb, DEFAULT_GAMMA);
            let power = encode_as(linear, Encode::Power, DEFAULT_GAMMA);
            assert!(srgb < 0.75 * power, "{linear} {srgb} {power}");
        }
        assert_eq!(encode_byte_as(0.0002, Encode::Srgb, DEFAULT_GAMMA), 1);
        assert_eq!(encode_byte_as(0.0002, Encode::Power, DEFAULT_GAMMA), 5);
    }

    #[test]
    fn the_players_gamma_leaves_srgb_alone_at_its_default_and_the_power_is_as_before() {
        for linear in [0.0, 0.01, 0.2, 0.7, 1.0] {
            assert_eq!(
                encode_as(linear, Encode::Srgb, DEFAULT_GAMMA),
                encode_srgb(linear)
            );
            assert_eq!(encode_as(linear, Encode::Power, 1.8), encode(linear, 1.8));
        }
        assert!(encode_as(0.2, Encode::Srgb, 2.6) > encode_srgb(0.2));
        assert_eq!(Encode::default(), Encode::Power);
    }

    #[test]
    fn only_finite_positive_values_pass() {
        assert!(check_positive("gamma", 2.2).is_ok());
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(check_positive("gamma", bad).is_err());
        }
    }
}
