use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use super::{
    AdapterChoice, FORMAT, Frame3, FrameCost, GraphicsDevice, Ground, Renderer, Surfaced,
    TonePipeline, VERTEX_SIZE, air, choose_adapter, cost, new_instance, pipeline,
    scratch::Slot,
    shade,
    shelf::Shelf,
    stream::Stream,
    timer::{Effect, Timer},
    tone_pipeline, vertex_bytes,
};
use crate::camera::PerspectiveCamera;
use crate::image::Image;
use crate::scene::{PixelRect, ViewMode};
use crate::scene3::{MAX_SHADOW_SPOTS, Scene3};
use crate::texture::Sampling;
use crate::tone::Display;
use crate::{MIN_SIZE, MOST_PIXELS};

const OVERLAY_BYTES: u64 = 256 << 10;
const LIGHT_PIXEL_BYTES: u32 = 8;
const HALF_WITHOUT_SIGN: u16 = 0x7FFF;
const HALF_WITHOUT_END: u16 = 0x7C00;
const MOST_LIGHT_AS_HALF: u16 = 0x7B53;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presented {
    Shown,
    Skipped,
}

pub fn surface_size(width: u32, height: u32, most: u32) -> Option<(u32, u32)> {
    if width == 0 || height == 0 {
        return None;
    }
    let longest = u64::from(width.max(height));
    let shrink = |side: u32| {
        let side = if longest > u64::from(most) {
            (u64::from(side) * u64::from(most) / longest) as u32
        } else {
            side
        };
        side.clamp(MIN_SIZE, most)
    };
    Some(within_the_pixels(shrink(width), shrink(height)))
}

fn within_the_pixels(width: u32, height: u32) -> (u32, u32) {
    let pixels = u64::from(width) * u64::from(height);
    if pixels <= MOST_PIXELS {
        return (width, height);
    }
    let part = (MOST_PIXELS as f64 / pixels as f64).sqrt();
    let shrink = |side: u32| (f64::from(side) * part) as u32;
    (shrink(width), shrink(height))
}

type Key = (shade::Places, bool, Sampling);

struct Cached {
    surfaced: Surfaced,
    used: bool,
    pinned: bool,
}

struct Acquired {
    texture: wgpu::SurfaceTexture,
    stale: bool,
}

pub struct WindowSurface {
    acquired: Option<Acquired>,
    acquire_ms: f64,
    instance: wgpu::Instance,
    target: Box<dyn Fn() -> wgpu::SurfaceTarget<'static>>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    size: Option<(u32, u32)>,
    painter: Painter,
}

struct Rects {
    stream: Stream,
    drawn: Vec<PixelRect>,
    size: (u32, u32),
}

struct Painter {
    tone: TonePipeline,
    overlay: wgpu::RenderPipeline,
    textures: HashMap<Key, Cached>,
    shelf: Shelf,
    white: Option<wgpu::BindGroup>,
    format: wgpu::TextureFormat,
    rects: Rects,
    timer: Timer,
    cost: FrameCost,
    drawn: (u32, u32),
}

pub struct OffscreenSurface {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    width: u32,
    height: u32,
    painter: Painter,
}

struct View<'a> {
    scene: &'a Scene3,
    camera: &'a PerspectiveCamera,
    view_mode: ViewMode,
    display: &'a Display,
    overlay: &'a [PixelRect],
    ground: Option<&'a Ground>,
}

impl WindowSurface {
    pub fn size(&self) -> Option<(u32, u32)> {
        self.size
    }

    pub fn cached_textures(&self) -> usize {
        self.painter.shelf.count()
    }

    pub fn cached_texture_bytes(&self) -> u64 {
        self.painter.shelf.bytes()
    }

    pub fn cost(&self) -> FrameCost {
        self.painter.cost
    }
}

impl OffscreenSurface {
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    pub fn cached_textures(&self) -> usize {
        self.painter.shelf.count()
    }

    pub fn cached_texture_bytes(&self) -> u64 {
        self.painter.shelf.bytes()
    }

    pub fn holds(&self, picture: &Arc<Image>) -> bool {
        self.painter.shelf.holds(picture)
    }

    pub fn cost(&self) -> FrameCost {
        self.painter.cost
    }
}

