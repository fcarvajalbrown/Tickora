use std::ops::Range;

use super::cost::{self, FrameCost};

const PAGE_BYTES: u64 = 16 << 20;
const BUDGET_BYTES: u64 = 512 << 20;
pub(super) const ROOM_AFTER_LOADING_BYTES: u64 = 4 << 20;

struct Space {
    free: Vec<Range<u64>>,
}

impl Space {
    fn new(bytes: u64) -> Self {
        let mut space = Space { free: Vec::new() };
        space.give(0..bytes);
        space
    }

    fn take(&mut self, size: u64) -> Option<Range<u64>> {
        let at = self
            .free
            .iter()
            .position(|gap| gap.end - gap.start >= size)?;
        let gap = &mut self.free[at];
        let taken = gap.start..gap.start + size;
        gap.start = taken.end;
        if gap.is_empty() {
            self.free.remove(at);
        }
        Some(taken)
    }

    fn widest(&self) -> u64 {
        let gaps = self.free.iter().map(|gap| gap.end - gap.start);
        gaps.max().unwrap_or(0)
    }

    fn give(&mut self, range: Range<u64>) {
        if range.is_empty() {
            return;
        }
        let at = self.free.partition_point(|gap| gap.start < range.start);
        self.free.insert(at, range);
        if at + 1 < self.free.len() && self.free[at].end == self.free[at + 1].start {
            self.free[at].end = self.free.remove(at + 1).end;
        }
        if at > 0 && self.free[at - 1].end == self.free[at].start {
            self.free[at - 1].end = self.free.remove(at).end;
        }
    }
}

struct Page {
    buffer: wgpu::Buffer,
    space: Space,
}

#[derive(Clone)]
pub(super) struct Kept {
    pub page: usize,
    pub range: Range<u64>,
}

pub(super) struct Pages {
    pages: Vec<Page>,
    page_bytes: u64,
    budget: u64,
}

impl Default for Pages {
    fn default() -> Self {
        Pages::new(PAGE_BYTES, BUDGET_BYTES)
    }
}

impl Pages {
    pub(super) fn new(page_bytes: u64, budget: u64) -> Self {
        Pages {
            pages: Vec::new(),
            page_bytes,
            budget,
        }
    }

    pub(super) fn buffer(&self, page: usize) -> &wgpu::Buffer {
        &self.pages[page].buffer
    }

    pub(super) fn open_first(&mut self, device: &wgpu::Device, cost: &mut FrameCost) {
        if self.pages.is_empty() {
            self.open(device, self.page_bytes, cost);
        }
    }

    pub(super) fn leave_room(&mut self, device: &wgpu::Device, room: u64, cost: &mut FrameCost) {
        let has_room = self.pages.iter().any(|page| page.space.widest() >= room);
        let held: u64 = self.pages.iter().map(|page| page.buffer.size()).sum();
        if !has_room && held + self.page_bytes <= self.budget {
            self.open(device, self.page_bytes, cost);
        }
    }

    fn open(&mut self, device: &wgpu::Device, size: u64, cost: &mut FrameCost) {
        cost.allocations += 1;
        self.pages.push(Page {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("tickora static meshes"),
                size,
                usage: wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::INDEX
                    | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            space: Space::new(size),
        });
    }

    fn take(
        &mut self,
        device: &wgpu::Device,
        size: u64,
        cost: &mut FrameCost,
    ) -> Option<(usize, Range<u64>)> {
        let fit = |pages: &mut Vec<Page>| {
            pages
                .iter_mut()
                .enumerate()
                .find_map(|(at, page)| page.space.take(size).map(|range| (at, range)))
        };
        if let Some(found) = fit(&mut self.pages) {
            return Some(found);
        }
        let held: u64 = self.pages.iter().map(|page| page.buffer.size()).sum();
        let bytes = size.max(self.page_bytes);
        if held + bytes > self.budget || bytes > device.limits().max_buffer_size {
            return None;
        }
        self.open(device, bytes, cost);
        fit(&mut self.pages)
    }

    pub(super) fn put(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bytes: &[u8],
        cost: &mut FrameCost,
    ) -> Option<Kept> {
        let (page, range) = self.take(device, bytes.len() as u64, cost)?;
        queue.write_buffer(self.buffer(page), range.start, bytes);
        cost.uploaded_kb += cost::kilobytes(bytes.len());
        Some(Kept { page, range })
    }

    pub(super) fn give(&mut self, kept: &Kept) {
        self.pages[kept.page].space.give(kept.range.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_given_back_joins_its_neighbours() {
        let mut space = Space::new(100);
        let parts: Vec<Range<u64>> = (0..4).map(|_| space.take(25).unwrap()).collect();
        assert_eq!(space.take(1), None);
        space.give(parts[0].clone());
        space.give(parts[2].clone());
        assert_eq!(space.take(50), None);
        assert_eq!(space.widest(), 25);
        space.give(parts[1].clone());
        assert_eq!(space.free.len(), 1);
        assert_eq!(space.take(60), Some(0..60));
        space.give(parts[3].clone());
        assert_eq!(space.take(40), Some(60..100));
        assert!(space.free.is_empty());
        assert_eq!(space.widest(), 0);
    }
}
