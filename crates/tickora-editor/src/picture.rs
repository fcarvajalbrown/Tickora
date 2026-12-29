use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::epaint::ClippedShape;
use egui::mutex::RwLock;
use egui::{
    Color32, Context, Event, FontId, Modifiers, OutputCommand, PointerButton, Pos2, RawInput, Rect,
    Shape, Vec2, ViewportEvent, ViewportId, ViewportOutput,
};
use egui_wgpu::{RenderState, Renderer, RendererOptions, ScreenDescriptor, wgpu};
use tickora_render::{GraphicsDevice, Image, PerspectiveCamera};

use crate::apart::Shown;
use crate::app::EditorApp;
use crate::canvas::Graphics;
use crate::fields::Target;
use crate::game::LinkedGame;
use crate::layout::LayoutFile;
use crate::look::ThemeFile;
use crate::marks::Marks;
use crate::open::OpenProject;
use crate::settings::SettingsFile;
use crate::shades::Shade;
use crate::terminal::Terminals;
use crate::terminal::shells::{Shell, Shells};
use crate::tools::Tools;

const FRAMES: u32 = 8;
const LONGEST_WAIT_FOR_A_SHELL: Duration = Duration::from_secs(30);
const QUIET_SHELL: Duration = Duration::from_millis(700);
const BETWEEN_LOOKS: Duration = Duration::from_millis(20);
const PICTURE_SEED: u64 = 1;
pub const FRAME_SECONDS: f64 = 0.1;
const BYTES_A_PIXEL: u32 = 4;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub struct Screenless {
    context: Context,
    app: EditorApp,
    graphics: Graphics,
    size: (u32, u32),
    time: f64,
    frame_seconds: f64,
    closing: bool,
    shapes: Vec<ClippedShape>,
    waits: bool,
    copied: Option<String>,
    visited: Option<String>,
}

pub struct Wanted {
    pub layout: LayoutFile,
    pub theme: ThemeFile,
    pub project: Option<OpenProject>,
    pub game: Option<LinkedGame>,
    pub play: Option<u64>,
    pub camera: Option<PerspectiveCamera>,
    pub selected: Option<Target>,
    pub folder: Option<String>,
    pub tools: Tools,
    pub shade: Option<Shade>,
    pub marks: Marks,
    pub shell: Option<Shell>,
    pub lines: Vec<String>,
    pub menu: bool,
    pub size: (u32, u32),
    pub scale: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShownText {
    pub text: String,
    pub place: Rect,
    pub color: Color32,
    pub font: FontId,
}

pub fn picture(graphics: &GraphicsDevice, wanted: Wanted) -> Result<Image, String> {
    let mut screenless = Screenless::new(graphics, wanted.layout, wanted.project, wanted.size)?
        .with_theme(&wanted.theme)
        .with_game(wanted.game);
    screenless.set_scale(wanted.scale);
    screenless.app_mut().select(wanted.selected);
    *screenless.app_mut().tools_mut() = wanted.tools;
    if let Some(folder) = wanted.folder {
        screenless.app_mut().browser_mut().go_to(&folder);
    }
    if let Some(camera) = wanted.camera {
        screenless.app_mut().view_mut().stand_at(camera);
    }
    for _ in 0..FRAMES {
        screenless.frame(Vec::new());
        let tools = screenless.app_mut().tools_mut();
        tools.shade = wanted.shade.unwrap_or(tools.shade);
        tools.marks = wanted.marks;
    }
    if let Some(shell) = wanted.shell {
        screenless = screenless.with_system_fonts();
        screenless.use_a_terminal(shell, &wanted.lines)?;
    }
    if let Some(ticks) = wanted.play {
        screenless.play(ticks)?;
    }
    if wanted.menu {
        screenless.right_click_the_selected()?;
    }
    screenless.picture()
}

fn largest_side(graphics: &GraphicsDevice) -> u32 {
    graphics.device().limits().max_texture_dimension_2d
}

impl Screenless {
    pub fn new(
        graphics: &GraphicsDevice,
        layout: LayoutFile,
        project: Option<OpenProject>,
        size: (u32, u32),
    ) -> Result<Screenless, String> {
        let (width, height) = size;
        let largest = largest_side(graphics);
        if width == 0 || height == 0 || width.max(height) > largest {
            return Err(format!(
                "a picture of {width}x{height} is not possible; each side can be 1 to {largest}"
            ));
        }
        let device = graphics.device().clone();
        let renderer =
            graphics.build(|device| Renderer::new(device, FORMAT, RendererOptions::PREDICTABLE));
        let graphics = Graphics {
            device: graphics.clone(),
            panels: RenderState {
                adapter: graphics.adapter().clone(),
                available_adapters: Vec::new(),
                instance: graphics.instance().clone(),
                device,
                queue: graphics.queue().clone(),
                target_format: FORMAT,
                renderer: Arc::new(RwLock::new(renderer)),
            },
        };
        let context = Context::default();
        let app = EditorApp::new(&context, layout)
            .with_graphics(graphics.clone())
            .with_project(project);
        Ok(Screenless {
            context,
            app,
            graphics,
            size,
            time: 0.0,
            frame_seconds: FRAME_SECONDS,
            closing: false,
            shapes: Vec::new(),
            waits: true,
            copied: None,
            visited: None,
        })
    }

