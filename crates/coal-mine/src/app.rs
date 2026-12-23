use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use coal_mine::measure;
use coal_mine::options::Options;
use coal_mine::pacing::Limiter;
use coal_mine::play::{Action, KeyInput, Play};
use coal_mine::settings::{self, Config, Overrides, Settings};
use tickora_mine::look;
use tickora_render::{AdapterChoice, Presented, Renderer, WindowSurface};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::PhysicalKey;
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

use crate::audio::Audio;

const TITLE: &str = "EL CHIFL\u{d3}N DEL DIABLO";
const MEASURE_PATIENCE: f64 = 30.0;

struct Graphics {
    surface: WindowSurface,
    renderer: Renderer,
    window: Arc<Window>,
}

#[derive(Default)]
struct Measure {
    created: Option<Instant>,
    first: Option<Instant>,
    last: Option<Instant>,
    advance_ms: f64,
    scene_ms: f64,
    frames: Vec<measure::Frame>,
}

pub struct App {
    options: Options,
    play: Play,
    audio: Audio,
    last: Instant,
    measure: Measure,
    limiter: Limiter,
    graphics: Option<Graphics>,
    pub error: Option<String>,
}

impl App {
    pub fn new(options: Options, seed: u64, path: PathBuf) -> Self {
        let mut play = Play::with_config(seed, config(&options));
        if options.measure.is_some() {
            play.never_pause();
        }
        if options.opens_menu() {
            play.open_menu();
        }
        println!("session {}", path.display());
        play.record_to(path);
        App {
            audio: Audio::open(options.mute && options.measure.is_some()),
            options,
            play,
            last: Instant::now(),
            measure: Measure::default(),
            limiter: Limiter::default(),
            graphics: None,
            error: None,
        }
    }

    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<Graphics, String> {
        let (width, height) = self.options.window_size();
        let attributes = Window::default_attributes()
            .with_title(TITLE)
            .with_inner_size(PhysicalSize::new(width, height))
            .with_fullscreen(self.fullscreen());
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| format!("cannot open a window: {e}"))?,
        );
        let size = window.inner_size();
        let (renderer, mut surface) = Renderer::for_window(
            window.clone(),
            size.width,
            size.height,
            self.vsync(),
            AdapterChoice::from_env()?,
        )?;
        let info = renderer.info();
        self.play
            .set_adapter(format!("{} ({})", info.name, info.backend));
        if let Some((width, height)) = surface.size() {
            self.play.resize(width, height);
            let (mut everything, _) = self.play.picture(width, height);
            look::stock(&mut everything);
            renderer.preload_window(&mut surface, &everything, &self.play.display())?;
        }
        self.last = Instant::now();
        Ok(Graphics {
            surface,
            renderer,
            window,
        })
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: String) {
        self.error = Some(error);
        event_loop.exit();
    }

    fn grab(&mut self) {
        let Some(graphics) = &self.graphics else {
            return;
        };
        if self.play.grabbed() || !self.play.wants_mouse() || self.options.measure.is_some() {
            return;
        }
        let window = &graphics.window;
        let grabbed = window
            .set_cursor_grab(CursorGrabMode::Locked)
            .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
        match grabbed {
            Ok(()) => {
                window.set_cursor_visible(false);
                self.play.set_grabbed(true);
            }
            Err(error) => eprintln!("cannot grab the mouse: {error}"),
        }
    }

    fn ungrab(&mut self) {
        if let Some(graphics) = &self.graphics {
            let _ = graphics.window.set_cursor_grab(CursorGrabMode::None);
            graphics.window.set_cursor_visible(true);
        }
        self.play.set_grabbed(false);
    }

    fn set_focus(&mut self, focused: bool) {
        if !focused {
            self.ungrab();
        }
        self.last = Instant::now();
        if self.play.focus(focused) {
            self.grab();
        }
        self.quieten_if_paused();
    }

    fn quieten_if_paused(&mut self) {
        if !self.play.running() {
            self.audio.pause();
        }
    }

    fn keyboard(&mut self, event_loop: &ActiveEventLoop, event: KeyEvent, synthetic: bool) {
        let PhysicalKey::Code(code) = event.physical_key else {
            return;
        };
        let action = self.play.key(KeyInput {
            code,
            pressed: event.state == ElementState::Pressed,
            repeat: event.repeat,
            synthetic,
        });
        self.act(event_loop, action);
    }

    fn act(&mut self, event_loop: &ActiveEventLoop, action: Action) {
        match action {
            Action::Stay => {}
            Action::ReleaseMouse => self.ungrab(),
            Action::TakeMouse => self.grab(),
            Action::Quit => event_loop.exit(),
        }
        self.quieten_if_paused();
        self.apply();
    }

    fn fullscreen(&self) -> Option<Fullscreen> {
        self.play
            .settings()
            .fullscreen
            .then_some(Fullscreen::Borderless(None))
    }

    fn vsync(&self) -> bool {
        self.play.settings().vsync && self.options.measure.is_none()
    }

    fn apply(&mut self) {
        self.audio.set_gain(self.play.settings().gain());
        let vsync = self.vsync();
        let wanted = self.fullscreen();
        if let Some(graphics) = &mut self.graphics {
            graphics.renderer.set_vsync(&mut graphics.surface, vsync);
            if graphics.window.fullscreen().is_some() != wanted.is_some() {
                graphics.window.set_fullscreen(wanted);
            }
        }
        if !self.play.wants_mouse() && self.play.grabbed() {
            self.ungrab();
        }
    }

    fn pointer(&mut self, x: f64, y: f64) {
        let Some(graphics) = &self.graphics else {
            return;
        };
        let window = graphics.window.inner_size();
        let Some((width, height)) = graphics.surface.size() else {
            return;
        };
        if window.width > 0 && window.height > 0 {
            self.play.pointer(
                x * f64::from(width) / f64::from(window.width),
                y * f64::from(height) / f64::from(window.height),
            );
        }
    }

    fn acquire(&mut self, event_loop: &ActiveEventLoop) -> bool {
        let Some(graphics) = &mut self.graphics else {
            return true;
        };
        match graphics.renderer.acquire(&mut graphics.surface) {
            Ok(_) => true,
            Err(error) => {
                self.fail(event_loop, error);
                false
            }
        }
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        if !self.acquire(event_loop) {
            return;
        }
        let now = Instant::now();
        let elapsed = now.duration_since(self.last);
        self.last = now;
        self.play.frame_time(elapsed);
        let audio = &mut self.audio;
        self.play
            .advance(elapsed, |mine, restarted| audio.tick(mine, restarted));
        self.measure.advance_ms = now.elapsed().as_secs_f64() * 1000.0;
        if !self.play.wants_mouse() && self.play.grabbed() {
            self.ungrab();
        }
        let Some(graphics) = &mut self.graphics else {
            return;
        };
        let Some((width, height)) = graphics.surface.size() else {
            return;
        };
        self.play.resize(width, height);
        let picturing = Instant::now();
        let (scene, overlay) = self.play.picture(width, height);
        self.measure.scene_ms = picturing.elapsed().as_secs_f64() * 1000.0;
        let presented = graphics.renderer.present3(
            &mut graphics.surface,
            &scene,
            &scene.camera,
            self.play.view_mode(),
            &self.play.display(),
            &overlay,
        );
        match presented {
            Ok(Presented::Shown) => {
                self.count_frame(event_loop);
                if !event_loop.exiting() {
                    self.acquire(event_loop);
                }
            }
            Ok(Presented::Skipped) => std::thread::sleep(Duration::from_millis(4)),
            Err(error) => self.fail(event_loop, error),
        }
    }

    fn count_frame(&mut self, event_loop: &ActiveEventLoop) {
        let Some(seconds) = self.options.measure else {
            return;
        };
        let now = Instant::now();
        let first = *self.measure.first.get_or_insert(now);
        if let (Some(last), Some(graphics)) = (self.measure.last, &self.graphics) {
            self.measure.frames.push(measure::Frame {
                at_s: now.duration_since(first).as_secs_f64(),
                total_ms: now.duration_since(last).as_secs_f64() * 1000.0,
                advance_ms: self.measure.advance_ms,
                scene_ms: self.measure.scene_ms,
                cost: graphics.surface.cost(),
            });
        }
        self.measure.last = Some(now);
        if now.duration_since(first).as_secs_f64() >= seconds {
            if let Some(graphics) = &self.graphics {
                let milliseconds: Vec<f64> = self
                    .measure
                    .frames
                    .iter()
                    .map(|frame| frame.total_ms)
                    .collect();
                print!(
                    "{}{}",
                    measure::report(
                        graphics.renderer.info(),
                        graphics.surface.size().unwrap_or_default(),
                        &milliseconds,
                    ),
                    measure::breakdown(&self.measure.frames)
                );
            }
            event_loop.exit();
        }
    }
}

