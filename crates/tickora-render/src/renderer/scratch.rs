use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use super::{DEPTH_FORMAT, HALF_DEPTH_FORMAT, LIGHT_FORMAT, OPEN_FORMAT, OPEN_HALF_FORMAT};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Slot {
    Light,
    Depth,
    Aired,
    Behind,
    Nothing,
    Haze,
    Normals,
    HalfDepth,
    OpenHalf(usize),
    Open,
    Bloom(usize),
    BloomAcross(usize),
    Shown(wgpu::TextureFormat),
    Seen(wgpu::TextureFormat),
}

type Kept = ((u32, u32), wgpu::TextureView);

#[derive(Clone)]
pub(super) struct ShadowMaps {
    pub made: u32,
    pub all: wgpu::TextureView,
    pub layers: Vec<wgpu::TextureView>,
}

#[derive(Default)]
pub(super) struct Scratch {
    kept: Mutex<HashMap<Slot, Kept>>,
    shadows: Mutex<Option<((u32, u32), ShadowMaps)>>,
    made: AtomicU32,
}

impl Scratch {
    pub(super) fn allocations(&self) -> u32 {
        self.made.load(Ordering::Relaxed)
    }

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
        let format = match slot {
            Slot::Depth => DEPTH_FORMAT,
            Slot::HalfDepth => HALF_DEPTH_FORMAT,
            Slot::OpenHalf(_) => OPEN_HALF_FORMAT,
            Slot::Open => OPEN_FORMAT,
            Slot::Shown(format) | Slot::Seen(format) => format,
            _ => LIGHT_FORMAT,
        };
        let view = self
            .texture(device, format, size, 1)
            .create_view(&wgpu::TextureViewDescriptor::default());
        kept.insert(slot, (size, view.clone()));
        view
    }

    pub(super) fn made(&self, slot: Slot, size: (u32, u32)) -> Option<wgpu::TextureView> {
        let kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        let (made, view) = kept.get(&slot)?;
        (*made == size).then(|| view.clone())
    }

    pub(super) fn shadow_maps(&self, device: &wgpu::Device, side: u32, count: u32) -> ShadowMaps {
        let mut shadows = self.shadows.lock().unwrap_or_else(|e| e.into_inner());
        let (mut size, mut layers) = (side, count);
        if let Some(((made_side, made_count), maps)) = shadows.as_ref() {
            if *made_side >= side && *made_count >= count {
                return maps.clone();
            }
            (size, layers) = (side.max(*made_side), count.max(*made_count));
        }
        let texture = self.texture(device, DEPTH_FORMAT, (size, size), layers);
        let maps = ShadowMaps {
            made: self.allocations(),
            all: texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            }),
            layers: (0..layers)
                .map(|layer| {
                    texture.create_view(&wgpu::TextureViewDescriptor {
                        dimension: Some(wgpu::TextureViewDimension::D2),
                        base_array_layer: layer,
                        array_layer_count: Some(1),
                        ..Default::default()
                    })
                })
                .collect(),
        };
        *shadows = Some(((size, layers), maps.clone()));
        maps
    }

    fn texture(
        &self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        (width, height): (u32, u32),
        layers: u32,
    ) -> wgpu::Texture {
        self.made.fetch_add(1, Ordering::Relaxed);
        let read = if format == LIGHT_FORMAT {
            wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST
        } else {
            wgpu::TextureUsages::empty()
        };
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("tickora scratch"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | read,
            view_formats: &[],
        })
    }
}
