use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tickora_assets::AssetSet;
use tickora_core::console::Line;
use tickora_core::debugging::Watched;
use winit::event::{MouseButton, MouseScrollDelta};

use crate::console::Console;
use crate::device::Audio;
use crate::game::{Action, ButtonInput, Game, KeyInput, Picture, Place, advance_timed_by};
use crate::input::Held;
use crate::options::Options;
use crate::pad::{Device, PadEvent, Pads, Sticks};
use crate::sound::Mute;
use crate::starts;

const NO_ORDER: &str = "that is empty, too long, or this game was built without its console";
const MOUSE_IN_USE: f64 = 2.0;

pub struct Running<G: Game> {
    game: G,
    audio: Audio<G::Sim>,
    mute: Mute,
    muted: bool,
    measuring: bool,
    mouse_held: bool,
    focused_in_the_dark: Option<bool>,
    buttons: Held<MouseButton>,
    pads: Pads,
    console: Console,
    watched: Option<Watched>,
    answer: Option<Result<String, String>>,
}

impl<G: Game> Running<G> {
    pub fn start(seed: u64, options: &Options) -> Result<Self, String> {
        let mut game: G = starts::open(seed, options)?;
        if options.measure.is_some() {
            game.stage_mut().never_pause();
        }
        Ok(Running {
            audio: Audio::silent(),
            mute: Mute::new(options.mute, game.preferences().gain),
            muted: options.mute,
            measuring: options.measure.is_some(),
            mouse_held: false,
            focused_in_the_dark: None,
            buttons: Held::default(),
            pads: Pads::default(),
            console: Console::default(),
            watched: None,
            answer: None,
            game,
        })
    }

    pub fn change(&mut self, place: Place) -> Result<(), String> {
        self.game.change(place)?;
        self.game.stage_mut().was_changed();
        Ok(())
    }

    pub fn wear(&mut self, folder: &Path, assets: &Arc<AssetSet>) -> bool {
        let is_worn = G::wear(folder, assets);
        if is_worn {
            self.game.stage_mut().was_changed();
        }
        is_worn
    }

    pub fn be_watched(&mut self, by: Option<Watched>) {
        self.game.be_watched(by.as_ref());
        self.watched = by;
    }

    pub fn stands(&self) -> bool {
        let by = self.watched.as_ref();
        by.is_some_and(|by| by.borrow().stands())
    }

    pub fn order(&mut self, text: &str) -> Result<(), String> {
        let line = Line::new(text).ok_or(NO_ORDER)?;
        self.game.console_line(line).map(drop)
    }

    pub fn take_answer(&mut self) -> Option<Result<String, String>> {
        self.answer.take()
    }

    pub fn open_sound(&mut self) {
        if !(self.muted && self.measuring) {
            self.audio = Audio::open(G::sound);
            self.set_gain();
        }
    }

    pub fn console(&self) -> &Console {
        &self.console
    }

    #[cfg(test)]
    pub(crate) fn leave_the_console_out(&mut self) {
        self.console = Console::left_out();
    }

    pub fn text(&mut self, text: &str) {
        self.console.text(text);
    }

    pub fn game(&self) -> &G {
        &self.game
    }

    pub fn game_mut(&mut self) -> &mut G {
        &mut self.game
    }

    pub fn pad(&mut self, id: usize, event: PadEvent) -> Action {
        let was_in_a_menu = !self.game.running() || !self.game.wants_mouse();
        let stage = self.game.stage();
        let focused = !self.is_dark() && (stage.focused() || stage.never_pauses());
        let heard = self.pads.hear(id, event);
        if let (Some(names), true) = (heard.used, focused) {
            self.game.stage_mut().set_device(Device::Pad(names));
        }
        let mut action = Action::Stay;
        let in_menus = heard.in_menus.into_iter().filter(|_| was_in_a_menu);
        for input in heard.inputs.into_iter().chain(in_menus) {
            if focused || !input.pressed {
                let next = self.game.pad(input);
                action = if next == Action::Stay { action } else { next };
            }
        }
        self.game.stage_mut().set_sticks(if focused {
            self.pads.sticks()
        } else {
            Sticks::default()
        });
        if heard.lost {
            self.game.stage_mut().set_device(Device::Keys);
            if self.game.running() {
                self.game.unplugged();
            }
        }
        self.settle(action)
    }

    pub fn key(&mut self, input: KeyInput) -> Action {
        if self.is_dark() && input.pressed {
            return Action::Stay;
        }
        if input.pressed && input.is_fresh() {
            self.game.stage_mut().set_device(Device::Keys);
        }
        if self.console.hear(input, &mut self.game) {
            return self.settle(Action::Stay);
        }
        let action = self.game.key(input);
        self.settle(action)
    }

