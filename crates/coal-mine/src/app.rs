use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use coal_mine::measure;
use coal_mine::options::Options;
use coal_mine::play::{Action, KeyInput, Play};
use tickora_render::{AdapterChoice, Display, Presented, Renderer, ViewMode, WindowSurface};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::PhysicalKey;
use winit::window::{CursorGrabMode, Window, WindowId};

use crate::audio::Audio;

const TITLE: &str = "Coal mine - Tickora";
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
    milliseconds: Vec<f64>,
}

pub struct App {
    options: Options,
    play: Play,
    audio: Audio,
    last: Instant,
    measure: Measure,
    graphics: Option<Graphics>,
    pub error: Option<String>,
}

impl App {
    pub fn new(options: Options, seed: u64, path: PathBuf) -> Self {
        let mut play = Play::new(seed, options.sensitivity);
        if options.measure.is_some() {
            play.never_pause();
        }
        println!("session {}", path.display());
        play.record_to(path);
        App {
            audio: Audio::open(options.mute),
            options,
            play,
            last: Instant::now(),
            measure: Measure::default(),
            graphics: None,
            error: None,
        }
    }

    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<Graphics, String> {
        let (width, height) = self.options.size;
        let attributes = Window::default_attributes()
            .with_title(TITLE)
            .with_inner_size(PhysicalSize::new(width, height));
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| format!("cannot open a window: {e}"))?,
        );
        let size = window.inner_size();
        let (renderer, surface) = Renderer::for_window(
            window.clone(),
            size.width,
            size.height,
            self.options.measure.is_none(),
            AdapterChoice::from_env()?,
        )?;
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
        if self.play.grabbed() || self.options.measure.is_some() {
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
        match action {
            Action::Stay => {}
            Action::ReleaseMouse => self.ungrab(),
            Action::TakeMouse => self.grab(),
            Action::Quit => event_loop.exit(),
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
        let audio = &mut self.audio;
        self.play
            .advance(elapsed, |mine, restarted| audio.tick(mine, restarted));
        let Some(graphics) = &mut self.graphics else {
            return;
        };
        let Some((width, height)) = graphics.surface.size() else {
            return;
        };
        let (scene, overlay) = self.play.picture(width, height);
        let presented = graphics.renderer.present3(
            &mut graphics.surface,
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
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
        if let Some(last) = self.measure.last {
            let interval = now.duration_since(last).as_secs_f64() * 1000.0;
            self.measure.milliseconds.push(interval);
        }
        self.measure.last = Some(now);
        let first = *self.measure.first.get_or_insert(now);
        if now.duration_since(first).as_secs_f64() >= seconds {
            if let Some(graphics) = &self.graphics {
                print!(
                    "{}",
                    measure::report(
                        graphics.renderer.info(),
                        graphics.surface.size().unwrap_or_default(),
                        &self.measure.milliseconds,
                    )
                );
            }
            event_loop.exit();
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.graphics.is_some() {
            return;
        }
        match self.open(event_loop) {
            Ok(graphics) => {
                let focused = graphics.window.has_focus();
                self.graphics = Some(graphics);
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
                }
            }
            WindowEvent::Focused(focused) => self.set_focus(focused),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => self.keyboard(event_loop, event, is_synthetic),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if !self.play.running() {
                    self.play.resume();
                }
                self.grab();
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
        let Some(graphics) = &self.graphics else {
            return;
        };
        if graphics.surface.size().is_none() {
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + Duration::from_millis(50),
            ));
        } else {
            event_loop.set_control_flow(ControlFlow::Poll);
            graphics.window.request_redraw();
        }
    }
}
