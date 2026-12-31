use std::collections::HashMap;

use super::cost::FrameCost;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Uniform {
    Frame,
    Indirect,
    Tone,
    Air,
    Ssao,
    Mirror,
    Grade,
    Ground,
    SmoothEdges,
    ColourBlind,
    Bloom(usize),
}

#[derive(Default)]
pub(super) struct Uniforms {
    kept: HashMap<Uniform, (wgpu::Buffer, Vec<u8>)>,
}

impl Uniforms {
    pub(super) fn buffer(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        which: Uniform,
        contents: &[u8],
        cost: &mut FrameCost,
    ) -> wgpu::Buffer {
        let (buffer, written) = self.kept.entry(which).or_insert_with(|| {
            cost.allocations += 1;
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("tickora uniforms"),
                size: contents.len() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            (buffer, Vec::new())
        });
        if written != contents {
            queue.write_buffer(buffer, 0, contents);
            written.clear();
            written.extend_from_slice(contents);
        }
        buffer.clone()
    }
}