    pub fn click(&mut self) -> Action {
        if self.is_dark() {
            return Action::Stay;
        }
        let action = self.game.click();
        self.settle(action)
    }

    pub fn button(&mut self, input: ButtonInput) -> Action {
        let was_let_go_already = !input.pressed && !self.buttons.is_down(input.button);
        let is_typing = self.console.is_open() && input.pressed && self.game.running();
        if was_let_go_already || self.is_dark() || is_typing {
            return Action::Stay;
        }
        self.buttons.set(input.button, input.pressed);
        self.game.stage_mut().set_device(Device::Keys);
        let action = self.game.button(input);
        self.settle(action)
    }

    pub fn wheel(&mut self, turn: MouseScrollDelta) {
        if self.console.is_open() && self.game.running() {
            let up = match turn {
                MouseScrollDelta::LineDelta(_, y) => f64::from(y),
                MouseScrollDelta::PixelDelta(at) => at.y,
            };
            self.console.scroll(if up > 0.0 { 1 } else { -1 });
        } else if self.game.stage().focused() {
            self.game.wheel(turn);
        }
    }

    pub fn pointer(&mut self, x: f64, y: f64) {
        self.game.pointer(x, y);
    }

    pub fn mouse(&mut self, dx: f64, dy: f64) {
        if self.game.stage().grabbed() && self.game.stage().focused() {
            if dx.abs() + dy.abs() >= MOUSE_IN_USE {
                self.game.stage_mut().set_device(Device::Keys);
            }
            self.game.mouse(dx, dy);
        }
    }

    pub fn is_dark(&self) -> bool {
        self.focused_in_the_dark.is_some()
    }

    pub fn lose_the_picture(&mut self) -> Action {
        let focused = self.game.stage().focused();
        let action = self.focus(false);
        self.audio.pause();
        self.focused_in_the_dark = Some(focused);
        action
    }

    pub fn has_a_picture_again(&mut self) -> Action {
        match self.focused_in_the_dark.take() {
            Some(true) => self.focus(true),
            _ => Action::Stay,
        }
    }

    pub fn focus(&mut self, focused: bool) -> Action {
        if let Some(focused_in_the_dark) = &mut self.focused_in_the_dark {
            *focused_in_the_dark = focused;
            return Action::Stay;
        }
        if !focused {
            self.hold_mouse(false);
            self.let_buttons_go();
        }
        let first = self.game.focus(focused);
        self.settle(match (focused, first) {
            (false, _) => Action::ReleaseMouse,
            (true, true) => Action::TakeMouse,
            (true, false) => Action::Stay,
        })
    }

    fn let_buttons_go(&mut self) {
        while let Some(button) = self.buttons.last() {
            self.buttons.release(button);
            self.game.button(ButtonInput {
                button,
                pressed: false,
            });
        }
        for input in self.pads.let_go() {
            self.game.pad(input);
        }
        self.game.stage_mut().set_sticks(Sticks::default());
    }

    pub fn hold_mouse(&mut self, held: bool) {
        self.mouse_held = held;
        self.game.stage_mut().set_grabbed(held);
    }

    pub fn frame(&mut self, elapsed: Duration) -> Action {
        self.frame_seen_by(elapsed, |_| {})
    }

    pub fn frame_seen_by(&mut self, elapsed: Duration, mut sees: impl FnMut(&G::Sim)) -> Action {
        if self.is_dark() {
            return Action::Stay;
        }
        self.game.stage_mut().frame_time(elapsed);
        let had_a_screen = self.game.running() && !self.game.wants_mouse();
        self.audio.mend(Instant::now());
        let is_usual = self.console.usual_time() && !self.stands();
        let audio = &mut self.audio;
        if !is_usual {
            audio.pause();
        }
        advance_timed_by(
            &mut self.console,
            self.watched.as_ref(),
            &mut self.game,
            elapsed,
            |sim, restarted| {
                if is_usual {
                    audio.tick(sim, restarted);
                }
                sees(sim);
            },
        );
        for answer in self.game.console_answers() {
            self.answer = Some(answer.clone());
            self.console.answer(answer);
        }
        self.game.stage_mut().save_if_due(Instant::now());
        if had_a_screen && self.game.running() && self.game.wants_mouse() {
            return self.settle(Action::TakeMouse);
        }
        self.let_go(Action::Stay)
    }

