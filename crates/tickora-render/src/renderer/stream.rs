use std::ops::Range;

use super::cost::{self, FrameCost};

pub(super) struct Stream {
    label: &'static str,
    usage: wgpu::BufferUsages,
    least: u64,
    buffer: Option<wgpu::Buffer>,
    pub bytes: Vec<u8>,
}

impl Stream {
    pub(super) fn vertices(label: &'static str, least: u64) -> Self {
        Stream {
            label,
            usage: wgpu::BufferUsages::VERTEX,
            least,
            buffer: None,
            bytes: Vec::new(),
        }
    }

    pub(super) fn push(&mut self, bytes: &[u8]) -> Range<u64> {
        let start = self.bytes.len() as u64;
        self.bytes.extend_from_slice(bytes);
        start..self.bytes.len() as u64
    }

    pub(super) fn buffer(&self) -> Option<wgpu::Buffer> {
        self.buffer.clone()
    }

    pub(super) fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cost: &mut FrameCost,
    ) -> Option<wgpu::Buffer> {
        if self.bytes.is_empty() {
            return None;
        }
        let whole = 0..self.bytes.len() as u64;
        self.upload_parts(device, queue, &[whole], cost);
        self.buffer()
    }

    pub(super) fn upload_parts(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        parts: &[Range<u64>],
        cost: &mut FrameCost,
    ) {
        let needed = self.bytes.len() as u64;
        if needed == 0 {
            return;
        }
        let whole = 0..needed;
        let mut parts = parts;
        let buffer = match self.buffer.take().filter(|buffer| buffer.size() >= needed) {
            Some(buffer) => buffer,
            None => {
                cost.allocations += 1;
                parts = std::slice::from_ref(&whole);
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(self.label),
                    size: needed.max(self.least).next_power_of_two(),
                    usage: self.usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            }
        };
        for part in parts {
            let bytes = &self.bytes[part.start as usize..part.end as usize];
            queue.write_buffer(&buffer, part.start, bytes);
            cost.uploaded_kb += cost::kilobytes(bytes.len());
        }
        self.buffer = Some(buffer);
    }
}