fn config(options: &Options) -> Config {
    let overrides = Overrides {
        sensitivity: options.sensitivity,
        mute: options.mute,
        windowed: options.size.is_some(),
    };
    if options.measure.is_some() {
        return Config::new(Settings::default(), overrides, None);
    }
    let path = PathBuf::from(settings::FILE);
    let (stored, messages) = settings::load(&path);
    for message in messages {
        eprintln!("{message}");
    }
    Config::new(stored, overrides, Some(path))
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.graphics.is_some() {
            return;
        }
        match self.open(event_loop) {
            Ok(graphics) => {
                let focused = graphics.window.has_focus();
                if let Some((width, height)) = graphics.surface.size() {
                    self.play.resize(width, height);
                }
                self.graphics = Some(graphics);
                self.apply();
                self.last = Instant::now();
                self.measure.created = Some(Instant::now());
                if focused {
                    self.set_focus(true);
                }
            }
            Err(error) => self.fail(event_loop, error),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(graphics) = &mut self.graphics {
                    graphics
                        .renderer
                        .resize(&mut graphics.surface, size.width, size.height);
                    if let Some((width, height)) = graphics.surface.size() {
                        self.play.resize(width, height);
                    }
                }
            }
            WindowEvent::Focused(focused) => self.set_focus(focused),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => self.keyboard(event_loop, event, is_synthetic),
            WindowEvent::CursorMoved { position, .. } => self.pointer(position.x, position.y),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let action = self.play.click();
                self.act(event_loop, action);
            }
            WindowEvent::RedrawRequested => self.frame(event_loop),
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event {
            self.play.mouse(delta.0, delta.1);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.play.save_if_due(Instant::now());
        if let (Some(seconds), Some(created)) = (self.options.measure, self.measure.created)
            && created.elapsed().as_secs_f64() > seconds + MEASURE_PATIENCE
        {
            self.fail(
                event_loop,
                "the window showed too few frames to measure".to_string(),
            );
        }
        let limit = self.play.settings().frame_limit;
        let Some(graphics) = &self.graphics else {
            return;
        };
        if graphics.surface.size().is_none() {
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + Duration::from_millis(50),
            ));
        } else if let Some(due) = self.limiter.wait(Instant::now(), limit) {
            event_loop.set_control_flow(ControlFlow::WaitUntil(due));
        } else {
            event_loop.set_control_flow(ControlFlow::Poll);
            graphics.window.request_redraw();
        }
    }
}
