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
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX,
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

    pub(super) fn reserve(&mut self, device: &wgpu::Device) {
        if self.buffer.is_none() {
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                size: self.least.next_power_of_two(),
                usage: self.usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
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
        let needed = self.bytes.len() as u64;
        let buffer = match self.buffer.take().filter(|buffer| buffer.size() >= needed) {
            Some(buffer) => buffer,
            None => {
                cost.allocations += 1;
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(self.label),
                    size: needed.max(self.least).next_power_of_two(),
                    usage: self.usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            }
        };
        queue.write_buffer(&buffer, 0, &self.bytes);
        cost.uploaded_kb += cost::kilobytes(self.bytes.len());
        self.buffer = Some(buffer);
        self.buffer()
    }
}
