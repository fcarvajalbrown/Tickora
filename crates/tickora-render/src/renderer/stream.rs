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

    pub(super) fn push(&mut self, bytes: &[u8]) -> std::ops::Range<u64> {
        let start = self.bytes.len() as u64;
        self.bytes.extend_from_slice(bytes);
        start..self.bytes.len() as u64
    }

    pub(super) fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cost: &mut FrameCost,
    ) -> Option<wgpu::Buffer> {
        let needed = self.bytes.len() as u64;
        if needed == 0 {
            return None;
        }
        if self
            .buffer
            .as_ref()
            .is_none_or(|buffer| buffer.size() < needed)
        {
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                size: needed.max(self.least).next_power_of_two(),
                usage: self.usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            cost.allocations += 1;
        }
        let buffer = self.buffer.clone()?;
        queue.write_buffer(&buffer, 0, &self.bytes);
        cost.uploaded_kb += cost::kilobytes(self.bytes.len());
        Some(buffer)
    }
}
