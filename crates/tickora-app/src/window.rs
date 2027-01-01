use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tickora_render::{AdapterChoice, Presented, Renderer, WindowSurface};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::PhysicalKey;
use winit::window::{CursorGrabMode, Fullscreen, Icon, Window, WindowId};

use crate::comeback::{Comeback, Verdict};
use crate::controllers::Controllers;
use crate::crash;
use crate::game::{Action, ButtonInput, Game, KeyInput};
use crate::leash::Leash;
use crate::measure;
use crate::options::Options;
use crate::pacing::Limiter;
use crate::refusals::{Answer, Refusals};
use crate::report::{graphics_stopped, no_graphics, note, tell};
use crate::running::Running;
use crate::session::said;

const MEASURE_PATIENCE: f64 = 30.0;
const WITHOUT_A_PICTURE: Duration = Duration::from_millis(4);
const LOOKS_IN_THE_DARK: Duration = Duration::from_millis(50);
#[cfg(windows)]
const ICON_IN_THE_PROGRAM: u16 = 1;

struct Graphics {
    surface: WindowSurface,
    renderer: Renderer,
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
    window: Option<Arc<Window>>,
    adapter: AdapterChoice,
    comeback: Comeback,
    pub error: Option<String>,
    pub too_slow: Option<String>,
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
            window: None,
            adapter: AdapterChoice::Auto,
            comeback: Comeback::default(),
            error: None,
            too_slow: None,
        })
    }

    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<Arc<Window>, String> {
        self.adapter = AdapterChoice::from_env()?;
        let (width, height) = self.options.window_size();
        let attributes = Window::default_attributes()
            .with_title(G::TITLE)
            .with_window_icon(icon())
            .with_inner_size(PhysicalSize::new(width, height))
            .with_active(!self.waits_behind)
            .with_fullscreen(self.fullscreen());
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| format!("cannot open a window: {e}"))?,
        );
        self.graphics = Some(self.make_graphics(&window).map_err(no_graphics)?);
        Ok(window)
    }

    fn make_graphics(&mut self, window: &Arc<Window>) -> Result<Graphics, String> {
        let size = window.inner_size();
        let (renderer, mut surface) = Renderer::for_window(
            window.clone(),
            size.width,
            size.height,
            self.vsync(),
            self.adapter,
        )?;
        let info = renderer.info();
        note(format!("adapter {} ({})", info.name, info.backend));
        crash::drawn_by(info);
        self.running
            .game_mut()
            .stage_mut()
            .set_adapter(format!("{} ({})", info.name, info.backend));
        if let Some((width, height)) = surface.size() {
            let everything = self.running.everything(width, height);
            let loaded = renderer.graphics().unless_lost(|| {
                renderer.preload_window(&mut surface, &everything.scene, &everything.display)
            });
            if let Err(reason) = loaded {
                if renderer.loss().is_some() {
                    return Err(reason);
                }
                note(format!("the first picture was refused: {reason}"));
            }
        }
        self.last = Instant::now();
        Ok(Graphics { surface, renderer })
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: String) {
        self.error = Some(error);
        event_loop.exit();
    }

    fn lose_the_graphics(&mut self, event_loop: &ActiveEventLoop, error: String) {
        let kept = self.running.game_mut().keep_progress();
        self.fail(event_loop, graphics_stopped(&kept, error));
    }

    fn fail_to_draw(&mut self, event_loop: &ActiveEventLoop, error: String) {
        let loss = self.graphics.as_ref().and_then(|it| it.renderer.loss());
        if loss.is_some_and(|loss| loss.may_return) {
            self.go_dark(event_loop, error);
        } else {
            self.lose_the_graphics(event_loop, error);
        }
    }

    fn go_dark(&mut self, event_loop: &ActiveEventLoop, reason: String) {
        let action = self.running.lose_the_picture();
        self.hold(action);
        if let Some(graphics) = self.graphics.take() {
            if graphics.renderer.info().device_type != "cpu" {
                self.adapter = AdapterChoice::Hardware;
            }
            let _ = catch_unwind(AssertUnwindSafe(|| drop(graphics)));
        }
        self.measure.last = None;
        let tick = self.running.game().stage().ticks();
        tell(format!("{reason}, in tick {tick}"));
        if self.comeback.lost(Instant::now()) == Verdict::GiveUp {
            let often = format!("{reason}, again and again in a short time");
            self.lose_the_graphics(event_loop, often);
        }
    }

    fn come_back_if_due(&mut self, event_loop: &ActiveEventLoop) {
        if !self.comeback.is_due(Instant::now()) {
            return;
        }
        let Some(window) = self.window.clone() else {
            return;
        };
        let made = catch_unwind(AssertUnwindSafe(|| self.make_graphics(&window)));
        match made {
            Ok(Ok(graphics)) => self.come_back(graphics),
            Ok(Err(reason)) => {
                if self.comeback.failed(Instant::now()) == Verdict::GiveUp {
                    self.lose_the_graphics(event_loop, reason);
                }
            }
            Err(panic) => self.lose_the_graphics(event_loop, said(&*panic).to_string()),
        }
    }

    fn come_back(&mut self, graphics: Graphics) {
        let away = self.comeback.returned(Instant::now()).as_secs_f64();
        let tick = self.running.game().stage().ticks();
        tell(format!(
            "the graphics are back after {away:.1} seconds, in tick {tick}"
        ));
        if let Some((width, height)) = graphics.surface.size() {
            self.running.game_mut().stage_mut().resize(width, height);
        }
        self.graphics = Some(graphics);
        self.refusals.accepted();
        let action = self.running.has_a_picture_again();
        self.hold(action);
        self.apply();
        self.last = Instant::now();
    }

    fn hear_the_controllers(&mut self, event_loop: &ActiveEventLoop) {
        for (id, event) in self.controllers.poll() {
            let action = self.running.pad(id, event);
            self.act(event_loop, action);
        }
    }

    fn wait_in_the_dark(&mut self, event_loop: &ActiveEventLoop) {
        self.hear_the_controllers(event_loop);
        self.come_back_if_due(event_loop);
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + LOOKS_IN_THE_DARK));
    }

    fn grab(&mut self) {
        let Some(window) = &self.window else {
            return;
        };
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
        if let Some(window) = &self.window {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
            window.set_cursor_visible(true);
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
        if let (ElementState::Pressed, false, Some(text)) = (event.state, synthetic, &event.text) {
            self.running.text(text);
        }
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
        }
        if let Some(window) = &self.window
            && window.fullscreen().is_some() != wanted.is_some()
        {
            window.set_fullscreen(wanted);
        }
    }

    fn pointer(&mut self, x: f64, y: f64) {
        let (Some(graphics), Some(window)) = (&self.graphics, &self.window) else {
            return;
        };
        let window = window.inner_size();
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
            return false;
        };
        let device = graphics.renderer.graphics();
        match device.unless_lost(|| graphics.renderer.acquire(&mut graphics.surface)) {
            Ok(_) => true,
            Err(error) => {
                self.fail_to_draw(event_loop, error);
                false
            }
        }
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        if !self.acquire(event_loop) {
            return;
        }
        self.hear_the_controllers(event_loop);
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
        let picturing = Instant::now();
        let picture = self.running.draw(width, height);
        self.measure.scene_ms = picturing.elapsed().as_secs_f64() * 1000.0;
        let presented = graphics.renderer.graphics().unless_lost(|| {
            graphics.renderer.present3(
                &mut graphics.surface,
                &picture.scene,
                &picture.scene.camera,
                picture.view,
                &picture.display,
                &picture.overlay,
            )
        });
        match presented {
            Ok(Presented::Shown) => {
                self.refusals.accepted();
                self.count_frame(event_loop);
                if !event_loop.exiting() {
                    self.acquire(event_loop);
                }
            }
            Ok(Presented::Skipped) => std::thread::sleep(WITHOUT_A_PICTURE),
            Err(reason) if graphics.renderer.loss().is_some() => {
                self.fail_to_draw(event_loop, reason);
            }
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
                self.lose_the_graphics(event_loop, format!("The pictures were refused {place}"));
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
                self.too_slow = measure::too_slow(&milliseconds, self.options.limit);
            }
            event_loop.exit();
        }
    }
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
        if self.window.is_some() {
            return;
        }
        match self.open(event_loop) {
            Ok(window) => {
                let focused = window.has_focus();
                let size = self.graphics.as_ref().and_then(|it| it.surface.size());
                if let Some((width, height)) = size {
                    self.running.game_mut().stage_mut().resize(width, height);
                }
                self.window = Some(window);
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
        if event_loop.exiting() {
            return;
        }
        if self.running.is_dark() {
            self.wait_in_the_dark(event_loop);
            return;
        }
        let limit = self.running.game().preferences().frame_limit;
        let (Some(graphics), Some(window)) = (&self.graphics, &self.window) else {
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
            window.request_redraw();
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
