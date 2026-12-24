use std::ops::Range;

use super::cost::FrameCost;
use super::stream::Stream;

pub(super) const BLOCK_BYTES: u64 = 64 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Place {
    pub block: usize,
    pub range: Range<u64>,
}

pub(super) struct Blocks {
    label: &'static str,
    least: u64,
    most: u64,
    streams: Vec<Stream>,
    used: usize,
}

impl Blocks {
    pub(super) fn new(label: &'static str, least: u64, most: u64) -> Self {
        Blocks {
            label,
            least,
            most,
            streams: Vec::new(),
            used: 0,
        }
    }

    pub(super) fn clear(&mut self) {
        for stream in &mut self.streams {
            stream.bytes.clear();
        }
        self.used = 0;
    }

    pub(super) fn push(&mut self, bytes: &[u8]) -> Place {
        let [place, _] = self.push_together([bytes, &[]]);
        place
    }

    pub(super) fn push_together(&mut self, parts: [&[u8]; 2]) -> [Place; 2] {
        let size: u64 = parts.iter().map(|part| part.len() as u64).sum();
        let filled = self.streams[..self.used]
            .last()
            .map(|stream| stream.bytes.len() as u64);
        if filled.is_none_or(|filled| filled > 0 && filled + size > self.most) {
            if self.used == self.streams.len() {
                self.streams.push(Stream::vertices(self.label, self.least));
            }
            self.used += 1;
        }
        let block = self.used - 1;
        parts.map(|part| Place {
            block,
            range: self.streams[block].push(part),
        })
    }

    pub(super) fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cost: &mut FrameCost,
    ) -> Vec<wgpu::Buffer> {
        let whole: Vec<Place> = self.streams[..self.used]
            .iter()
            .enumerate()
            .map(|(block, stream)| Place {
                block,
                range: 0..stream.bytes.len() as u64,
            })
            .collect();
        self.upload_parts(device, queue, &whole, cost);
        self.filled().map(|(buffer, _)| buffer).collect()
    }

    pub(super) fn upload_parts(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        parts: &[Place],
        cost: &mut FrameCost,
    ) {
        self.streams.truncate(self.used.max(1));
        for (block, stream) in self.streams.iter_mut().enumerate() {
            let here: Vec<Range<u64>> = parts
                .iter()
                .filter(|part| part.block == block)
                .map(|part| part.range.clone())
                .collect();
            stream.upload_parts(device, queue, &here, cost);
        }
    }

    pub(super) fn filled(&self) -> impl Iterator<Item = (wgpu::Buffer, u64)> {
        self.streams[..self.used]
            .iter()
            .filter_map(|stream| Some((stream.buffer()?, stream.bytes.len() as u64)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_block_is_followed_by_another_and_parts_that_belong_together_stay_together() {
        let mut blocks = Blocks::new("test", 1, 10);
        let place = |block, range| Place { block, range };
        assert_eq!(blocks.push(&[1; 6]), place(0, 0..6));
        assert_eq!(
            blocks.push_together([&[2; 3], &[3; 2]]),
            [place(1, 0..3), place(1, 3..5)]
        );
        assert_eq!(blocks.push(&[4; 5]), place(1, 5..10));
        assert_eq!(blocks.push(&[5; 25]), place(2, 0..25));
        assert_eq!(blocks.push(&[6; 1]), place(3, 0..1));
        blocks.clear();
        assert_eq!(blocks.push(&[7; 4]), place(0, 0..4));
    }
}
