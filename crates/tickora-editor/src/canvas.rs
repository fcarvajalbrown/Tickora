use egui::TextureId;
use egui_wgpu::{RenderState, wgpu};
use tickora_app::Picture;
use tickora_level::{Lens, LevelView, Source};
use tickora_render::{
    Display, GraphicsDevice, Ground, OffscreenSurface, PerspectiveCamera, Renderer, ViewMode,
    surface_size,
};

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
}

fn filter(drawn: (u32, u32), shown: (u32, u32)) -> wgpu::FilterMode {
    if drawn == shown {
        wgpu::FilterMode::Nearest
    } else {
        wgpu::FilterMode::Linear
    }
}

fn drawn_size((width, height): (u32, u32)) -> Result<(u32, u32), String> {
    surface_size(width, height).ok_or_else(|| "the panel has no room for a picture".to_string())
}

impl Canvas {
    pub fn new(graphics: &Graphics, pixels: (u32, u32)) -> Result<Canvas, String> {
        let renderer = Renderer::on_device(&graphics.device);
        let (width, height) = drawn_size(pixels)?;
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
        })
    }

    pub fn texture(&self) -> TextureId {
        self.texture
    }

    pub fn resize(&mut self, pixels: (u32, u32)) -> Result<(), String> {
        if pixels == self.pixels {
            return Ok(());
        }
        let (width, height) = drawn_size(pixels)?;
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

    pub fn draw(
        &mut self,
        source: Source,
        camera: PerspectiveCamera,
        view_mode: ViewMode,
        ground: Option<&Ground>,
    ) -> Result<LevelView, String> {
        let (width, height) = self.surface.size();
        let level = LevelView::new(source, Lens::new(camera, width, height));
        self.renderer.submit3(
            &mut self.surface,
            level.scene(),
            &camera,
            view_mode,
            &Display::default(),
            ground,
        )?;
        Ok(level)
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        self.panels.renderer.write().free_texture(&self.texture);
    }
}
