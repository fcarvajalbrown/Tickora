use std::time::{Duration, Instant};

use winit::event::{MouseButton, MouseScrollDelta};

use crate::device::Audio;
use crate::game::{Action, ButtonInput, Game, KeyInput, Picture, advance};
use crate::input::Held;
use crate::options::Options;
use crate::sound::Mute;
use crate::starts;

pub struct Running<G: Game> {
    game: G,
    audio: Audio<G::Sim>,
    mute: Mute,
    muted: bool,
    measuring: bool,
    mouse_held: bool,
    buttons: Held<MouseButton>,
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
            buttons: Held::default(),
            game,
        })
    }

    pub fn open_sound(&mut self) {
        if !(self.muted && self.measuring) {
            self.audio = Audio::open(G::sound);
            self.set_gain();
        }
    }

    pub fn game(&self) -> &G {
        &self.game
    }

    pub fn game_mut(&mut self) -> &mut G {
        &mut self.game
    }

    pub fn key(&mut self, input: KeyInput) -> Action {
        let action = self.game.key(input);
        self.settle(action)
    }

    pub fn click(&mut self) -> Action {
        let action = self.game.click();
        self.settle(action)
    }

    pub fn button(&mut self, input: ButtonInput) -> Action {
        if !input.pressed && !self.buttons.is_down(input.button) {
            return Action::Stay;
        }
        self.buttons.set(input.button, input.pressed);
        let action = self.game.button(input);
        self.settle(action)
    }

    pub fn wheel(&mut self, turn: MouseScrollDelta) {
        if self.game.stage().focused() {
            self.game.wheel(turn);
        }
    }

    pub fn pointer(&mut self, x: f64, y: f64) {
        self.game.pointer(x, y);
    }

    pub fn mouse(&mut self, dx: f64, dy: f64) {
        if self.game.stage().grabbed() && self.game.stage().focused() {
            self.game.mouse(dx, dy);
        }
    }

    pub fn focus(&mut self, focused: bool) -> Action {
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
    }

    pub fn hold_mouse(&mut self, held: bool) {
        self.mouse_held = held;
        self.game.stage_mut().set_grabbed(held);
    }

    pub fn frame(&mut self, elapsed: Duration) -> Action {
        self.game.stage_mut().frame_time(elapsed);
        let audio = &mut self.audio;
        advance(&mut self.game, elapsed, |sim, restarted| {
            audio.tick(sim, restarted);
        });
        self.game.stage_mut().save_if_due(Instant::now());
        self.let_go(Action::Stay)
    }

    pub fn draw(&mut self, width: u32, height: u32) -> Picture {
        self.game.stage_mut().resize(width, height);
        self.game.draw(width, height)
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
        let gain = self.mute.gain(self.game.preferences().gain);
        self.audio.set_gain(gain);
    }
}

#[cfg(test)]
mod tests {
    use winit::keyboard::KeyCode;

    use super::*;
    use crate::session;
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
    fn a_picture_has_the_size_the_host_asks_for_and_the_first_one_has_everything() {
        let mut running = playing();
        assert_eq!(running.everything(640, 360).scene.ambient, [1.0; 3]);
        assert_eq!(running.game().stage().size(), (640, 360));
        assert_ne!(running.draw(320, 200).scene.ambient, [1.0; 3]);
        assert_eq!(running.game().stage().size(), (320, 200));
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
