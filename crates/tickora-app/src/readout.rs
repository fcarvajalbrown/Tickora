use std::collections::VecDeque;
use std::time::Duration;

use tickora_render::Scene3;

use crate::canvas::Canvas;
use crate::font;
use crate::paint::{DIM, Metrics, PLATE, TEXT, shadowed};

const KEPT_FRAMES: usize = 60;

#[derive(Debug, Default)]
pub struct FrameTimes(VecDeque<f64>);

impl FrameTimes {
    pub fn add(&mut self, elapsed: Duration) {
        if self.0.len() == KEPT_FRAMES {
            self.0.pop_front();
        }
        self.0.push_back(elapsed.as_secs_f64() * 1000.0);
    }

    pub fn mean_and_worst(&self) -> (f64, f64) {
        let mean = self.0.iter().sum::<f64>() / self.0.len().max(1) as f64;
        (mean, self.0.iter().copied().fold(0.0, f64::max))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Readout {
    pub frame_ms: f64,
    pub worst_ms: f64,
    pub triangles: usize,
    pub lights: usize,
    pub shadowed: usize,
    pub tick: u64,
    pub adapter: String,
    pub state_hash: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadoutWords {
    pub names: [&'static str; Readout::ROWS],
    pub not_measured: &'static str,
    pub worst: &'static str,
    pub with_shadows: &'static str,
}

impl Default for ReadoutWords {
    fn default() -> Self {
        ReadoutWords {
            names: [
                "Frame time",
                "Triangles",
                "Lights",
                "Tick",
                "State hash",
                "Adapter",
            ],
            not_measured: "not measured",
            worst: "worst",
            with_shadows: "with shadows",
        }
    }
}

impl Readout {
    pub const ROWS: usize = 6;

    pub fn count(mut self, scene: &Scene3) -> Self {
        self.triangles = scene
            .instances
            .iter()
            .map(|instance| instance.mesh.triangle_count())
            .sum();
        self.lights = scene.lights.len() + scene.spots.len();
        self.shadowed = scene.spots.iter().filter(|spot| spot.cast_shadows).count();
        self
    }

    pub fn rows(&self, words: &ReadoutWords) -> [(&'static str, String); Readout::ROWS] {
        let frame = if self.frame_ms > 0.0 {
            format!(
                "{:.1} ms, {} {:.1}",
                self.frame_ms, words.worst, self.worst_ms
            )
        } else {
            words.not_measured.to_string()
        };
        let [frame_time, triangles, lights, tick, state_hash, adapter] = words.names;
        [
            (frame_time, frame),
            (triangles, self.triangles.to_string()),
            (
                lights,
                format!("{}, {} {}", self.lights, self.shadowed, words.with_shadows),
            ),
            (tick, self.tick.to_string()),
            (state_hash, format!("{:016x}", self.state_hash)),
            (adapter, self.adapter.clone()),
        ]
    }

    pub fn draw(&self, canvas: &mut Canvas, words: &ReadoutWords) -> i32 {
        let metrics = Metrics::new(canvas.width, canvas.height);
        let face = font::face(metrics.small * 4 / 5);
        let rows = self.rows(words);
        let widest = rows
            .iter()
            .map(|(name, _)| face.width(name, 0))
            .max()
            .unwrap_or(0) as i32;
        let left = face.size as i32;
        let second = left + widest + face.size as i32;
        let step = face.size as i32 * 3 / 2;
        let longest = rows
            .iter()
            .map(|(_, shown)| face.width(shown, 0))
            .max()
            .unwrap_or(0) as i32;
        let right = (second + longest + left / 2).min(canvas.width as i32);
        let bottom = (left + rows.len() as i32 * step).min(canvas.height as i32);
        canvas.fill((left / 2, left / 2), (right, bottom), PLATE);
        for (index, (name, shown)) in rows.iter().enumerate() {
            let y = left + index as i32 * step;
            let room = canvas.width.saturating_sub((second + left) as u32);
            let fitted = font::fitted(face.size, shown, 0, room);
            shadowed(canvas, face, name, (left, y), 0, DIM);
            let shown = fitted.shortened(shown, room);
            shadowed(canvas, fitted, &shown, (second, y), 0, TEXT);
        }
        bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_times_keep_the_last_sixty() {
        let mut times = FrameTimes::default();
        assert_eq!(times.mean_and_worst(), (0.0, 0.0));
        times.add(Duration::from_millis(500));
        for _ in 0..KEPT_FRAMES {
            times.add(Duration::from_millis(8));
        }
        let (mean, worst) = times.mean_and_worst();
        assert!((mean - 8.0).abs() < 1e-9 && (worst - 8.0).abs() < 1e-9);
    }
}