impl Renderer {
    pub fn for_window<T>(
        target: T,
        width: u32,
        height: u32,
        vsync: bool,
        choice: AdapterChoice,
    ) -> Result<(Renderer, WindowSurface), String>
    where
        T: Into<wgpu::SurfaceTarget<'static>> + Clone + 'static,
    {
        let instance = new_instance();
        let target: Box<dyn Fn() -> wgpu::SurfaceTarget<'static>> =
            Box::new(move || target.clone().into());
        let surface = create_surface(&instance, target())?;
        let adapter = choose_adapter(&instance, choice, Some(&surface))?;
        let renderer = Renderer::on_device(&GraphicsDevice::on_adapter(
            instance.clone(),
            adapter.clone(),
        )?);
        let size = surface_size(width, height, renderer.graphics.largest_side());
        let (first_width, first_height) = size.unwrap_or((MIN_SIZE, MIN_SIZE));
        let capabilities = surface.get_capabilities(&adapter);
        let format = [
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureFormat::Rgba8Unorm,
        ]
        .into_iter()
        .find(|format| capabilities.formats.contains(format))
        .ok_or("the window surface offers no 8-bit non-sRGB format")?;
        let mut config = surface
            .get_default_config(&adapter, first_width, first_height)
            .ok_or("the adapter cannot present to this window")?;
        config.format = format;
        config.desired_maximum_frame_latency = 1;
        config.present_mode = present_mode(vsync);
        surface.configure(&renderer.device, &config);
        let window = WindowSurface {
            acquired: None,
            acquire_ms: 0.0,
            painter: renderer.painter(format),
            instance,
            target,
            surface,
            config,
            size,
        };
        Ok((renderer, window))
    }

    pub fn set_vsync(&self, window: &mut WindowSurface, vsync: bool) {
        let mode = present_mode(vsync);
        if window.config.present_mode == mode {
            return;
        }
        window.acquired = None;
        window.config.present_mode = mode;
        if window.size.is_some() {
            window.surface.configure(&self.device, &window.config);
        }
    }

    pub fn resize(&self, window: &mut WindowSurface, width: u32, height: u32) {
        window.acquired = None;
        window.size = surface_size(width, height, self.graphics.largest_side());
        if let Some((width, height)) = window.size {
            window.config.width = width;
            window.config.height = height;
            window.surface.configure(&self.device, &window.config);
        }
    }

    pub fn acquire(&self, window: &mut WindowSurface) -> Result<bool, String> {
        if window.size.is_none() {
            return Ok(false);
        }
        if window.acquired.is_some() {
            return Ok(true);
        }
        let start = Instant::now();
        let acquired = self.acquire_texture(window);
        window.acquire_ms += cost::milliseconds(start);
        acquired
    }

    fn acquire_texture(&self, window: &mut WindowSurface) -> Result<bool, String> {
        let (texture, stale) = match window.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => (texture, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => (texture, true),
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                window.surface.configure(&self.device, &window.config);
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                window.surface = create_surface(&window.instance, (window.target)())?;
                window.surface.configure(&self.device, &window.config);
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err("the window surface failed validation".to_string());
            }
        };
        window.acquired = Some(Acquired { texture, stale });
        Ok(true)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn present3(
        &self,
        window: &mut WindowSurface,
        scene: &Scene3,
        camera: &PerspectiveCamera,
        view_mode: ViewMode,
        display: &Display,
        overlay: &[PixelRect],
    ) -> Result<Presented, String> {
        let Some((width, height)) = window.size else {
            return Ok(Presented::Skipped);
        };
        scene.check_settings(display)?;
        self.acquire(window)?;
        let Some(Acquired { texture, stale }) = window.acquired.take() else {
            return Ok(Presented::Skipped);
        };
        let _frame = self.graphics.lock_frame();
        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.paint(
            &mut window.painter,
            &view,
            (width, height),
            View {
                scene,
                camera,
                view_mode,
                display,
                overlay,
                ground: None,
            },
        )?;
        let start = Instant::now();
        self.queue.present(texture);
        if stale {
            window.surface.configure(&self.device, &window.config);
        }
        window.painter.cost.present_ms = cost::milliseconds(start);
        window.painter.cost.acquire_ms = std::mem::take(&mut window.acquire_ms);
        Ok(Presented::Shown)
    }

    pub fn present_flat(
        &self,
        window: &mut WindowSurface,
        overlay: &[PixelRect],
    ) -> Result<Presented, String> {
        let Some(size) = window.size else {
            return Ok(Presented::Skipped);
        };
        self.acquire(window)?;
        let Some(Acquired { texture, stale }) = window.acquired.take() else {
            return Ok(Presented::Skipped);
        };
        let _frame = self.graphics.lock_frame();
        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.paint_flat(&mut window.painter, &view, size, overlay);
        self.queue.present(texture);
        if stale {
            window.surface.configure(&self.device, &window.config);
        }
        Ok(Presented::Shown)
    }

