use egui::TextureId;
use egui_wgpu::{RenderState, wgpu};
use tickora_app::Picture;
use tickora_level::{Lens, LevelView, Source};
use tickora_render::{
    Display, EffectCost, GraphicsDevice, Ground, Inspector, Lines, OffscreenSurface,
    PerspectiveCamera, Renderer, ViewMode, surface_size,
};

use crate::shades::{self, EDGES, Shade};

#[derive(Clone)]
pub struct Graphics {
    pub device: GraphicsDevice,
    pub panels: RenderState,
}

pub struct Canvas {
    panels: RenderState,
    renderer: Renderer,
    surface: OffscreenSurface,
    texture: TextureId,
    pixels: (u32, u32),
    inspector: Inspector,
    timed: Option<OffscreenSurface>,
    built_for: Option<Version>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    pub revision: u64,
    pub previews: u64,
    pub assets_read: u64,
}

pub struct Shot<'a> {
    pub version: Version,
    pub camera: PerspectiveCamera,
    pub seen_from: PerspectiveCamera,
    pub shade: Shade,
    pub ground: Option<&'a Ground>,
    pub lines: &'a [Lines],
}

fn filter(drawn: (u32, u32), shown: (u32, u32)) -> wgpu::FilterMode {
    if drawn == shown {
        wgpu::FilterMode::Nearest
    } else {
        wgpu::FilterMode::Linear
    }
}

fn drawn_size(renderer: &Renderer, (width, height): (u32, u32)) -> Result<(u32, u32), String> {
    let most = renderer.graphics().largest_side();
    surface_size(width, height, most)
        .ok_or_else(|| "the panel has no room for a picture".to_string())
}

impl Canvas {
    pub fn new(graphics: &Graphics, pixels: (u32, u32)) -> Result<Canvas, String> {
        let renderer = Renderer::on_device(&graphics.device);
        let (width, height) = drawn_size(&renderer, pixels)?;
        let surface = renderer.offscreen(width, height)?;
        let panels = graphics.panels.clone();
        let texture = panels.renderer.write().register_native_texture(
            &panels.device,
            surface.view(),
            filter(surface.size(), pixels),
        );
        Ok(Canvas {
            panels,
            renderer,
            surface,
            texture,
            pixels,
            inspector: Inspector::new(&graphics.device),
            timed: None,
            built_for: None,
        })
    }

    pub fn texture(&self) -> TextureId {
        self.texture
    }

    pub fn resize(&mut self, pixels: (u32, u32)) -> Result<(), String> {
        if pixels == self.pixels {
            return Ok(());
        }
        let (width, height) = drawn_size(&self.renderer, pixels)?;
        self.renderer
            .resize_offscreen(&mut self.surface, width, height)?;
        self.panels
            .renderer
            .write()
            .update_egui_texture_from_wgpu_texture(
                &self.panels.device,
                self.surface.view(),
                filter(self.surface.size(), pixels),
                self.texture,
            );
        self.pixels = pixels;
        Ok(())
    }

    pub fn size(&self) -> (u32, u32) {
        self.surface.size()
    }

    pub fn pictures_sent(&self) -> u32 {
        self.surface.cost().textures_uploaded
    }

    pub fn preload(&mut self, everything: &Picture) -> Result<(), String> {
        let Picture { scene, display, .. } = everything;
        self.renderer
            .preload_offscreen(&mut self.surface, scene, display)
    }

    pub fn show(&mut self, picture: &Picture) -> Result<(), String> {
        self.renderer.submit_with_overlay(
            &mut self.surface,
            &picture.scene,
            picture.view,
            &picture.display,
            &picture.overlay,
        )
    }

    pub fn measured(&self) -> Option<EffectCost> {
        self.timed.as_ref()?.cost().effects
    }

    fn draw_the_cost(
        &mut self,
        level: &LevelView,
        camera: &PerspectiveCamera,
    ) -> Result<(), String> {
        let (width, height) = self.surface.size();
        let mut timed = match self.timed.take() {
            Some(timed) => timed,
            None => {
                let mut timed = self.renderer.offscreen(width, height)?;
                self.renderer.time_effects(&mut timed)?;
                timed
            }
        };
        self.renderer.resize_offscreen(&mut timed, width, height)?;
        self.renderer.draw3(
            &mut timed,
            level.scene(),
            camera,
            ViewMode::Lit,
            &Display::default(),
            &[],
        )?;
        self.timed = Some(timed);
        self.inspector.layers(&self.surface, level.scene(), camera);
        Ok(())
    }

    pub fn draw(&mut self, source: Source, shot: &Shot<'_>) -> Result<LevelView, String> {
        let (width, height) = self.surface.size();
        let camera = shot.camera;
        let level = LevelView::new(source, Lens::new(camera, width, height));
        if self.built_for != Some(shot.version) {
            self.renderer.build_lamp_boxes_ahead(level.scene());
            self.built_for = Some(shot.version);
        }
        if shot.shade == Shade::Cost {
            self.draw_the_cost(&level, &camera)?;
        } else {
            self.timed = None;
            let altered =
                shades::altered(shot.shade, level.scene(), &shot.seen_from, (width, height));
            self.renderer.submit3(
                &mut self.surface,
                altered.as_ref().unwrap_or(level.scene()),
                &camera,
                shot.shade.view_mode(),
                &Display::default(),
                shot.ground,
            )?;
        }
        if shot.shade == Shade::LitWireframe {
            self.inspector
                .edges(&self.surface, level.scene(), &camera, EDGES);
        }
        self.inspector
            .lines(&self.surface, level.scene(), &camera, shot.lines);
        Ok(level)
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        self.panels.renderer.write().free_texture(&self.texture);
    }
}
