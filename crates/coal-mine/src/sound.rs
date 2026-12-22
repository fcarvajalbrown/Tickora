use std::collections::VecDeque;

pub const TARGET_MILLISECONDS: u32 = 50;
pub const LIMIT_MILLISECONDS: u32 = 80;

#[derive(Debug)]
pub struct Resampler {
    from: u64,
    to: u64,
    phase: u64,
    previous: [f32; 2],
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        Resampler {
            from: u64::from(from.max(1)),
            to: u64::from(to.max(1)),
            phase: 0,
            previous: [0.0; 2],
        }
    }

    pub fn push(&mut self, input: impl IntoIterator<Item = [f32; 2]>) -> Vec<[f32; 2]> {
        let mut output = Vec::new();
        for next in input {
            while self.phase < self.to {
                let fraction = self.phase as f32 / self.to as f32;
                output.push([0, 1].map(|channel| {
                    self.previous[channel] + (next[channel] - self.previous[channel]) * fraction
                }));
                self.phase += self.from;
            }
            self.phase -= self.to;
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
    playing: bool,
}

impl Ring {
    pub fn new(rate: u32) -> Self {
        let frames =
            |milliseconds: u32| (u64::from(rate) * u64::from(milliseconds) / 1000) as usize;
        Ring {
            frames: VecDeque::new(),
            target: frames(TARGET_MILLISECONDS),
            limit: frames(LIMIT_MILLISECONDS),
            playing: false,
        }
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn push(&mut self, frames: &[[f32; 2]]) {
        self.frames.extend(frames);
        let excess = self.frames.len().saturating_sub(self.limit);
        self.frames.drain(..excess);
    }

    pub fn pop(&mut self) -> [f32; 2] {
        self.playing |= self.frames.len() >= self.target;
        if !self.playing {
            return [0.0; 2];
        }
        self.frames.pop_front().unwrap_or_else(|| {
            self.playing = false;
            [0.0; 2]
        })
    }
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
    fn the_ring_waits_for_its_target_is_bounded_and_plays_silence_when_empty() {
        let mut ring = Ring::new(1_000);
        ring.push(&[[1.0; 2]; 49]);
        assert_eq!(ring.pop(), [0.0; 2]);
        ring.push(&[[1.0; 2]; 1]);
        assert_eq!(ring.pop(), [1.0; 2]);
        ring.push(&[[1.0; 2]; 500]);
        assert_eq!(ring.len(), 80);
        for _ in 0..80 {
            assert_eq!(ring.pop(), [1.0; 2]);
        }
        assert_eq!(ring.pop(), [0.0; 2]);
        ring.push(&[[1.0; 2]; 10]);
        assert_eq!(ring.pop(), [0.0; 2]);
    }

    #[test]
    fn channels_are_mixed_down_or_padded() {
        assert_eq!(spread([1.0, 0.0], 0, 1), 0.5);
        assert_eq!(spread([1.0, -1.0], 1, 2), -1.0);
        assert_eq!(spread([1.0, 1.0], 4, 6), 0.0);
    }
}
