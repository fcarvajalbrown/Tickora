use std::sync::Arc;

use tickora_audio::music::{LONGEST_WAIT_MS, MOODS};
use tickora_audio::wav::Recording;
use tickora_audio::{ChangeOn, Layer, Score, ScoreDef};
use tickora_core::fx::Fx;

use crate::error::AssetError;
use crate::json::Node;
use crate::path::AssetPath;

pub const MUSIC_FILE_ENDING: &str = ".music.json";
pub const MUSIC_FOLDER: &str = "music";
const FORMAT: &str = "tickora-music";
const MOST_PERCENT: f64 = 200.0;
const MEMBERS: [&str; 10] = [
    "format",
    "beats_per_minute",
    "beats_per_bar",
    "change_on",
    "points",
    "rises_after",
    "rise",
    "falls_after",
    "fall",
    "layers",
];
const LAYER_MEMBERS: [&str; 4] = ["sound", "calm", "searched", "hunted"];
const MOOD_NAMES: [&str; MOODS] = ["calm", "searched", "hunted"];

fn knows_only(node: &Node, members: &[&str]) -> Result<(), AssetError> {
    match node.fields()?.iter().find(|it| !members.contains(&it.0)) {
        Some((name, _)) => Err(node.error(format!(
            "has an unknown {name:?}; it may have {}",
            members.join(", ")
        ))),
        None => Ok(()),
    }
}

fn number(node: &Node, least: f64, most: f64) -> Result<Fx, AssetError> {
    let value = node.number()?;
    if !(least..=most).contains(&value) {
        return Err(node.error(format!("should be from {least} to {most}, found {value}")));
    }
    Ok(Fx::from_ratio((value * 10_000.0).round() as i64, 10_000))
}

fn milliseconds(root: &Node, name: &str, usual: u32) -> Result<u32, AssetError> {
    let Some(node) = root.get(name) else {
        return Ok(usual);
    };
    let most = f64::from(LONGEST_WAIT_MS) / 1000.0;
    let seconds = number(&node, 0.0, most)?;
    Ok((seconds.to_f64() * 1000.0).round() as u32)
}

fn change_on(root: &Node) -> Result<ChangeOn, AssetError> {
    let points = root.get("points");
    let Some(node) = root.get("change_on") else {
        return match points {
            Some(points) => Err(points.error("is only read with \"change_on\": \"points\"")),
            None => Ok(ChangeOn::Beat),
        };
    };
    match (node.text()?, points) {
        ("beat", None) => Ok(ChangeOn::Beat),
        ("bar", None) => Ok(ChangeOn::Bar),
        ("points", Some(points)) => {
            let seconds = points.items()?;
            let seconds = seconds.iter().map(|it| number(it, 0.0, 86_400.0));
            Ok(ChangeOn::Points(seconds.collect::<Result<_, _>>()?))
        }
        ("points", None) => Err(root.error("changes on points and has no \"points\"")),
        ("beat" | "bar", Some(points)) => {
            Err(points.error("is only read with \"change_on\": \"points\""))
        }
        (other, _) => Err(node.error(format!("should be beat, bar or points, found {other:?}"))),
    }
}

fn layer(
    node: &Node,
    sound: &dyn Fn(&AssetPath) -> Option<Recording>,
) -> Result<Layer, AssetError> {
    knows_only(node, &LAYER_MEMBERS)?;
    let named = node.need("sound")?;
    let path = AssetPath::new(named.text()?).map_err(|reason| named.error(reason))?;
    let recording = sound(&path)
        .ok_or_else(|| named.error(format!("names {path}, which is not a sound in audio/")))?;
    let mut volumes = [Fx::ZERO; MOODS];
    for (volume, mood) in volumes.iter_mut().zip(MOOD_NAMES) {
        if let Some(node) = node.get(mood) {
            *volume = number(&node, 0.0, MOST_PERCENT)? / Fx::from_int(100);
        }
    }
    Ok(Layer {
        right: recording
            .right
            .unwrap_or_else(|| Arc::clone(&recording.samples)),
        left: recording.samples,
        rate: recording.rate,
        volumes,
    })
}

pub(crate) fn score(
    root: &Node,
    sound: &dyn Fn(&AssetPath) -> Option<Recording>,
) -> Result<Score, AssetError> {
    knows_only(root, &MEMBERS)?;
    let format = root.need("format")?;
    if format.text()? != FORMAT {
        return Err(format.error(format!("should be {FORMAT:?}")));
    }
    let usual = ScoreDef::default();
    let layers = root.need("layers")?.items()?;
    let layers = layers.iter().map(|it| layer(it, sound));
    let def = ScoreDef {
        beats_per_minute: match root.get("beats_per_minute") {
            Some(node) => number(&node, 20.0, 400.0)?,
            None => usual.beats_per_minute,
        },
        beats_per_bar: match root.get("beats_per_bar") {
            Some(node) => u32::try_from(node.count()?).unwrap_or(u32::MAX),
            None => usual.beats_per_bar,
        },
        change_on: change_on(root)?,
        rises_after_ms: milliseconds(root, "rises_after", usual.rises_after_ms)?,
        rise_ms: milliseconds(root, "rise", usual.rise_ms)?,
        falls_after_ms: milliseconds(root, "falls_after", usual.falls_after_ms)?,
        fall_ms: milliseconds(root, "fall", usual.fall_ms)?,
        layers: layers.collect::<Result<_, _>>()?,
    };
    Score::new(def).map_err(|reason| root.error(reason))
}
