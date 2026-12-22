use std::collections::HashMap;
use std::sync::Mutex;

use super::LIGHT_FORMAT;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Slot {
    Aired,
    Haze,
    Bloom(usize),
    BloomAcross(usize),
}

type Kept = ((u32, u32), wgpu::TextureView);

#[derive(Default)]
pub(super) struct Scratch {
    kept: Mutex<HashMap<Slot, Kept>>,
}

impl Scratch {
    pub(super) fn view(
        &self,
        device: &wgpu::Device,
        slot: Slot,
        size: (u32, u32),
    ) -> wgpu::TextureView {
        let mut kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((made, view)) = kept.get(&slot)
            && *made == size
        {
            return view.clone();
        }
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("tickora scratch"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: LIGHT_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        kept.insert(slot, (size, view.clone()));
        view
    }
}
