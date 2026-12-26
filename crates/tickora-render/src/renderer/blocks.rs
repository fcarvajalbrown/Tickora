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
        let size = bytes.len() as u64;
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
        Place {
            block,
            range: self.streams[block].push(bytes),
        }
    }

    pub(super) fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cost: &mut FrameCost,
    ) -> Vec<wgpu::Buffer> {
        self.streams.truncate(self.used.max(1));
        self.streams
            .iter_mut()
            .filter_map(|stream| stream.upload(device, queue, cost))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_block_is_followed_by_another_and_no_mesh_is_split() {
        let mut blocks = Blocks::new("test", 1, 10);
        let place = |block, range| Place { block, range };
        assert_eq!(blocks.push(&[1; 6]), place(0, 0..6));
        assert_eq!(blocks.push(&[2; 5]), place(1, 0..5));
        assert_eq!(blocks.push(&[4; 5]), place(1, 5..10));
        assert_eq!(blocks.push(&[5; 25]), place(2, 0..25));
        assert_eq!(blocks.push(&[6; 1]), place(3, 0..1));
        blocks.clear();
        assert_eq!(blocks.push(&[7; 4]), place(0, 0..4));
    }
}