    pub fn with_settings(mut self, settings: SettingsFile) -> Screenless {
        self.app = self.app.with_settings(settings);
        let folder = self.app.project().map(|project| project.folder().root());
        if let Some(folder) = folder.map(std::path::Path::to_path_buf) {
            self.app.remember(&folder);
        }
        self
    }

    pub fn remembering_the_levels_of(mut self, project: OpenProject) -> Screenless {
        self.app.remember_the_levels();
        self.app = self.app.with_project(Some(project));
        self
    }

    pub fn with_theme(mut self, theme: &ThemeFile) -> Screenless {
        self.app = self.app.with_theme(theme);
        self
    }

    pub fn with_system_fonts(self) -> Screenless {
        let fonts = egui_system_font_provider::SystemFontProvider::new();
        self.context.add_font_provider(Arc::new(fonts));
        self
    }

    pub fn with_play_apart(mut self, ticks: u64) -> Screenless {
        self.app = self.app.with_play_apart(Shown::Unseen { ticks });
        self
    }

    pub fn with_game(mut self, game: Option<LinkedGame>) -> Screenless {
        self.app = self.app.with_game(game);
        self
    }

    fn use_a_terminal(&mut self, shell: Shell, lines: &[String]) -> Result<(), String> {
        let name = shell.name.clone();
        self.app
            .use_terminals(Terminals::with_shells(Shells::of(vec![shell])));
        self.wait_for_the_shell(&name)?;
        for line in lines {
            let current = self.app.terminals().current();
            let session = current.and_then(|tab| tab.session());
            let session = session.ok_or(format!("{name} did not start"))?;
            session.write(format!("{line}\r").into_bytes());
            self.wait_for_the_shell(&name)?;
        }
        Ok(())
    }

    fn wait_for_the_shell(&mut self, name: &str) -> Result<(), String> {
        let text = |app: &EditorApp| {
            let current = app.terminals().current();
            current.map_or_else(String::new, |tab| tab.screen().text())
        };
        let start = Instant::now();
        let (mut before, mut quiet_since) = (text(&self.app), start);
        while start.elapsed() < LONGEST_WAIT_FOR_A_SHELL {
            self.frame(Vec::new());
            std::thread::sleep(BETWEEN_LOOKS);
            let now = text(&self.app);
            if now != before {
                (before, quiet_since) = (now, Instant::now());
            } else if !now.trim().is_empty() && quiet_since.elapsed() > QUIET_SHELL {
                return Ok(());
            }
        }
        Err(format!("{name} never stopped writing, or wrote nothing"))
    }

