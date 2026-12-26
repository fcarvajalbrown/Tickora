use std::collections::VecDeque;

use tickora_audio::format::FULL_SCALE;
use tickora_audio::{Block, Mixer, Source};

pub const TARGET_MILLISECONDS: u32 = 50;
pub const LIMIT_MILLISECONDS: u32 = 80;
pub const FADE_MILLISECONDS: u32 = 5;
pub const TRIM_ONE: i64 = 10_000;
pub const MOST_TRIM: i64 = 50;
const TRIM_PER_TARGET_OFF: i64 = 100;

pub struct Sound<S> {
    pub mixer: Mixer,
    pub render: fn(&mut Mixer, &S) -> Block,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Mute {
    since: Option<f32>,
}

impl Mute {
    pub(crate) fn new(muted: bool, gain: f32) -> Self {
        Mute {
            since: muted.then_some(gain),
        }
    }

    pub(crate) fn gain(&mut self, wanted: f32) -> f32 {
        if self.since == Some(wanted) {
            return 0.0;
        }
        self.since = None;
        wanted
    }
}

#[derive(Debug)]
pub struct Resampler {
    from: u64,
    to: u64,
    phase: u64,
    trim: i64,
    previous: [f32; 2],
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        Resampler {
            from: u64::from(from.max(1)),
            to: u64::from(to.max(1)),
            phase: 0,
            trim: 0,
            previous: [0.0; 2],
        }
    }

    pub fn set_trim(&mut self, trim: i64) {
        self.trim = trim.clamp(-MOST_TRIM, MOST_TRIM);
    }

    pub fn push(&mut self, input: impl IntoIterator<Item = [f32; 2]>) -> Vec<[f32; 2]> {
        let mut output = Vec::new();
        let step = self.from * (TRIM_ONE + self.trim) as u64;
        let period = self.to * TRIM_ONE as u64;
        for next in input {
            while self.phase < period {
                let fraction = (self.phase as f64 / period as f64) as f32;
                output.push([0, 1].map(|channel| {
                    self.previous[channel] + (next[channel] - self.previous[channel]) * fraction
                }));
                self.phase += step;
            }
            self.phase -= period;
            self.previous = next;
        }
        output
    }
}

#[derive(Debug)]
pub struct Ring {
    frames: VecDeque<[f32; 2]>,
    target: usize,
    limit: usize,
    fade: usize,
    level: usize,
    playing: bool,
    paused: bool,
    underruns: u64,
    dropped: u64,
}

pub fn trim_towards(target: usize, frames: usize) -> i64 {
    let off = frames as i64 - target as i64;
    (off * TRIM_PER_TARGET_OFF / target.max(1) as i64).clamp(-MOST_TRIM, MOST_TRIM)
}

impl Ring {
    pub fn with_room(rate: u32, frames: usize) -> Self {
        Ring {
            frames: VecDeque::with_capacity(frames),
            ..Ring::new(rate)
        }
    }

    pub fn target(&self) -> usize {
        self.target
    }

    pub fn room(&self) -> usize {
        self.frames.capacity()
    }

