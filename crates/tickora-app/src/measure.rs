use std::fmt::Write;
use std::path::Path;
use std::time::Instant;

use tickora_render::{AdapterChoice, AdapterInfo, Effect, FrameCost, Renderer};

use crate::game::{Game, Place, advance};
use crate::options::Options;
use crate::report::no_graphics;
use crate::session::{self, Summary};
use crate::starts;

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

pub const BUDGET_MS: f64 = 1000.0 / 60.0;
const LOADING_S: f64 = 1.0;
const WORST_LISTED: usize = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub at_s: f64,
    pub total_ms: f64,
    pub advance_ms: f64,
    pub scene_ms: f64,
    pub cost: FrameCost,
}

impl Frame {
    fn phases(&self) -> [(&'static str, f64); 12] {
        let cost = self.cost;
        [
            ("advance", self.advance_ms),
            ("scene", self.scene_ms),
            ("geometry", cost.geometry_ms),
            ("shadows", cost.shadows_ms),
            ("textures", cost.textures_ms),
            ("pipelines", cost.pipelines_ms),
            ("record", cost.record_ms),
            ("mirror", cost.mirror_ms),
            ("submit", cost.submit_ms),
            ("gpu_wait", cost.gpu_wait_ms),
            ("acquire", cost.acquire_ms),
            ("present", cost.present_ms),
        ]
    }

    fn line(&self, index: usize) -> String {
        let mut text = format!(
            "frame {index} at {:.3} s: {:.3} ms;",
            self.at_s, self.total_ms
        );
        for (name, value) in self.phases() {
            let _ = write!(text, " {name} {value:.3}");
        }
        if let Some(effects) = self.cost.effects {
            text.push_str("; on the graphics card:");
            for effect in Effect::ALL {
                let value = effects.milliseconds(effect);
                let _ = write!(text, " {} {value:.3}", effect.name());
            }
        }
        let cost = self.cost;
        let _ = write!(
            text,
            "; textures_uploaded {} pipelines_created {} allocations {} uploaded_kb {} chunks_baked {}",
            cost.textures_uploaded,
            cost.pipelines_created,
            cost.allocations,
            cost.uploaded_kb,
            cost.chunks_baked
        );
        text
    }
}

pub fn breakdown(frames: &[Frame]) -> String {
    let mut text = String::new();
    if frames.is_empty() {
        return text;
    }
    let loaded: Vec<(usize, &Frame)> = frames
        .iter()
        .enumerate()
        .filter(|(_, frame)| frame.at_s >= LOADING_S)
        .collect();
    let _ = writeln!(text, "first_frame_ms: {:.3}", frames[0].total_ms);
    let after = loaded
        .iter()
        .map(|(_, frame)| frame.total_ms)
        .fold(0.0, f64::max);
    let _ = writeln!(text, "max_after_{LOADING_S}s_ms: {after:.3}");
    let over = loaded
        .iter()
        .filter(|(_, frame)| frame.total_ms > BUDGET_MS)
        .count();
    let _ = writeln!(text, "over_budget_after_{LOADING_S}s: {over}");
    text.push_str("phase: median_ms p99_ms max_ms\n");
    for (slot, (name, _)) in frames[0].phases().into_iter().enumerate() {
        let values: Vec<f64> = frames.iter().map(|frame| frame.phases()[slot].1).collect();
        if let Some(stats) = stats(&values) {
            let _ = writeln!(
                text,
                "{name}: {:.3} {:.3} {:.3}",
                stats.median, stats.p99, stats.max
            );
        }
    }
    text.push_str(&effects(frames));
    let uploads: Vec<f64> = frames
        .iter()
        .map(|frame| f64::from(frame.cost.uploaded_kb))
        .collect();
    if let Some(stats) = stats(&uploads) {
        let _ = writeln!(
            text,
            "uploaded_kb: median {} p99 {} max {}",
            stats.median, stats.p99, stats.max
        );
    }
    let mut worst: Vec<usize> = (0..frames.len()).collect();
    worst.sort_by(|a, b| frames[*b].total_ms.total_cmp(&frames[*a].total_ms));
    text.push_str("worst frames:\n");
    for &index in worst.iter().take(WORST_LISTED) {
        let _ = writeln!(text, "{}", frames[index].line(index));
    }
    if let Some((index, frame)) = loaded
        .iter()
        .max_by(|a, b| a.1.total_ms.total_cmp(&b.1.total_ms))
    {
        let _ = writeln!(text, "worst after {LOADING_S} s: {}", frame.line(*index));
    }
    text
}

fn effects(frames: &[Frame]) -> String {
    let timed: Vec<_> = frames
        .iter()
        .filter_map(|frame| frame.cost.effects)
        .collect();
    if timed.is_empty() {
        return "effects: not timed, headless runs on a graphics card with a timer give them\n"
            .to_string();
    }
    let mut text = "effect on the graphics card: median_ms p99_ms max_ms\n".to_string();
    for effect in Effect::ALL {
        let values: Vec<f64> = timed.iter().map(|cost| cost.milliseconds(effect)).collect();
        if let Some(stats) = stats(&values) {
            let _ = writeln!(
                text,
                "gpu_{}: {:.3} {:.3} {:.3}",
                effect.name(),
                stats.median,
                stats.p99,
                stats.max
            );
        }
    }
    text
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

pub fn too_slow(milliseconds: &[f64], limit: Option<f64>) -> Option<String> {
    let slowest = stats(milliseconds)?.p99;
    let limit = limit.filter(|limit| slowest > *limit)?;
    Some(format!(
        "Too slow: the slowest 1% of the frames take {slowest:.3} ms or more, above the limit of {limit} ms"
    ))
}

pub struct Measured {
    pub text: String,
    pub mismatch: bool,
    pub too_slow: Option<String>,
}

fn follow<G: Game>(path: &Path, options: &Options) -> Result<(G, Summary), String> {
    let (log, saved) = session::load(path)?;
    let place = Place {
        project: options.project.as_deref(),
        start: saved.start.as_deref(),
    };
    let sim = G::sim_at(saved.seed, place)?;
    let options = Options {
        start: None,
        data: None,
        ..options.clone()
    };
    let mut game: G = starts::open(saved.seed, &options)?;
    game.stage_mut().follow_recording(sim, log, &saved);
    Ok((game, saved))
}

fn followed(saved: &Summary, played: &Summary) -> (String, bool) {
    let mismatch = played.ticks == saved.ticks && played != saved;
    let verdict = if mismatch {
        "MISMATCH, the game has changed since it was recorded"
    } else if played.ticks == saved.ticks {
        "match"
    } else {
        "not compared, the time ran out before the end"
    };
    let text = format!(
        "replayed_ticks: {} of {}\nreplay_hashes: {verdict}\n",
        played.ticks, saved.ticks
    );
    (text, mismatch)
}

pub fn headless<G: Game>(
    options: &Options,
    seconds: f64,
    choice: AdapterChoice,
) -> Result<Measured, String> {
    let size = options.window_size();
    let renderer = Renderer::new(choice).map_err(no_graphics)?;
    let mut target = renderer.offscreen(size.0, size.1)?;
    let (mut game, saved): (G, _) = match &options.replay {
        Some(path) => follow(path, options).map(|(game, saved)| (game, Some(saved)))?,
        None => (starts::open(options.seed.unwrap_or(1), options)?, None),
    };
    game.stage_mut().never_pause();
    let loading = Instant::now();
    let mut everything = game.draw(size.0, size.1);
    game.preload(&mut everything.scene);
    renderer.preload_offscreen(&mut target, &everything.scene, &everything.display)?;
    renderer.time_effects(&mut target)?;
    let load_ms = loading.elapsed().as_secs_f64() * 1000.0;
    let mut frames = Vec::new();
    let start = Instant::now();
    let mut last = start;
    while start.elapsed().as_secs_f64() < seconds && !game.stage().recording_ended() {
        let now = Instant::now();
        advance(&mut game, now.duration_since(last), |_, _| {});
        last = now;
        let advanced = Instant::now();
        let picture = game.draw(size.0, size.1);
        let pictured = Instant::now();
        renderer.draw3(
            &mut target,
            &picture.scene,
            &picture.scene.camera,
            picture.view,
            &picture.display,
            &picture.overlay,
        )?;
        frames.push(Frame {
            at_s: now.duration_since(start).as_secs_f64(),
            total_ms: now.elapsed().as_secs_f64() * 1000.0,
            advance_ms: advanced.duration_since(now).as_secs_f64() * 1000.0,
            scene_ms: pictured.duration_since(advanced).as_secs_f64() * 1000.0,
            cost: target.cost(),
        });
    }
    let milliseconds: Vec<f64> = frames.iter().map(|frame| frame.total_ms).collect();
    let mut text = report(renderer.info(), target.size(), &milliseconds);
    let _ = writeln!(text, "load_ms: {load_ms:.3}");
    let mut mismatch = false;
    if let Some(saved) = &saved {
        let (line, differs) = followed(saved, &game.stage().summary());
        text.push_str(&line);
        mismatch = differs;
    }
    text.push_str(&breakdown(&frames));
    Ok(Measured {
        text,
        mismatch,
        too_slow: too_slow(&milliseconds, options.limit),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toy::Toy;

    #[test]
    fn the_breakdown_names_the_window_waits() {
        let frame = Frame {
            total_ms: 20.0,
            cost: FrameCost {
                acquire_ms: 11.0,
                present_ms: 3.0,
                uploaded_kb: 7,
                ..FrameCost::default()
            },
            ..Frame::default()
        };
        let text = breakdown(&[frame]);
        assert!(text.contains("acquire 11.000 present 3.000"), "{text}");
        assert!(text.contains("uploaded_kb: median 7 p99 7 max 7"), "{text}");
    }

    #[test]
    fn a_recording_is_measured_to_its_end_and_a_changed_one_is_named() {
        let folder = std::env::temp_dir().join(format!("tickora-measure-{}", std::process::id()));
        let path = folder.join("1.tkil");
        let mut played: Toy = starts::open(7, &Options::default()).unwrap();
        for _ in 0..20 {
            played.stage.step([]);
        }
        let saved = played.stage.summary();
        let options = Options {
            replay: Some(path.clone()),
            size: Some((64, 64)),
            ..Options::default()
        };
        let measured = |saved: &Summary| {
            session::save(&path, played.stage.log(), saved).unwrap();
            headless::<Toy>(&options, 60.0, AdapterChoice::from_env().unwrap()).unwrap()
        };
        let same = measured(&saved);
        assert!(!same.mismatch, "{}", same.text);
        assert!(
            same.text
                .contains("replayed_ticks: 20 of 20\nreplay_hashes: match\n")
        );
        let changed = measured(&Summary {
            state_hash: 1,
            ..saved
        });
        assert!(changed.mismatch, "{}", changed.text);
        assert!(changed.text.contains("replay_hashes: MISMATCH"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn only_a_slowest_part_above_the_limit_is_too_slow() {
        let mut times = vec![10.0; 99];
        times.push(500.0);
        assert_eq!(too_slow(&times, Some(10.0)), None);
        times.push(500.0);
        assert_eq!(too_slow(&times, None), None);
        let told = too_slow(&times, Some(33.3)).unwrap();
        assert!(told.contains("take 500.000 ms"), "{told}");
        assert!(told.contains("limit of 33.3 ms"), "{told}");
        assert_eq!(too_slow(&[], Some(1.0)), None);
    }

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