    fn right_click_the_selected(&mut self) -> Result<(), String> {
        let place = || {
            let Some(Target::Object(id)) = self.app.selected() else {
                return None;
            };
            let (low, high) = self.app.project()?.source()?.extent(id)?;
            let middle = [0, 1, 2].map(|axis| f64::midpoint(low[axis], high[axis]));
            let sight = self.app.view().sight()?;
            sight.point(middle).filter(|at| sight.place.contains(*at))
        };
        let pos = place().ok_or("the selected object is not in the 3D view")?;
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        for _ in 0..FRAMES {
            self.frame(Vec::new());
        }
        Ok(())
    }

    fn play(&mut self, ticks: u64) -> Result<(), String> {
        self.app.play_from(PICTURE_SEED)?;
        for _ in 0..ticks + u64::from(FRAMES) {
            self.frame(Vec::new());
            let play = self.app.play().ok_or("the game stopped by itself")?;
            if play.ticks() >= ticks {
                return Ok(());
            }
        }
        Err(format!("the game did not reach tick {ticks}"))
    }

    pub fn app(&self) -> &EditorApp {
        &self.app
    }

    pub fn app_mut(&mut self) -> &mut EditorApp {
        &mut self.app
    }

    pub fn resize(&mut self, size: (u32, u32)) {
        self.size = size;
    }

    pub fn ask_to_close(&mut self) {
        self.closing = true;
    }

    pub fn set_scale(&self, pixels_per_point: f32) {
        self.context.set_pixels_per_point(pixels_per_point);
    }

    pub fn set_frame_seconds(&mut self, seconds: f64) {
        self.frame_seconds = seconds;
    }

    pub fn do_not_wait_for_small_pictures(&mut self) {
        self.waits = false;
    }

    pub fn copied(&self) -> Option<&str> {
        self.copied.as_deref()
    }

    pub fn visited(&self) -> Option<&str> {
        self.visited.as_deref()
    }

    pub fn frame(&mut self, events: Vec<Event>) -> ViewportOutput {
        if self.waits {
            self.app.browser().pictures().wait();
            self.app.wait_for_assets();
            self.app.wait_for_the_look_at_the_light();
        }
        let (width, height) = self.size;
        let scale = self.context.pixels_per_point();
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(width as f32, height as f32) / scale,
            )),
            max_texture_side: Some(largest_side(&self.graphics.device) as usize),
            time: Some(self.time),
            focused: !events.contains(&Event::WindowFocused(false)),
            events,
            ..RawInput::default()
        };
        if std::mem::take(&mut self.closing) {
            let window = input.viewports.entry(ViewportId::ROOT).or_default();
            window.events.push(ViewportEvent::Close);
        }
        self.time += self.frame_seconds;
        let app = &mut self.app;
        let mut output = self.context.run_ui(input, |ui| app.show(ui));
        let panels = &self.graphics.panels;
        let mut renderer = panels.renderer.write();
        for (id, changes) in output.textures_delta.set.drain() {
            for change in changes {
                renderer.update_texture(&panels.device, &panels.queue, id, &change);
            }
        }
        for id in output.textures_delta.free.drain() {
            renderer.free_texture(&id);
        }
        for command in &output.platform_output.commands {
            match command {
                OutputCommand::CopyText(text) => self.copied = Some(text.clone()),
                OutputCommand::OpenUrl(address) => self.visited = Some(address.url.clone()),
                _ => {}
            }
        }
        self.shapes = output.shapes;
        output
            .viewport_output
            .remove(&ViewportId::ROOT)
            .expect("egui always answers for the main window")
    }

    pub fn picture(&self) -> Result<Image, String> {
        read_back(&self.graphics.device, &self.paint())
    }

    pub fn texts(&self) -> Vec<ShownText> {
        fn read(shape: &Shape, inside: Rect, texts: &mut Vec<ShownText>) {
            match shape {
                Shape::Rect(cover) if cover.fill != Color32::TRANSPARENT => {
                    let cover = cover.rect.intersect(inside);
                    texts.retain(|text| !cover.contains(text.place.center()));
                }
                Shape::Vec(shapes) => shapes.iter().for_each(|shape| read(shape, inside, texts)),
                Shape::Text(text) => {
                    for section in &text.galley.job.sections {
                        let own = match section.format.color {
                            Color32::PLACEHOLDER => text.fallback_color,
                            color => color,
                        };
                        let color = text.override_text_color.unwrap_or(own);
                        texts.push(ShownText {
                            text: text.galley.text().to_string(),
                            place: text.visual_bounding_rect().intersect(inside),
                            color: color.gamma_multiply(text.opacity_factor),
                            font: section.format.font_id.clone(),
                        });
                    }
                }
                _ => {}
            }
        }
        let mut texts = Vec::new();
        for clipped in &self.shapes {
            read(&clipped.shape, clipped.clip_rect, &mut texts);
        }
        texts.retain(|text| text.place.is_positive() && !text.text.trim().is_empty());
        texts
    }

    pub fn cut_texts(&self) -> Vec<String> {
        fn texts(shape: &Shape, cut: &mut Vec<String>) {
            match shape {
                Shape::Vec(shapes) => shapes.iter().for_each(|shape| texts(shape, cut)),
                Shape::Text(text) if text.galley.elided => cut.push(text.galley.text().to_string()),
                _ => {}
            }
        }
        let mut cut = Vec::new();
        for clipped in &self.shapes {
            texts(&clipped.shape, &mut cut);
        }
        cut
    }

    pub fn finish(&self) -> Result<(), String> {
        self.paint();
        wait(&self.graphics.device)
    }

    fn paint(&self) -> wgpu::Texture {
        let panels = &self.graphics.panels;
        let (device, queue) = (&panels.device, &panels.queue);
        let (width, height) = self.size;
        let scale = self.context.pixels_per_point();
        let triangles = self.context.tessellate(self.shapes.clone(), scale);
        let screen = ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point: scale,
        };
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("editor picture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut renderer = panels.renderer.write();
        let mut commands =
            renderer.update_buffers(device, queue, &mut encoder, &triangles, &screen);
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("editor picture"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..wgpu::RenderPassDescriptor::default()
                })
                .forget_lifetime();
            renderer.render(&mut pass, &triangles, &screen);
        }
        commands.push(encoder.finish());
        queue.submit(commands);
        target
    }
}