    pub fn new(rate: u32) -> Self {
        let frames =
            |milliseconds: u32| (u64::from(rate) * u64::from(milliseconds) / 1000) as usize;
        Ring {
            frames: VecDeque::new(),
            target: frames(TARGET_MILLISECONDS),
            limit: frames(LIMIT_MILLISECONDS),
            fade: frames(FADE_MILLISECONDS).max(1),
            level: 0,
            playing: false,
            paused: false,
            underruns: 0,
            dropped: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn underruns(&self) -> u64 {
        self.underruns
    }

    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    pub fn trim(&self) -> i64 {
        trim_towards(self.target, self.frames.len())
    }

    pub fn push(&mut self, frames: &[[f32; 2]]) {
        self.paused = false;
        self.frames.extend(frames);
        let excess = self.frames.len().saturating_sub(self.limit);
        if excess == 0 {
            return;
        }
        let across = self.fade.min(excess).min(self.frames.len() - excess);
        for index in 0..across {
            let old = self.frames[index];
            let new = &mut self.frames[excess + index];
            let along = (index + 1) as f32 / (across + 1) as f32;
            *new = [0, 1].map(|channel| old[channel] + (new[channel] - old[channel]) * along);
        }
        self.frames.drain(..excess);
        self.dropped += excess as u64;
    }

    fn fade_out(&mut self) {
        self.frames.truncate(self.fade);
        let count = self.frames.len();
        for (index, frame) in self.frames.iter_mut().enumerate() {
            let left = (count - index - 1) as f32 / count as f32;
            *frame = frame.map(|sample| sample * left);
        }
    }

    pub fn pause(&mut self) {
        if !self.paused {
            self.fade_out();
            self.paused = true;
        }
    }

    pub fn cut(&mut self) {
        self.fade_out();
        self.frames.resize(self.target * 2 / 3, [0.0; 2]);
    }

    pub fn pop(&mut self) -> [f32; 2] {
        self.playing |= self.frames.len() >= self.target;
        if !self.playing {
            return [0.0; 2];
        }
        let wanted = self.frames.len().min(self.fade);
        self.level = if wanted > self.level {
            self.level + 1
        } else {
            wanted
        };
        let gain = self.level as f32 / self.fade as f32;
        let frame = self.frames.pop_front().unwrap_or_default();
        if self.frames.is_empty() {
            self.playing = false;
            self.level = 0;
            if !self.paused {
                self.underruns += 1;
            }
        }
        frame.map(|sample| sample * gain)
    }
}

pub fn played_at(source: &Source, rate: u32) -> Option<Vec<[f32; 2]>> {
    let (samples, own_rate) = source.pcm(0)?;
    let [left, right] = source.sides(0)?;
    let step = f64::from(own_rate) / f64::from(rate.max(1));
    let count = (samples.len() as f64 / step).ceil() as usize;
    let at = |side: &[i32], place: f64| {
        let before = place as usize;
        let sample = |at: usize| side.get(at).copied().unwrap_or(0) as f64;
        let share = place - before as f64;
        let mixed = sample(before) * (1.0 - share) + sample(before + 1) * share;
        (mixed / f64::from(FULL_SCALE)) as f32
    };
    let frames = (0..count).map(|frame| {
        let place = frame as f64 * step;
        [at(left, place), at(right, place)]
    });
    Some(frames.collect())
}

pub fn spread(frame: [f32; 2], channel: usize, channels: usize) -> f32 {
    match (channels, channel) {
        (1, _) => (frame[0] + frame[1]) / 2.0,
        (_, 0 | 1) => frame[channel],
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(count: u32) -> impl Iterator<Item = [f32; 2]> {
        (0..count).map(|n| [n as f32, -(n as f32)])
    }

    fn drain(ring: &mut Ring, count: usize) -> Vec<f32> {
        (0..count).map(|_| ring.pop()[0]).collect()
    }

    fn largest_step(samples: &[f32]) -> f32 {
        samples
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn a_recording_is_as_long_and_as_loud_at_another_rate() {
        let samples: Vec<i32> = vec![FULL_SCALE / 2; 100];
        let source = Source::Pcm {
            samples: samples.into(),
            rate: 24_000,
        };
        let frames = played_at(&source, 48_000).unwrap();
        assert_eq!(frames.len(), 200);
        assert!(frames[..198].iter().all(|frame| *frame == [0.5, 0.5]));
        assert_eq!(played_at(&Source::Noise, 48_000), None);
    }

    #[test]
    fn muted_stays_silent_until_the_volume_changes() {
        let mut mute = Mute::new(true, 0.8);
        assert_eq!([0.8, 0.8].map(|gain| mute.gain(gain)), [0.0; 2]);
        assert_eq!([0.9, 0.8].map(|gain| mute.gain(gain)), [0.9, 0.8]);
        assert_eq!(Mute::new(false, 0.8).gain(0.8), 0.8);
    }

    #[test]
    fn a_game_that_mutes_itself_is_heard_once_it_raises_its_volume() {
        let mut mute = Mute::new(true, 0.0);
        assert_eq!([0.0, 0.1].map(|gain| mute.gain(gain)), [0.0, 0.1]);
    }

    #[test]
    fn equal_rates_delay_by_one_frame() {
        let out = Resampler::new(48_000, 48_000).push(ramp(4));
        assert_eq!(out, [[0.0, 0.0], [0.0, 0.0], [1.0, -1.0], [2.0, -2.0]]);
    }

    #[test]
    fn the_output_count_follows_the_rates_across_blocks() {
        let mut resampler = Resampler::new(48_000, 44_100);
        let total: usize = (0..60).map(|_| resampler.push(ramp(800)).len()).sum();
        assert_eq!(total, 44_100);
    }

    #[test]
    fn doubling_interpolates_halfway() {
        let out = Resampler::new(1, 2).push([[2.0, 4.0], [4.0, 8.0]]);
        assert_eq!(out, [[0.0, 0.0], [1.0, 2.0], [2.0, 4.0], [3.0, 6.0]]);
    }

    #[test]
    fn trimming_the_rate_makes_slightly_fewer_or_more_frames() {
        let count = |trim: i64| {
            let mut resampler = Resampler::new(48_000, 48_000);
            resampler.set_trim(trim);
            (0..600)
                .map(|_| resampler.push(ramp(800)).len())
                .sum::<usize>()
        };
        assert_eq!(count(0), 480_000);
        assert!((477_600..477_700).contains(&count(50)), "{}", count(50));
        assert!((482_400..482_500).contains(&count(-50)), "{}", count(-50));
        assert_eq!(count(5_000), count(MOST_TRIM));
    }

    #[test]
    fn the_trim_pulls_the_ring_back_towards_its_target() {
        let mut ring = Ring::new(1_000);
        ring.push(&[[1.0; 2]; 50]);
        assert_eq!(ring.trim(), 0);
        ring.push(&[[1.0; 2]; 10]);
        assert_eq!(ring.trim(), 20);
        ring.push(&[[1.0; 2]; 100]);
        assert_eq!(ring.trim(), MOST_TRIM);
        ring.pause();
        assert_eq!(ring.trim(), -MOST_TRIM);
    }

    #[test]
    fn the_ring_waits_for_its_target_and_fades_in_and_out_around_an_underrun() {
        let mut ring = Ring::new(1_000);
        ring.push(&[[1.0; 2]; 49]);
        assert_eq!(ring.pop(), [0.0; 2]);
        ring.push(&[[1.0; 2]; 1]);
        let heard = drain(&mut ring, 60);
        assert_eq!(heard[..6], [0.2, 0.4, 0.6, 0.8, 1.0, 1.0]);
        assert_eq!(heard[45..51], [1.0, 0.8, 0.6, 0.4, 0.2, 0.0]);
        assert!(largest_step(&heard) <= 0.2 + 1e-6);
        assert_eq!(ring.underruns(), 1);
        ring.push(&[[1.0; 2]; 10]);
        assert_eq!(ring.pop(), [0.0; 2]);
    }

    #[test]
    fn an_overflow_is_bounded_counted_and_joined_without_a_jump() {
        let mut ring = Ring::new(1_000);
        let frames: Vec<[f32; 2]> = (0..120).map(|n| [n as f32 / 100.0; 2]).collect();
        ring.push(&frames[..60]);
        let mut heard = drain(&mut ring, 10);
        ring.push(&frames[60..]);
        assert_eq!(ring.len(), 80);
        assert_eq!(ring.dropped(), 30);
        heard.extend(drain(&mut ring, 20));
        assert!(largest_step(&heard) < 0.08, "{heard:?}");
    }

    #[test]
    fn a_pause_fades_the_little_it_keeps_and_is_not_an_underrun() {
        let mut ring = Ring::new(1_000);
        ring.push(&[[1.0; 2]; 60]);
        drain(&mut ring, 10);
        ring.pause();
        ring.pause();
        assert_eq!(ring.len(), 5);
        let mut heard = vec![1.0];
        heard.extend(drain(&mut ring, 8));
        assert!(largest_step(&heard) <= 0.5, "{heard:?}");
        assert_eq!(heard.last(), Some(&0.0));
        assert_eq!(ring.underruns(), 0);
        ring.push(&[[1.0; 2]; 60]);
        assert_eq!(ring.pop(), [0.2; 2]);
    }

    #[test]
    fn a_cut_fades_the_old_run_into_silence_before_the_new_one() {
        let mut ring = Ring::new(1_000);
        ring.push(&[[1.0; 2]; 60]);
        drain(&mut ring, 10);
        ring.cut();
        assert_eq!(ring.len(), 33);
        let mut heard = vec![1.0];
        heard.extend(drain(&mut ring, 8));
        assert!(largest_step(&heard) <= 0.21, "{heard:?}");
        assert_eq!(heard.last(), Some(&0.0));
    }

    #[test]
    fn channels_are_mixed_down_or_padded() {
        assert_eq!(spread([1.0, 0.0], 0, 1), 0.5);
        assert_eq!(spread([1.0, -1.0], 1, 2), -1.0);
        assert_eq!(spread([1.0, 1.0], 4, 6), 0.0);
    }
}
