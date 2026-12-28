use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use super::{FORMAT, GraphicsDevice};
use crate::image::Image;
use crate::texture::{self, Content, Sampling};

const BYTES_AT_A_TIME: usize = 256 << 10;
const BYTES_A_TEXEL: u32 = 4;

struct Made {
    _image: Arc<Image>,
    texture: wgpu::Texture,
    bytes: usize,
}

#[derive(Default)]
pub(super) struct Ready(Mutex<HashMap<(usize, Content), Made>>);

impl std::fmt::Debug for Ready {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Ready")
    }
}

impl Ready {
    pub(super) fn view(
        &self,
        image: &Arc<Image>,
        content: Content,
        sampling: Sampling,
    ) -> Option<(wgpu::TextureView, usize)> {
        let made = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let made = made.get(&(Arc::as_ptr(image) as usize, content))?;
        let view = made.texture.create_view(&wgpu::TextureViewDescriptor {
            mip_level_count: (sampling == Sampling::Nearest).then_some(1),
            ..Default::default()
        });
        Some((view, made.bytes))
    }
}

impl GraphicsDevice {
    pub fn make_ready(&self, pictures: &[(Arc<Image>, Content)]) {
        let made = pictures.iter().map(|(image, content)| {
            let key = (Arc::as_ptr(image) as usize, *content);
            (key, self.made_in_pieces(image, *content))
        });
        let made = made.collect();
        *self.ready.0.lock().unwrap_or_else(PoisonError::into_inner) = made;
    }

    fn made_in_pieces(&self, image: &Arc<Image>, content: Content) -> Made {
        let levels = texture::mip_chain(image, content);
        let texture = self.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("tickora surface texture"),
            size: wgpu::Extent3d {
                width: image.width,
                height: image.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (level, picture) in levels.iter().enumerate() {
            let row_bytes = picture.width * BYTES_A_TEXEL;
            let rows = (BYTES_AT_A_TIME / row_bytes as usize).max(1);
            let pieces = picture.pixels.chunks(rows * row_bytes as usize);
            for (at, piece) in pieces.enumerate() {
                let _frame = self.lock_frame();
                self.queue().write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: level as u32,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: (at * rows) as u32,
                            z: 0,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    piece,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row_bytes),
                        rows_per_image: None,
                    },
                    wgpu::Extent3d {
                        width: picture.width,
                        height: piece.len() as u32 / row_bytes,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
        let _frame = self.lock_frame();
        self.queue().submit([]);
        Made {
            _image: image.clone(),
            texture,
            bytes: levels.iter().map(|level| level.pixels.len()).sum(),
        }
    }
}