fn wait(graphics: &GraphicsDevice) -> Result<(), String> {
    graphics
        .device()
        .poll(wgpu::PollType::wait_indefinitely())
        .map(|_| ())
        .map_err(|error| format!("the picture was not finished: {error}"))
}

fn read_back(graphics: &GraphicsDevice, texture: &wgpu::Texture) -> Result<Image, String> {
    let device = graphics.device();
    let size = texture.size();
    let row = size.width * BYTES_A_PIXEL;
    let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("editor picture"),
        size: u64::from(padded) * u64::from(size.height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: None,
            },
        },
        size,
    );
    graphics.queue().submit([encoder.finish()]);
    let (tell, told) = std::sync::mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, .., move |result| {
        let _ = tell.send(result);
    });
    wait(graphics)?;
    told.recv()
        .map_err(|error| error.to_string())?
        .map_err(|error| format!("the picture cannot be read: {error}"))?;
    let bytes = buffer
        .get_mapped_range(..)
        .map_err(|error| format!("the picture cannot be read: {error}"))?;
    let pixels = bytes
        .chunks(padded as usize)
        .flat_map(|line| &line[..row as usize])
        .copied()
        .collect();
    Image::new(size.width, size.height, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Canvas;
    use tickora_render::AdapterChoice;

    #[test]
    fn a_canvas_that_is_gone_leaves_no_texture_behind() {
        let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
        let screenless = Screenless::new(&graphics, LayoutFile::none(), None, (640, 360)).unwrap();
        let panels = &screenless.graphics.panels;
        let canvas = Canvas::new(&screenless.graphics, (64, 64)).unwrap();
        let texture = canvas.texture();
        assert!(panels.renderer.read().texture(&texture).is_some());
        drop(canvas);
        assert!(panels.renderer.read().texture(&texture).is_none());
    }
}
