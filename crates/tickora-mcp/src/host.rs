use std::io::Write;

use serde_json::Value;
use tickora_audio::{Block, Capture, Mixer, wav};
use tickora_core::ecs::World;
use tickora_core::input::{InputCodec, InputLog};
use tickora_render::{Scene, Scene3, ViewMode, Viewport};

use crate::demo::BACKGROUND;
use crate::scenario::Batch;

pub trait Host {
    fn input_schema(&self) -> Value;

    fn reset(&mut self, seed: u64);

    fn start_at(&mut self, start: &str) -> Result<(), String> {
        Err(format!(
            "start {start:?} is unknown: this host has only one start"
        ))
    }

    fn start(&self) -> Option<&str> {
        None
    }

    fn start_of_unmarked_logs(&self) -> Option<&str> {
        None
    }

    fn step(&mut self, inputs: &[Value]) -> Result<(), String>;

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

    fn asset_faults(&self) -> Vec<String> {
        Vec::new()
    }

    fn asset_notes(&self) -> Vec<String> {
        Vec::new()
    }

    fn audio(&self) -> &Capture;

    fn input_log(&self) -> Vec<u8>;

    fn read_log(&self, bytes: &[u8]) -> Result<Vec<Batch>, String>;

    fn replay_audio(
        &self,
        to: u64,
        sink: &mut dyn FnMut(u64, &Block, &Mixer) -> Result<(), String>,
    ) -> Result<(), String>;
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
    let format = host.audio().format();
    host.audio().range(from, to)?;
    let frames = (to - from) * u64::from(format.samples_per_tick());
    out.write_all(&wav::header(format.sample_rate(), frames)?)
        .map_err(|e| e.to_string())?;
    host.replay_audio(to, &mut |tick, block, _| {
        if tick < from {
            return Ok(());
        }
        wav::write_frames(out, &block.frames).map_err(|e| e.to_string())
    })
}
