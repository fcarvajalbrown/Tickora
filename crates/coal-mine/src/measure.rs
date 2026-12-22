use std::fmt::Write;
use std::time::Instant;

use tickora_render::{AdapterChoice, AdapterInfo, Display, Renderer, ViewMode};

use crate::play::Play;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub frames: usize,
    pub mean: f64,
    pub median: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
}

pub fn stats(milliseconds: &[f64]) -> Option<Stats> {
    let mut sorted = milliseconds.to_vec();
    sorted.sort_by(f64::total_cmp);
    let count = sorted.len();
    let max = *sorted.last()?;
    let rank = |percent: usize| sorted[(count * percent).div_ceil(100).max(1) - 1];
    Some(Stats {
        frames: count,
        mean: sorted.iter().sum::<f64>() / count as f64,
        median: rank(50),
        p95: rank(95),
        p99: rank(99),
        max,
    })
}

pub fn report(info: &AdapterInfo, size: (u32, u32), milliseconds: &[f64]) -> String {
    let mut text = format!(
        "adapter: {} ({}, {})\nresolution: {}x{}\n",
        info.name, info.backend, info.device_type, size.0, size.1
    );
    if let Some(stats) = stats(milliseconds) {
        let _ = writeln!(text, "frames: {}", stats.frames);
        for (name, value) in [
            ("mean_ms", stats.mean),
            ("median_ms", stats.median),
            ("p95_ms", stats.p95),
            ("p99_ms", stats.p99),
            ("max_ms", stats.max),
        ] {
            let _ = writeln!(text, "{name}: {value:.3}");
        }
    }
    text
}

pub fn headless(
    seed: u64,
    size: (u32, u32),
    seconds: f64,
    choice: AdapterChoice,
) -> Result<String, String> {
    let renderer = Renderer::new(choice)?;
    let mut target = renderer.offscreen(size.0, size.1)?;
    let mut play = Play::new(seed, 1.0);
    play.never_pause();
    let mut milliseconds = Vec::new();
    let start = Instant::now();
    let mut last = start;
    while start.elapsed().as_secs_f64() < seconds {
        let now = Instant::now();
        play.advance(now.duration_since(last), |_, _| {});
        last = now;
        let (scene, overlay) = play.picture(size.0, size.1);
        renderer.draw3(
            &mut target,
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            &overlay,
        )?;
        milliseconds.push(now.elapsed().as_secs_f64() * 1000.0);
    }
    Ok(report(renderer.info(), target.size(), &milliseconds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_use_the_nearest_rank() {
        let times: Vec<f64> = (1..=100).rev().map(f64::from).collect();
        let result = stats(&times).unwrap();
        assert_eq!(
            result,
            Stats {
                frames: 100,
                mean: 50.5,
                median: 50.0,
                p95: 95.0,
                p99: 99.0,
                max: 100.0,
            }
        );
        assert_eq!(stats(&[]), None);
        assert_eq!(stats(&[3.0]).unwrap().p99, 3.0);
    }
}
