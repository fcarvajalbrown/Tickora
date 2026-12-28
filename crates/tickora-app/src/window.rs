use std::path::PathBuf;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use tickora_render::{AdapterChoice, Presented, Renderer, WindowSurface};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::PhysicalKey;
use winit::window::{CursorGrabMode, Fullscreen, Icon, Window, WindowId};

use crate::canvas::Canvas;
use crate::controllers::Controllers;
use crate::game::{Action, ButtonInput, Game, KeyInput};
use crate::leash::Leash;
use crate::loading::{Parts, Waiting};
use crate::measure;
use crate::options::Options;
use crate::pacing::Limiter;
use crate::refusals::{Answer, Refusals};
use crate::report::{no_graphics, note, tell};
use crate::running::Running;

const MEASURE_PATIENCE: f64 = 30.0;
const WITHOUT_A_PICTURE: Duration = Duration::from_millis(4);
#[cfg(windows)]
const ICON_IN_THE_PROGRAM: u16 = 1;

struct Graphics {
    surface: WindowSurface,
    renderer: Renderer,
    window: Arc<Window>,
}

struct Loading {
    since: Instant,
    reader: Option<JoinHandle<()>>,
    parts: Option<Parts>,
}

impl Loading {
    fn begin(read_ahead: fn()) -> Loading {
        Loading {
            since: Instant::now(),
            reader: Some(thread::spawn(read_ahead)),
            parts: None,
        }
    }

    fn waiting(&self) -> Waiting {
        Waiting::begun(self.since, self.parts.as_ref().map(Parts::loaded))
    }

    fn is_reading(&mut self) -> bool {
        if self.reader.as_ref().is_some_and(|it| !it.is_finished()) {
            return true;
        }
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        false
    }
}

#[cfg(windows)]
fn icon() -> Option<Icon> {
    use winit::platform::windows::IconExtWindows;

    Icon::from_resource(ICON_IN_THE_PROGRAM, None).ok()
}

