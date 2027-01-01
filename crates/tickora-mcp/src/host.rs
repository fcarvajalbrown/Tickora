use std::io::Write;

use serde_json::Value;
use tickora_audio::{Block, Capture, Levels, Mixer, wav};
use tickora_core::debugging::{Values, Watched};
use tickora_core::ecs::World;
use tickora_core::input::{InputCodec, InputLog};
use tickora_core::save::Save;
use tickora_core::sim::{Loaded, Opened, Origin, Runner, Sim};
use tickora_play::minds::Watcher;
use tickora_render::{PixelRect, Scene, Scene3, ViewMode, Viewport};

use crate::demo::BACKGROUND;
use crate::scenario::Batch;

pub(crate) fn only_one_start(start: &str) -> String {
    format!("start {start:?} is unknown: this host has only one start")
}

pub trait Host {
    fn input_schema(&self) -> Value;

    fn reset(&mut self, seed: u64);

    fn start_at(&mut self, start: &str) -> Result<(), String> {
        Err(only_one_start(start))
    }

    fn start(&self) -> Option<&str> {
        None
    }

    fn start_of_unmarked_logs(&self) -> Option<&str> {
        None
    }

    fn step(&mut self, inputs: &[Value]) -> Result<(), String>;

    fn save(&self, _game: &str) -> Result<Save, String> {
        Err("this host has no saved games".to_string())
    }

    fn load(&mut self, _save: &Save) -> Result<Loaded, String> {
        Err("this host has no saved games".to_string())
    }

    fn began_at(&self) -> u64 {
        0
    }

    fn seed(&self) -> u64;

    fn tick(&self) -> u64;

    fn state_hash(&self) -> u64;

    fn replay_hash(&self) -> u64;

    fn world(&self) -> &World;

    fn default_viewport(&self) -> Viewport {
        Viewport::Top
    }

    fn scene(&self, _view_mode: ViewMode) -> Scene {
        Scene {
            background: BACKGROUND,
            grid: None,
            quads: Vec::new(),
        }
    }

    fn scene3(&self) -> Scene3;

    fn watched(&self) -> Option<Watcher> {
        None
    }

    fn be_debugged(&mut self, _by: &Watched) {}

    fn script(&self, _file: &str) -> Option<String> {
        None
    }

    fn values(&self, _object: Option<&str>) -> Option<Values> {
        None
    }

    fn overlay(&self, _size: (u32, u32)) -> Vec<PixelRect> {
        Vec::new()
    }

    fn asset_faults(&self) -> Vec<String> {
        Vec::new()
    }

    fn asset_notes(&self) -> Vec<String> {
        Vec::new()
    }

    fn audio(&self) -> &Capture;

    fn input_log(&self) -> Vec<u8>;

    fn read_log(&self, bytes: &[u8]) -> Result<Vec<Batch>, String>;

    fn replay_mixed(
        &self,
        levels: Levels,
        to: u64,
        sink: &mut dyn FnMut(u64, &Block, &Mixer) -> Result<(), String>,
    ) -> Result<(), String>;

    fn replay_audio(
        &self,
        to: u64,
        sink: &mut dyn FnMut(u64, &Block, &Mixer) -> Result<(), String>,
    ) -> Result<(), String> {
        self.replay_mixed(Levels::FULL, to, sink)
    }
}

pub fn saved<S: Sim<Input: InputCodec>>(
    runner: &Runner<S>,
    log: &InputLog<S::Input>,
    origin: Origin<'_>,
) -> Result<Save, String> {
    runner.save(origin, log).map_err(|error| error.to_string())
}

pub fn first_tick<S: Sim<Input: InputCodec>>(
    sim: S,
    seed: u64,
    loaded: Option<&Save>,
) -> Result<Runner<S>, String> {
    match loaded {
        None => Ok(Runner::new(sim, seed)),
        Some(save) => Runner::open(sim, save)
            .map(|Opened { runner, .. }| runner)
            .map_err(|error| error.to_string()),
    }
}

pub fn batches<I: InputCodec>(
    bytes: &[u8],
    to_json: impl Fn(&I) -> Value,
) -> Result<Vec<Batch>, String> {
    let log = InputLog::<I>::from_bytes(bytes).map_err(|e| e.to_string())?;
    let mut batches: Vec<Batch> = Vec::new();
    for event in log.events() {
        let input = to_json(&event.input);
        match batches.last_mut() {
            Some(batch) if batch.at == event.tick => batch.inputs.push(input),
            _ => batches.push(Batch {
                at: event.tick,
                inputs: vec![input],
            }),
        }
    }
    Ok(batches)
}

pub fn write_wav<H: Host + ?Sized>(
    host: &H,
    from: u64,
    to: u64,
    out: &mut dyn Write,
) -> Result<(), String> {
    write_wav_at(host, Levels::FULL, from, to, out)
}

pub fn write_wav_at<H: Host + ?Sized>(
    host: &H,
    levels: Levels,
    from: u64,
    to: u64,
    out: &mut dyn Write,
) -> Result<(), String> {
    let format = host.audio().format();
    host.audio().range(from, to)?;
    let frames = (to - from) * u64::from(format.samples_per_tick());
    out.write_all(&wav::header(format.sample_rate(), frames)?)
        .map_err(|e| e.to_string())?;
    host.replay_mixed(levels, to, &mut |tick, block, _| {
        if tick < from {
            return Ok(());
        }
        wav::write_frames(out, &block.frames).map_err(|e| e.to_string())
    })
}