    pub fn draw_flat(
        &self,
        target: &mut OffscreenSurface,
        overlay: &[PixelRect],
    ) -> Result<(), String> {
        let _frame = self.graphics.lock_frame();
        let size = target.size();
        self.paint_flat(&mut target.painter, &target.view, size, overlay);
        self.wait_for(target)
    }

    fn paint_flat(
        &self,
        painter: &mut Painter,
        output: &wgpu::TextureView,
        size: (u32, u32),
        rects: &[PixelRect],
    ) {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("tickora flat picture"),
            });
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tickora black"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        }));
        painter.cost = FrameCost::default();
        self.record_overlay(
            &mut encoder,
            output,
            (&painter.overlay, &mut painter.rects),
            rects,
            size,
            &mut painter.cost,
        );
        self.queue.submit([encoder.finish()]);
    }

    pub fn offscreen(&self, width: u32, height: u32) -> Result<OffscreenSurface, String> {
        self.check_size((width, height))?;
        let (texture, view) = self.offscreen_target(width, height);
        Ok(OffscreenSurface {
            texture,
            view,
            width,
            height,
            painter: self.painter(FORMAT),
        })
    }

    pub fn resize_offscreen(
        &self,
        surface: &mut OffscreenSurface,
        width: u32,
        height: u32,
    ) -> Result<(), String> {
        self.check_size((width, height))?;
        if surface.size() != (width, height) {
            (surface.texture, surface.view) = self.offscreen_target(width, height);
            (surface.width, surface.height) = (width, height);
        }
        Ok(())
    }

    fn offscreen_target(&self, width: u32, height: u32) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = self.target(
            "tickora offscreen window",
            FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING,
            width,
            height,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw3(
        &self,
        target: &mut OffscreenSurface,
        scene: &Scene3,
        camera: &PerspectiveCamera,
        view_mode: ViewMode,
        display: &Display,
        overlay: &[PixelRect],
    ) -> Result<(), String> {
        let _frame = self.graphics.lock_frame();
        self.paint_offscreen(
            target,
            View {
                scene,
                camera,
                view_mode,
                display,
                overlay,
                ground: None,
            },
        )?;
        self.wait_for(target)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn submit3(
        &self,
        target: &mut OffscreenSurface,
        scene: &Scene3,
        camera: &PerspectiveCamera,
        view_mode: ViewMode,
        display: &Display,
        ground: Option<&Ground>,
    ) -> Result<(), String> {
        self.submit(
            target,
            View {
                scene,
                camera,
                view_mode,
                display,
                overlay: &[],
                ground,
            },
        )
    }

    pub fn submit_with_overlay(
        &self,
        target: &mut OffscreenSurface,
        scene: &Scene3,
        view_mode: ViewMode,
        display: &Display,
        overlay: &[PixelRect],
    ) -> Result<(), String> {
        self.submit(
            target,
            View {
                scene,
                camera: &scene.camera,
                view_mode,
                display,
                overlay,
                ground: None,
            },
        )
    }

    fn submit(&self, target: &mut OffscreenSurface, view: View) -> Result<(), String> {
        let _frame = self.graphics.lock_frame();
        self.paint_offscreen(target, view)?;
        if self.graphics.software() {
            return self.wait_for(target);
        }
        Ok(())
    }

    fn wait_for(&self, target: &mut OffscreenSurface) -> Result<(), String> {
        let start = Instant::now();
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| format!("waiting for the frame failed: {e}"))?;
        let Painter { cost, timer, .. } = &mut target.painter;
        cost.gpu_wait_ms = cost::milliseconds(start);
        cost.effects = timer.finished(&self.queue);
        Ok(())
    }

    pub fn time_effects(&self, target: &mut OffscreenSurface) -> Result<bool, String> {
        let _frame = self.graphics.lock_frame();
        target.painter.timer = Timer::new(&self.device)?;
        Ok(target.painter.timer.works())
    }

    fn paint_offscreen(&self, target: &mut OffscreenSurface, view: View<'_>) -> Result<(), String> {
        view.scene.check_settings(view.display)?;
        let size = target.size();
        self.paint(&mut target.painter, &target.view, size, view)
    }

    pub fn read_offscreen(&self, target: &OffscreenSurface) -> Result<Image, String> {
        let _frame = self.graphics.lock_frame();
        let encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("tickora offscreen readback"),
            });
        self.read_back(encoder, &target.texture, target.width, target.height)
    }

    pub fn unusable_light(
        &self,
        target: &OffscreenSurface,
        scene: &Scene3,
        view_mode: ViewMode,
    ) -> Result<usize, String> {
        let _frame = self.graphics.lock_frame();
        let aired = view_mode == ViewMode::Lit && air::needed(scene);
        let mut most = self.count_unusable(target, Slot::Light, MOST_LIGHT_AS_HALF)?;
        if aired {
            most = most.max(self.count_unusable(target, Slot::Aired, HALF_WITHOUT_END)?);
        }
        Ok(most)
    }

    fn count_unusable(
        &self,
        target: &OffscreenSurface,
        slot: Slot,
        from: u16,
    ) -> Result<usize, String> {
        let light = self
            .scratch
            .made(slot, target.painter.drawn)
            .ok_or("nothing was drawn at this size")?;
        let encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("tickora light readback"),
            });
        let bytes = self.read_bytes(
            encoder,
            light.texture(),
            target.painter.drawn,
            LIGHT_PIXEL_BYTES,
        )?;
        let unusable = |pixel: &&[u8]| {
            pixel
                .chunks_exact(2)
                .take(3)
                .any(|half| u16::from_le_bytes([half[0], half[1]]) & HALF_WITHOUT_SIGN >= from)
        };
        Ok(bytes
            .chunks_exact(LIGHT_PIXEL_BYTES as usize)
            .filter(unusable)
            .count())
    }

    fn painter(&self, format: wgpu::TextureFormat) -> Painter {
        let _building = super::device::lock_building();
        Painter {
            tone: tone_pipeline(&self.device, format),
            overlay: pipeline(&self.device, format, Some(wgpu::BlendState::ALPHA_BLENDING)),
            textures: HashMap::new(),
            shelf: Shelf::default(),
            white: None,
            format,
            rects: Rects {
                stream: Stream::vertices("tickora overlay", OVERLAY_BYTES),
                drawn: Vec::new(),
                size: (0, 0),
            },
            timer: Timer::default(),
            cost: FrameCost::default(),
            drawn: (0, 0),
        }
    }

    fn paint(
        &self,
        painter: &mut Painter,
        output: &wgpu::TextureView,
        (width, height): (u32, u32),
        view: View<'_>,
    ) -> Result<(), String> {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("tickora window frame"),
            });
        let Painter {
            tone,
            overlay,
            textures,
            shelf,
            white,
            format: _,
            rects,
            timer,
            cost,
            drawn,
        } = painter;
        *drawn = view.display.drawn_size((width, height));
        *cost = FrameCost::default();
        for cached in textures.values_mut() {
            cached.used = false;
        }
        let sampling = view.scene.sampling;
        shelf.start_frame();
        self.record3(
            &mut encoder,
            Frame3 {
                scene: view.scene,
                camera: view.camera,
                view_mode: view.view_mode,
                display: view.display,
                width,
                height,
                output,
                tone,
                ground: view.ground,
                timer,
                cost,
            },
            &mut |pictures| {
                if pictures.is_empty() {
                    return white
                        .get_or_insert_with(|| {
                            self.texture_group(pictures, Sampling::Nearest, shelf).group
                        })
                        .clone();
                }
                let cached = textures
                    .entry((pictures.places(), pictures.cut_out, sampling))
                    .or_insert_with(|| Cached {
                        surfaced: self.texture_group(pictures, sampling, shelf),
                        used: true,
                        pinned: false,
                    });
                cached.used = true;
                cached.surfaced.group.clone()
            },
        )?;
        textures.retain(|_, cached| cached.used || cached.pinned);
        shelf.drop_unused();
        cost.textures_uploaded = shelf.uploaded;
        cost.allocations += shelf.uploaded;
        cost.uploaded_kb += shelf.uploaded_kb;
        let start = Instant::now();
        let timed = timer.begin(&mut encoder, Effect::Text);
        self.record_overlay(
            &mut encoder,
            output,
            (overlay, rects),
            view.overlay,
            (width, height),
            cost,
        );
        timer.end(&mut encoder, timed);
        timer.resolve(&mut encoder);
        cost.record_ms += cost::milliseconds(start);
        let start = Instant::now();
        self.queue.submit([encoder.finish()]);
        cost.submit_ms = cost::milliseconds(start);
        timer.submitted()
    }

    fn record_overlay(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        (pipeline, kept): (&wgpu::RenderPipeline, &mut Rects),
        rects: &[PixelRect],
        size: (u32, u32),
        cost: &mut FrameCost,
    ) {
        if rects.is_empty() {
            return;
        }
        let Rects {
            stream,
            drawn,
            size: drawn_size,
        } = kept;
        if *drawn_size != size || drawn != rects {
            stream.bytes = vertex_bytes(rects, size.0, size.1);
            stream.upload(&self.device, &self.queue, cost);
            *drawn = rects.to_vec();
            *drawn_size = size;
        }
        let Some(buffer) = stream.buffer() else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tickora overlay"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, buffer.slice(..stream.bytes.len() as u64));
        pass.draw(0..(stream.bytes.len() as u64 / VERTEX_SIZE) as u32, 0..1);
    }

    fn preload(
        &self,
        painter: &mut Painter,
        (width, height): (u32, u32),
        scene: &Scene3,
        display: &Display,
    ) -> Result<(), String> {
        scene.check_settings(display)?;
        let _frame = self.graphics.lock_frame();
        let hidden = self.target(
            "tickora preload",
            painter.format,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
            width,
            height,
        );
        let without_boxes = scene.has_lamp_boxes().then(|| scene.without_lamp_boxes());
        for scene in without_boxes.iter().chain([scene]) {
            self.paint(
                painter,
                &hidden.create_view(&wgpu::TextureViewDescriptor::default()),
                (width, height),
                View {
                    scene,
                    camera: &scene.camera,
                    view_mode: ViewMode::Lit,
                    display,
                    overlay: &[],
                    ground: None,
                },
            )?;
        }
        self.build_ahead(scene, display.relief, &mut painter.cost);
        for cached in painter.textures.values_mut() {
            cached.pinned = cached.surfaced.held.iter().any(Option::is_some);
        }
        let mut retained = self.retained.lock().unwrap_or_else(|e| e.into_inner());
        retained
            .geometry
            .settle_now(&self.device, &self.queue, &mut painter.cost);
        retained
            .geometry
            .leave_room(&self.device, &mut painter.cost);
        let shadows = scene.shadow_layers()?;
        if shadows.count > 0 {
            self.scratch
                .shadow_maps(&self.device, shadows.side, MAX_SHADOW_SPOTS as u32);
            retained.geometry.reserve_casters(&self.device);
        }
        drop(retained);
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| format!("waiting for the preload failed: {e}"))?;
        Ok(())
    }

    pub fn preload_offscreen(
        &self,
        target: &mut OffscreenSurface,
        scene: &Scene3,
        display: &Display,
    ) -> Result<(), String> {
        let size = (target.width, target.height);
        self.preload(&mut target.painter, size, scene, display)
    }

    pub fn preload_window(
        &self,
        window: &mut WindowSurface,
        scene: &Scene3,
        display: &Display,
    ) -> Result<(), String> {
        match window.size {
            Some(size) => self.preload(&mut window.painter, size, scene, display),
            None => Ok(()),
        }
    }
}