    pub fn draw(&mut self, width: u32, height: u32) -> Picture {
        self.game.stage_mut().resize(width, height);
        let mut picture = self.game.draw(width, height);
        self.console.draw(&mut picture, &self.game, (width, height));
        picture
    }

    pub fn everything(&mut self, width: u32, height: u32) -> Picture {
        let mut picture = self.draw(width, height);
        self.game.preload(&mut picture.scene);
        picture
    }

    fn settle(&mut self, action: Action) -> Action {
        let already = self.mouse_held && self.game.stage().grabbed();
        let refused = already || !self.game.wants_mouse() || self.measuring;
        let action = match action {
            Action::TakeMouse if refused => Action::Stay,
            other => other,
        };
        if !self.game.running() {
            self.audio.pause();
        }
        self.set_gain();
        self.let_go(action)
    }

    fn let_go(&mut self, action: Action) -> Action {
        let lost = !self.game.wants_mouse() || !self.game.stage().grabbed();
        let action = match action {
            Action::Stay if self.mouse_held && lost => Action::ReleaseMouse,
            other => other,
        };
        if action == Action::ReleaseMouse {
            self.hold_mouse(false);
        }
        action
    }

    fn set_gain(&mut self) {
        let preferences = self.game.preferences();
        let gain = self.mute.gain(preferences.gain);
        self.audio.set_gain(gain);
        self.audio.set_levels(preferences.levels);
    }
}

#[cfg(test)]
mod tests {
    use tickora_render::{AdapterChoice, OffscreenSurface, Renderer};
    use winit::keyboard::KeyCode;

    use super::*;
    use crate::pad::{Axis, Names, PadButton, PadInput};
    use crate::session;
    use crate::stage::DARK_AFTER;
    use crate::toy::Toy;

    const FRAME: Duration = Duration::from_millis(20);

    fn press(running: &mut Running<Toy>, code: KeyCode) -> Action {
        running.key(KeyInput {
            code,
            pressed: true,
            repeat: false,
            synthetic: false,
        })
    }

    fn playing() -> Running<Toy> {
        let mut running = Running::<Toy>::start(1, &Options::default()).unwrap();
        assert_eq!(running.focus(true), Action::TakeMouse);
        running.hold_mouse(true);
        running
    }

    #[test]
    fn nothing_moves_before_the_host_gives_the_focus() {
        let mut running = Running::<Toy>::start(1, &Options::default()).unwrap();
        running.frame(FRAME);
        assert_eq!(running.game().stage().ticks(), 0);
        running.focus(true);
        running.frame(FRAME);
        assert_eq!(running.game().stage().ticks(), 1);
    }

    #[test]
    fn a_long_tick_waits_until_the_dark_picture_was_shown_and_no_tick_is_caught_up() {
        let mut running = playing();
        running.game_mut().loads_after = Some(3);
        let step = |running: &mut Running<Toy>, elapsed: Duration| {
            running.frame(elapsed);
            let stage = running.game().stage();
            (stage.ticks(), stage.darkness())
        };
        assert_eq!(step(&mut running, Duration::from_millis(90)), (3, 0.0));
        assert_eq!(step(&mut running, DARK_AFTER / 2), (3, 0.5));
        assert_eq!(step(&mut running, DARK_AFTER), (3, 1.0));
        assert_eq!(step(&mut running, FRAME), (4, 0.0));
        assert_eq!(step(&mut running, Duration::from_secs(5)), (4, 0.0));
        assert_eq!(step(&mut running, FRAME).0, 5);
    }

    #[test]
    fn the_mouse_turns_the_game_only_while_the_host_holds_it() {
        let mut running = Running::<Toy>::start(1, &Options::default()).unwrap();
        assert_eq!(running.focus(true), Action::TakeMouse);
        running.mouse(1.0, 0.0);
        assert_eq!(running.game().turned, 0.0);
        assert_eq!(running.click(), Action::TakeMouse);
        running.hold_mouse(true);
        running.mouse(1.0, 0.0);
        assert_eq!(running.game().turned, 1.0);
        assert_eq!(running.click(), Action::Stay);
    }

    #[test]
    fn escape_and_a_lost_focus_give_the_mouse_back() {
        let mut running = playing();
        assert_eq!(press(&mut running, KeyCode::Escape), Action::ReleaseMouse);
        running.mouse(1.0, 0.0);
        assert_eq!(running.game().turned, 0.0);
        assert_eq!(press(&mut running, KeyCode::Escape), Action::TakeMouse);
        running.hold_mouse(true);
        assert_eq!(running.focus(false), Action::ReleaseMouse);
        assert_eq!(running.focus(true), Action::Stay);
        assert!(!running.game().stage().grabbed());
    }

