use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

use crate::device::Output;
use crate::sound::Sound;

#[derive(Debug, Default)]
struct Tally {
    blocks: AtomicU64,
    silent_blocks: AtomicU64,
    smallest_block: AtomicU64,
    largest_block: AtomicU64,
    let_through: AtomicU64,
    longest_wait_us: AtomicU64,
    longest_work_us: AtomicU64,
    loudest: AtomicU32,
    largest_step: AtomicU32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Told {
    pub blocks: u64,
    pub silent_blocks: u64,
    pub smallest_block: u64,
    pub largest_block: u64,
    pub let_through: u64,
    pub longest_wait_us: u64,
    pub longest_work_us: u64,
    pub loudest: f32,
    pub largest_step: f32,
}

#[derive(Debug, Default)]
pub(crate) struct Ear {
    tally: Arc<Tally>,
    began: Option<Instant>,
    previous: [f32; 2],
    frames: u64,
    loudest: f32,
    largest_step: f32,
}

fn microseconds(since: Instant, now: Instant) -> u64 {
    now.saturating_duration_since(since).as_micros() as u64
}

fn raise(kept: &AtomicU32, value: f32) {
    let highest = f32::from_bits(kept.load(Ordering::Relaxed)).max(value);
    kept.store(highest.to_bits(), Ordering::Relaxed);
}

impl Ear {
    pub(crate) fn begin(&mut self) {
        let now = Instant::now();
        if let Some(before) = self.began.replace(now) {
            let waited = microseconds(before, now);
            self.tally
                .longest_wait_us
                .fetch_max(waited, Ordering::Relaxed);
        }
        self.frames = 0;
        self.loudest = 0.0;
        self.largest_step = 0.0;
    }

    pub(crate) fn keep(&mut self, frame: [f32; 2]) -> [f32; 2] {
        for (sample, before) in frame.into_iter().zip(self.previous) {
            self.loudest = self.loudest.max(sample.abs());
            self.largest_step = self.largest_step.max((sample - before).abs());
        }
        self.previous = frame;
        self.frames += 1;
        [0.0; 2]
    }

    pub(crate) fn end(&mut self, let_through: usize) {
        let tally = &*self.tally;
        let order = Ordering::Relaxed;
        if tally.blocks.fetch_add(1, order) == 0 {
            tally.smallest_block.store(self.frames, order);
        }
        tally.smallest_block.fetch_min(self.frames, order);
        tally.largest_block.fetch_max(self.frames, order);
        tally.let_through.fetch_add(let_through as u64, order);
        let is_silent = self.loudest == 0.0;
        tally.silent_blocks.fetch_add(u64::from(is_silent), order);
        raise(&tally.loudest, self.loudest);
        raise(&tally.largest_step, self.largest_step);
        if let Some(began) = self.began {
            let worked = microseconds(began, Instant::now());
            tally.longest_work_us.fetch_max(worked, order);
        }
    }
}

pub struct Unheard<S> {
    output: Output<S>,
    tally: Arc<Tally>,
}

impl<S> Unheard<S> {
    pub fn open(fresh: fn() -> Option<Sound<S>>) -> Result<Self, String> {
        let ear = Ear::default();
        let tally = Arc::clone(&ear.tally);
        let sound = fresh().ok_or("there is no sound")?;
        let output = Output::open(sound, fresh, Some(ear))?;
        Ok(Unheard { output, tally })
    }

    pub fn tick(&mut self, sim: &S, restarted: bool) {
        self.output.tick(sim, restarted);
    }

    pub fn pause(&mut self) {
        self.output.pause();
    }

    pub fn device(&self) -> &str {
        self.output.device()
    }

    pub fn rate(&self) -> u32 {
        self.output.rate()
    }

    pub fn waiting(&self) -> usize {
        self.output.waiting()
    }

    pub fn underruns(&self) -> u64 {
        self.output.underruns()
    }

    pub fn dropped(&self) -> u64 {
        self.output.dropped()
    }

    pub fn told(&self) -> Told {
        let Tally {
            blocks,
            silent_blocks,
            smallest_block,
            largest_block,
            let_through,
            longest_wait_us,
            longest_work_us,
            loudest,
            largest_step,
        } = &*self.tally;
        let count = |kept: &AtomicU64| kept.load(Ordering::Relaxed);
        let level = |kept: &AtomicU32| f32::from_bits(kept.load(Ordering::Relaxed));
        Told {
            blocks: count(blocks),
            silent_blocks: count(silent_blocks),
            smallest_block: count(smallest_block),
            largest_block: count(largest_block),
            let_through: count(let_through),
            longest_wait_us: count(longest_wait_us),
            longest_work_us: count(longest_work_us),
            loudest: level(loudest),
            largest_step: level(largest_step),
        }
    }
}