fn present_mode(vsync: bool) -> wgpu::PresentMode {
    if vsync {
        wgpu::PresentMode::Fifo
    } else {
        wgpu::PresentMode::AutoNoVsync
    }
}

fn create_surface(
    instance: &wgpu::Instance,
    target: wgpu::SurfaceTarget<'static>,
) -> Result<wgpu::Surface<'static>, String> {
    instance
        .create_surface(target)
        .map_err(|e| format!("cannot create a surface for the window: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_size_keeps_aspect_within_the_device_limit() {
        assert_eq!(surface_size(1280, 720, 2048), Some((1280, 720)));
        assert_eq!(surface_size(3840, 2160, 2048), Some((2048, 1152)));
        assert_eq!(surface_size(1000, 4000, 2048), Some((512, 2048)));
        assert_eq!(surface_size(8, 8, 2048), Some((MIN_SIZE, MIN_SIZE)));
        assert_eq!(surface_size(0, 720, 2048), None);
        assert_eq!(surface_size(1280, 0, 2048), None);
    }

    #[test]
    fn a_card_with_wide_textures_draws_every_pixel_of_the_window() {
        for size in [
            (1366, 768),
            (2560, 1440),
            (3440, 1440),
            (3840, 2160),
            (2161, 3839),
            (7680, 2160),
            (7680, 4320),
            (16384, 1080),
        ] {
            assert_eq!(surface_size(size.0, size.1, 16384), Some(size));
        }
        assert_eq!(surface_size(20000, 100, 16384), Some((16384, 81)));
        assert_eq!(surface_size(15360, 8640, 16384), Some((7680, 4320)));
        let (width, height) = surface_size(16384, 16384, 16384).unwrap();
        assert!(width == height && u64::from(width) * u64::from(height) <= MOST_PIXELS);
    }
}