    #[test]
    fn a_game_that_pauses_itself_gives_the_mouse_back_once() {
        let mut running = playing();
        running.game_mut().pauses_itself = true;
        assert_eq!(running.frame(FRAME), Action::ReleaseMouse);
        assert_eq!(running.frame(FRAME), Action::Stay);
        assert_eq!(running.click(), Action::TakeMouse);
    }

    #[test]
    fn a_measured_game_runs_unfocused_and_never_asks_for_the_mouse() {
        let options = Options {
            measure: Some(1.0),
            ..Options::default()
        };
        let mut running = Running::<Toy>::start(1, &options).unwrap();
        running.frame(FRAME);
        assert_eq!(running.game().stage().ticks(), 1);
        assert_eq!(running.focus(true), Action::Stay);
        assert_eq!(running.click(), Action::Stay);
        assert_eq!(press(&mut running, KeyCode::KeyQ), Action::Quit);
    }

    #[test]
    fn a_controller_unplugged_while_a_button_is_held_lets_go_and_pauses_the_game() {
        let mut running = playing();
        running.pad(3, PadEvent::PluggedIn(Names::PlayStation));
        assert_eq!(running.game().stage().device(), Device::Keys);
        running.pad(3, PadEvent::Button(PadButton::West, true));
        running.pad(3, PadEvent::Axis(Axis::MoveUp, 0.7));
        let stage = running.game().stage();
        assert_eq!(stage.device(), Device::Pad(Names::PlayStation));
        assert_eq!(stage.sticks().walk.up, 0.7);
        assert_eq!(running.pad(3, PadEvent::Unplugged), Action::ReleaseMouse);
        let turned = |pressed| PadInput {
            button: PadButton::West,
            pressed,
            by_stick: false,
        };
        assert_eq!(running.game().pads, [turned(true), turned(false)]);
        let stage = running.game().stage();
        assert!(stage.paused() && stage.sticks() == Sticks::default());
        assert_eq!(stage.device(), Device::Keys);
        let ticks = stage.ticks();
        running.frame(FRAME);
        assert_eq!(running.game().stage().ticks(), ticks);
    }

    #[test]
    fn a_controller_that_is_not_in_use_can_be_unplugged_without_a_pause() {
        let mut running = playing();
        running.pad(0, PadEvent::PluggedIn(Names::Xbox));
        assert_eq!(running.pad(0, PadEvent::Unplugged), Action::Stay);
        assert!(!running.game().stage().paused());
    }

    #[test]
    fn a_controller_opens_the_menu_and_a_lost_focus_lets_its_buttons_go() {
        let mut running = playing();
        let press = |button, pressed| PadEvent::Button(button, pressed);
        assert_eq!(
            running.pad(0, press(PadButton::Start, true)),
            Action::ReleaseMouse
        );
        running.pad(0, press(PadButton::Start, false));
        assert_eq!(
            running.pad(0, press(PadButton::East, true)),
            Action::TakeMouse
        );
        running.pad(0, press(PadButton::East, false));
        running.hold_mouse(true);
        running.pad(0, press(PadButton::South, true));
        running.pad(0, PadEvent::Axis(Axis::LookRight, 1.0));
        running.focus(false);
        let last = running.game().pads.last().copied();
        assert_eq!(
            last.map(|input| (input.button, input.pressed)),
            Some((PadButton::South, false))
        );
        assert_eq!(running.game().stage().sticks(), Sticks::default());
        let heard = running.game().pads.len();
        running.pad(0, press(PadButton::West, true));
        assert_eq!(running.game().pads.len(), heard);
    }

    #[test]
    fn a_picture_has_the_size_the_host_asks_for_and_the_first_one_has_everything() {
        let mut running = playing();
        assert_eq!(running.everything(640, 360).scene.ambient, [1.0; 3]);
        assert_eq!(running.game().stage().size(), (640, 360));
        assert_ne!(running.draw(320, 200).scene.ambient, [1.0; 3]);
        assert_eq!(running.game().stage().size(), (320, 200));
    }

