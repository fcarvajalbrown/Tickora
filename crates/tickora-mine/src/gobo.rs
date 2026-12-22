use std::f64::consts::TAU;
use std::sync::Arc;

use tickora_render::Image;

pub const SIDE: u32 = 256;

const HOT_WIDTH: f64 = 0.42;
const SPILL: f64 = 0.24;
const RING_DEPTH: f64 = 0.14;
const RING_TURNS: f64 = 3.5;
const RIM: f64 = 0.88;
const RIM_SOFTNESS: f64 = 0.34;
const RAGGED: [(f64, f64, f64); 3] = [(5.0, 0.045, 0.7), (11.0, 0.032, 2.9), (23.0, 0.022, 5.1)];

pub fn intensity(x: f64, y: f64) -> f64 {
    let radius = x.hypot(y);
    let angle = y.atan2(x);
    let rim = RAGGED.iter().fold(RIM, |rim, &(lobes, depth, phase)| {
        rim + depth * (lobes * angle + phase).sin()
    });
    let edge = ((rim - radius) / RIM_SOFTNESS).clamp(0.0, 1.0);
    let edge = edge * edge * (3.0 - 2.0 * edge);
    let hot = SPILL + (1.0 - SPILL) * (-(radius / HOT_WIDTH).powi(2)).exp();
    let rings = 1.0 - RING_DEPTH * (0.5 - 0.5 * (TAU * RING_TURNS * radius).cos());
    hot * rings * edge
}

pub fn image() -> Arc<Image> {
    let half = f64::from(SIDE) / 2.0;
    let pixels = (0..SIDE)
        .flat_map(|row| (0..SIDE).map(move |column| (row, column)))
        .flat_map(|(row, column)| {
            let x = (f64::from(column) + 0.5 - half) / half;
            let y = (half - f64::from(row) - 0.5) / half;
            let byte = (intensity(x, y).powf(1.0 / 2.2) * 255.0).round() as u8;
            [byte, byte, byte, 255]
        })
        .collect();
    Arc::new(Image {
        width: SIDE,
        height: SIDE,
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_centre_is_hottest_and_nothing_leaks_past_the_rim() {
        assert!(intensity(0.0, 0.0) > 0.9);
        assert!(intensity(0.0, 0.0) > 2.0 * intensity(0.6, 0.0));
        for step in 0..360 {
            let (sin, cos) = f64::from(step).to_radians().sin_cos();
            assert_eq!(intensity(cos, sin), 0.0);
        }
    }

    #[test]
    fn the_rim_is_ragged() {
        let around: Vec<u64> = (0..16)
            .map(|step| {
                let (sin, cos) = (f64::from(step) * TAU / 16.0).sin_cos();
                (intensity(0.85 * cos, 0.85 * sin) * 1_000.0) as u64
            })
            .collect();
        assert!(around.iter().max() > around.iter().min(), "{around:?}");
    }

    #[test]
    fn the_image_is_square_and_the_same_every_time() {
        let first = image();
        assert_eq!((first.width, first.height), (SIDE, SIDE));
        assert_eq!(first, image());
    }
}