#[cfg(not(windows))]
fn icon() -> Option<Icon> {
    None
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

pub struct App<G: Game> {
    options: Options,
    running: Running<G>,
    last: Instant,
    measure: Measure,
    limiter: Limiter,
    refusals: Refusals,
    controllers: Controllers,
    leash: Leash,
    waits_behind: bool,
    graphics: Option<Graphics>,
    loading: Option<Loading>,
    pub error: Option<String>,
}

impl<G: Game> App<G> {
    pub fn new(options: Options, seed: u64, path: PathBuf, leash: Leash) -> Result<Self, String> {
        let mut running = Running::<G>::start(seed, &options)?;
        println!("session {}", path.display());
        note(format!("session {}", path.display()));
        running.game_mut().stage_mut().record_to(path);
        running.open_sound();
        let waits_behind = options.in_background;
        Ok(App {
            options,
            running,
            last: Instant::now(),
            measure: Measure::default(),
            limiter: Limiter::default(),
            refusals: Refusals::default(),
            controllers: Controllers::open(),
            leash,
            waits_behind,
            graphics: None,
            loading: None,
            error: None,
        })
    }

    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<Graphics, String> {
        let (width, height) = self.options.window_size();
        let attributes = Window::default_attributes()
            .with_title(G::TITLE)
            .with_window_icon(icon())
            .with_inner_size(PhysicalSize::new(width, height))
            .with_active(!self.waits_behind)
            .with_visible(false)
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
        )
        .map_err(no_graphics)?;
        let info = renderer.info();
        note(format!("adapter {} ({})", info.name, info.backend));
        self.running
            .game_mut()
            .stage_mut()
            .set_adapter(format!("{} ({})", info.name, info.backend));
        self.running.game_mut().meets(info);
        let loading = Loading::begin(G::read_ahead);
        present_waiting(&self.running, &renderer, &mut surface, loading.waiting())?;
        self.loading = Some(loading);
        window.set_visible(true);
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

    fn come_to_the_front(&self) {
        if let Some(graphics) = &self.graphics {
            graphics.window.set_minimized(false);
            graphics.window.focus_window();
        }
    }

    fn grab(&mut self) {
        let Some(graphics) = &self.graphics else {
            return;
        };
        let window = &graphics.window;
        let grabbed = window
            .set_cursor_grab(CursorGrabMode::Locked)
            .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
        match grabbed {
            Ok(()) => {
                window.set_cursor_visible(false);
                self.running.hold_mouse(true);
            }
            Err(error) => tell(format!("cannot grab the mouse: {error}")),
        }
    }

    fn ungrab(&mut self) {
        if let Some(graphics) = &self.graphics {
            let _ = graphics.window.set_cursor_grab(CursorGrabMode::None);
            graphics.window.set_cursor_visible(true);
        }
        self.running.hold_mouse(false);
    }

    fn set_focus(&mut self, focused: bool) {
        self.last = Instant::now();
        let action = self.running.focus(focused);
        self.hold(action);
        if focused && std::mem::take(&mut self.waits_behind) {
            self.apply();
        }
    }

    fn hold(&mut self, action: Action) {
        match action {
            Action::TakeMouse => self.grab(),
            Action::ReleaseMouse => self.ungrab(),
            Action::Stay | Action::Quit => {}
        }
    }

    fn keyboard(&mut self, event_loop: &ActiveEventLoop, event: KeyEvent, synthetic: bool) {
        let PhysicalKey::Code(code) = event.physical_key else {
            return;
        };
        let action = self.running.key(KeyInput {
            code,
            pressed: event.state == ElementState::Pressed,
            repeat: event.repeat,
            synthetic,
        });
        self.act(event_loop, action);
    }

    fn act(&mut self, event_loop: &ActiveEventLoop, action: Action) {
        self.hold(action);
        if action == Action::Quit {
            event_loop.exit();
        }
        self.apply();
    }

    fn fullscreen(&self) -> Option<Fullscreen> {
        let wants_it = self.running.game().preferences().fullscreen;
        (wants_it && !self.waits_behind).then_some(Fullscreen::Borderless(None))
    }

    fn vsync(&self) -> bool {
        self.running.game().preferences().vsync && self.options.measure.is_none()
    }

    fn apply(&mut self) {
        let vsync = self.vsync();
        let wanted = self.fullscreen();
        if let Some(graphics) = &mut self.graphics {
            graphics.renderer.set_vsync(&mut graphics.surface, vsync);
            if graphics.window.fullscreen().is_some() != wanted.is_some() {
                graphics.window.set_fullscreen(wanted);
            }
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
            self.running.pointer(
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

    fn go_on_loading(&mut self) -> Result<(), String> {
        let (Some(loading), Some(graphics)) = (&mut self.loading, &mut self.graphics) else {
            return Ok(());
        };
        let Graphics {
            surface, renderer, ..
        } = graphics;
        self.controllers.poll();
        let shown = present_waiting(&self.running, renderer, surface, loading.waiting())?;
        let is_reading = loading.is_reading();
        if is_reading || shown == Presented::Skipped {
            thread::sleep(WITHOUT_A_PICTURE);
        }
        let Some((width, height)) = surface.size() else {
            return Ok(());
        };
        if is_reading {
            return Ok(());
        }
        let parts = loading
            .parts
            .get_or_insert_with(|| Parts::of(self.running.everything(width, height)));
        if let Some(part) = parts.with_more() {
            let sent = renderer.preload_window(surface, &part.scene, &part.display);
            let Err(reason) = sent else {
                return Ok(());
            };
            note(format!("the first picture was refused: {reason}"));
        }
        self.loading = None;
        self.last = Instant::now();
        self.measure.created = Some(self.last);
        Ok(())
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        if self.loading.is_some() {
            if let Err(error) = self.go_on_loading() {
                self.fail(event_loop, error);
            }
            return;
        }
        if !self.acquire(event_loop) {
            return;
        }
        for (id, event) in self.controllers.poll() {
            let action = self.running.pad(id, event);
            self.act(event_loop, action);
        }
        if event_loop.exiting() {
            return;
        }
        let now = Instant::now();
        let elapsed = now.duration_since(self.last);
        self.last = now;
        let action = self.running.frame(elapsed);
        self.measure.advance_ms = now.elapsed().as_secs_f64() * 1000.0;
        self.hold(action);
        let Some(graphics) = &mut self.graphics else {
            return;
        };
        let Some((width, height)) = graphics.surface.size() else {
            return;
        };
        if load(&mut self.running, &graphics.renderer, &mut graphics.surface) {
            self.last = Instant::now();
        }
        let picturing = Instant::now();
        let picture = self.running.draw(width, height);
        self.measure.scene_ms = picturing.elapsed().as_secs_f64() * 1000.0;
        let presented = graphics.renderer.present3(
            &mut graphics.surface,
            &picture.scene,
            &picture.scene.camera,
            picture.view,
            &picture.display,
            &picture.overlay,
        );
        match presented {
            Ok(Presented::Shown) => {
                self.refusals.accepted();
                self.count_frame(event_loop);
                if !event_loop.exiting() {
                    self.acquire(event_loop);
                }
            }
            Ok(Presented::Skipped) => std::thread::sleep(WITHOUT_A_PICTURE),
            Err(reason) => self.refused(event_loop, &reason),
        }
    }

    fn refused(&mut self, event_loop: &ActiveEventLoop, reason: &str) {
        let place = format!("in tick {}: {reason}", self.running.game().stage().ticks());
        match self.refusals.refused(Instant::now()) {
            Answer::Tell => tell(format!("a picture was refused {place}")),
            Answer::Note => note(format!("a picture was refused {place}")),
            Answer::Wait => {}
            Answer::GiveUp => {
                self.fail(event_loop, format!("The pictures were refused {place}"));
                return;
            }
        }
        std::thread::sleep(WITHOUT_A_PICTURE);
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

fn present_waiting<G: Game>(
    running: &Running<G>,
    renderer: &Renderer,
    surface: &mut WindowSurface,
    waiting: Waiting,
) -> Result<Presented, String> {
    let Some((width, height)) = surface.size() else {
        return Ok(Presented::Skipped);
    };
    let mut canvas = Canvas::new(width, height);
    running.game().waiting(&mut canvas, &waiting);
    renderer.present_flat(surface, &canvas.rects)
}

fn is_for_a_game_on_screen(event: &WindowEvent) -> bool {
    matches!(
        event,
        WindowEvent::KeyboardInput { .. }
            | WindowEvent::MouseInput { .. }
            | WindowEvent::MouseWheel { .. }
    )
}

fn load<G: Game>(
    running: &mut Running<G>,
    renderer: &Renderer,
    surface: &mut WindowSurface,
) -> bool {
    let size = surface.size();
    let Some(everything) = size.and_then(|(width, height)| running.to_load(width, height)) else {
        return false;
    };
    let loaded = renderer.preload_window(surface, &everything.scene, &everything.display);
    if let Err(reason) = loaded {
        note(format!("the first picture was refused: {reason}"));
    }
    true
}

fn heard_from_the_mouse<G: Game>(running: &mut Running<G>, event: &WindowEvent) -> Option<Action> {
    match *event {
        WindowEvent::MouseInput { state, button, .. } => Some(running.button(ButtonInput {
            button,
            pressed: state == ElementState::Pressed,
        })),
        WindowEvent::MouseWheel { delta, .. } => {
            running.wheel(delta);
            None
        }
        _ => None,
    }
}

impl<G: Game> ApplicationHandler for App<G> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.graphics.is_some() {
            return;
        }
        match self.open(event_loop) {
            Ok(graphics) => {
                let focused = graphics.window.has_focus();
                if let Some((width, height)) = graphics.surface.size() {
                    self.running.game_mut().stage_mut().resize(width, height);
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
        if self.loading.is_some() && is_for_a_game_on_screen(&event) {
            return;
        }
        match event {
            WindowEvent::CloseRequested if self.loading.is_some() => event_loop.exit(),
            WindowEvent::CloseRequested => {
                let action = self.running.close();
                if action != Action::Quit {
                    self.come_to_the_front();
                }
                self.act(event_loop, action);
            }
            WindowEvent::Resized(size) => {
                if let Some(graphics) = &mut self.graphics {
                    graphics
                        .renderer
                        .resize(&mut graphics.surface, size.width, size.height);
                    if let Some((width, height)) = graphics.surface.size() {
                        self.running.game_mut().stage_mut().resize(width, height);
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
            WindowEvent::RedrawRequested => self.frame(event_loop),
            other => {
                if let Some(action) = heard_from_the_mouse(&mut self.running, &other) {
                    self.act(event_loop, action);
                }
            }
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event {
            self.running.mouse(delta.0, delta.1);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.leash.is_let_go() {
            event_loop.exit();
            return;
        }
        self.running
            .game_mut()
            .stage_mut()
            .save_if_due(Instant::now());
        if let (Some(seconds), Some(created)) = (self.options.measure, self.measure.created)
            && created.elapsed().as_secs_f64() > seconds + MEASURE_PATIENCE
        {
            self.fail(
                event_loop,
                "the window showed too few frames to measure".to_string(),
            );
        }
        let limit = self.running.game().preferences().frame_limit;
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

#[cfg(test)]
mod tests {
    use winit::event::{MouseButton, MouseScrollDelta, TouchPhase};

    use super::*;
    use crate::toy::Toy;

    fn turn(delta: MouseScrollDelta) -> WindowEvent {
        WindowEvent::MouseWheel {
            device_id: DeviceId::dummy(),
            delta,
            phase: TouchPhase::Moved,
        }
    }

    #[test]
    fn the_window_hands_on_every_button_both_ways_and_the_wheel() {
        let mut running = Running::<Toy>::start(1, &Options::default()).unwrap();
        running.focus(true);
        let mut sent = Vec::new();
        for button in [
            MouseButton::Left,
            MouseButton::Right,
            MouseButton::Middle,
            MouseButton::Back,
            MouseButton::Forward,
            MouseButton::Other(9),
        ] {
            for state in [ElementState::Pressed, ElementState::Released] {
                let event = WindowEvent::MouseInput {
                    device_id: DeviceId::dummy(),
                    state,
                    button,
                };
                assert!(heard_from_the_mouse(&mut running, &event).is_some());
                sent.push(ButtonInput {
                    button,
                    pressed: state == ElementState::Pressed,
                });
            }
        }
        assert_eq!(running.game().buttons, sent);
        let event = turn(MouseScrollDelta::LineDelta(1.0, -2.0));
        assert_eq!(heard_from_the_mouse(&mut running, &event), None);
        assert_eq!(running.game_mut().wheel.take(), Some((1, -2)));
        running.focus(false);
        heard_from_the_mouse(&mut running, &event);
        assert_eq!(running.game_mut().wheel.take(), None);
    }
}