    #[test]
    fn a_game_without_a_picture_stands_still_and_returns_paused_in_the_same_tick() {
        let mut running = playing();
        running.frame(FRAME);
        let (ticks, hash) = {
            let stage = running.game().stage();
            (stage.ticks(), stage.state_hash())
        };
        running.button(ButtonInput {
            button: MouseButton::Right,
            pressed: true,
        });
        assert_eq!(running.lose_the_picture(), Action::ReleaseMouse);
        assert_eq!(
            running.game().buttons.last(),
            Some(&ButtonInput {
                button: MouseButton::Right,
                pressed: false,
            })
        );
        let heard = running.game().buttons.len();
        for _ in 0..100 {
            assert_eq!(running.frame(Duration::from_millis(100)), Action::Stay);
        }
        assert_eq!(press(&mut running, KeyCode::Escape), Action::Stay);
        assert_eq!(press(&mut running, KeyCode::KeyQ), Action::Stay);
        assert_eq!(running.click(), Action::Stay);
        for pressed in [true, false] {
            let button = MouseButton::Left;
            running.button(ButtonInput { button, pressed });
        }
        running.pad(0, PadEvent::PluggedIn(Names::Xbox));
        running.pad(0, PadEvent::Button(PadButton::Start, true));
        running.pad(0, PadEvent::Button(PadButton::Start, false));
        assert_eq!(running.game().buttons.len(), heard);
        assert_eq!(running.focus(false), Action::Stay);
        assert_eq!(running.focus(true), Action::Stay);
        assert!(!running.game().running());

        assert_eq!(running.has_a_picture_again(), Action::Stay);
        assert!(running.game().stage().focused() && running.game().stage().paused());
        running.frame(Duration::from_secs(5));
        let stage = running.game().stage();
        assert_eq!((stage.ticks(), stage.state_hash()), (ticks, hash));
        assert_eq!(press(&mut running, KeyCode::Escape), Action::TakeMouse);
        running.frame(FRAME);
        assert_eq!(running.game().stage().ticks(), ticks + 1);
    }

    #[test]
    fn a_window_left_while_there_was_no_picture_stays_without_the_focus() {
        let mut running = playing();
        running.lose_the_picture();
        running.focus(false);
        assert_eq!(running.has_a_picture_again(), Action::Stay);
        assert!(!running.game().stage().focused());
        assert_eq!(running.focus(true), Action::Stay);
        assert!(running.game().stage().paused());
    }

    #[test]
    fn a_key_let_go_while_there_is_no_picture_is_heard() {
        let mut running = playing();
        running.lose_the_picture();
        let action = running.key(KeyInput {
            code: KeyCode::KeyW,
            pressed: false,
            repeat: false,
            synthetic: false,
        });
        assert_eq!(action, Action::Quit);
    }

    #[test]
    fn a_measured_game_stands_still_without_a_picture_and_goes_on_by_itself() {
        let options = Options {
            measure: Some(1.0),
            ..Options::default()
        };
        let mut running = Running::<Toy>::start(1, &options).unwrap();
        running.lose_the_picture();
        running.frame(FRAME);
        assert_eq!(running.game().stage().ticks(), 0);
        running.has_a_picture_again();
        running.frame(FRAME);
        assert_eq!(running.game().stage().ticks(), 1);
    }

    #[test]
    fn a_game_draws_the_same_picture_on_the_card_that_returned() {
        let choice = AdapterChoice::from_env().unwrap();
        let mut running = playing();
        running.game_mut().paints = |tick, scene| {
            scene.background = [40, tick as u8 + 60, 90, 255];
        };
        running.frame(FRAME);
        let hash = running.game().stage().state_hash();
        let drawn = |running: &mut Running<Toy>| {
            let renderer = Renderer::new(choice).unwrap();
            let mut target = renderer.offscreen(64, 48).unwrap();
            let picture = running.everything(64, 48);
            let draw = |target: &mut OffscreenSurface| {
                renderer.graphics().unless_lost(|| {
                    renderer.draw3(
                        target,
                        &picture.scene,
                        &picture.scene.camera,
                        picture.view,
                        &picture.display,
                        &picture.overlay,
                    )
                })
            };
            draw(&mut target).unwrap();
            let image = renderer.read_offscreen(&target).unwrap();
            renderer.graphics().device().destroy();
            assert!(draw(&mut target).is_err());
            image
        };
        let before = drawn(&mut running);
        running.lose_the_picture();
        running.frame(Duration::from_secs(1));
        running.has_a_picture_again();
        assert_eq!(drawn(&mut running), before);
        assert_eq!(running.game().stage().state_hash(), hash);
    }

    #[test]
    fn dropping_a_recorded_run_saves_it() {
        let folder = std::env::temp_dir().join(format!("tickora-running-{}", std::process::id()));
        let path = folder.join("1.tkil");
        let mut running = playing();
        running.game_mut().stage_mut().record_to(path.clone());
        running.frame(FRAME);
        let summary = running.game().stage().summary();
        drop(running);
        let (_, saved) = session::load::<crate::toy::Push>(&path).unwrap();
        assert_eq!((saved.ticks, &saved), (1, &summary));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
