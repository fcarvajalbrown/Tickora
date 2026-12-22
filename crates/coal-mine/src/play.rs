use std::path::PathBuf;
use std::time::{Duration, Instant};

use tickora_mine::{Mine, Outcome, look};
use tickora_render::{PixelRect, Scene3};
use winit::keyboard::KeyCode;

use crate::game::Game;
use crate::input::{Controls, Key};
use crate::pacing::Pacer;
use crate::{hud, session};

pub const SAVE_EVERY: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Stay,
    ReleaseMouse,
    TakeMouse,
    Quit,
}

#[derive(Clone, Copy, Debug)]
pub struct KeyInput {
    pub code: KeyCode,
    pub pressed: bool,
    pub repeat: bool,
    pub synthetic: bool,
}

struct Record {
    path: PathBuf,
    saved: Instant,
    reported: bool,
}

pub struct Play {
    game: Game,
    controls: Controls,
    pacer: Pacer,
    focused: bool,
    grabbed: bool,
    started: bool,
    paused: bool,
    unpausable: bool,
    record: Option<Record>,
}

pub fn key_for(code: KeyCode) -> Option<Key> {
    match code {
        KeyCode::KeyW => Some(Key::Forward),
        KeyCode::KeyS => Some(Key::Back),
        KeyCode::KeyA => Some(Key::Left),
        KeyCode::KeyD => Some(Key::Right),
        KeyCode::ShiftLeft => Some(Key::RunLeft),
        KeyCode::ShiftRight => Some(Key::RunRight),
        KeyCode::KeyF => Some(Key::Lamp),
        KeyCode::KeyE => Some(Key::Use),
        KeyCode::KeyR => Some(Key::Restart),
        _ => None,
    }
}

impl Play {
    pub fn new(seed: u64, sensitivity: f64) -> Self {
        Play {
            game: Game::new(seed),
            controls: Controls::new(sensitivity),
            pacer: Pacer::default(),
            focused: false,
            grabbed: false,
            started: false,
            paused: true,
            unpausable: false,
            record: None,
        }
    }

    pub fn never_pause(&mut self) {
        self.unpausable = true;
    }

    pub fn record_to(&mut self, path: PathBuf) {
        self.record = Some(Record {
            path,
            saved: Instant::now(),
            reported: false,
        });
        self.save();
    }

    pub fn save(&mut self) {
        let Some(record) = &mut self.record else {
            return;
        };
        record.saved = Instant::now();
        let result = session::save(&record.path, self.game.log(), &self.game.summary());
        if let (Err(error), false) = (result, record.reported) {
            record.reported = true;
            eprintln!("session not saved: {error}");
        }
    }

    pub fn save_if_due(&mut self, now: Instant) {
        let due = self
            .record
            .as_ref()
            .is_some_and(|record| now.saturating_duration_since(record.saved) >= SAVE_EVERY);
        if due {
            self.save();
        }
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn running(&self) -> bool {
        self.unpausable || (self.focused && !self.paused)
    }

    pub fn grabbed(&self) -> bool {
        self.grabbed
    }

    pub fn set_grabbed(&mut self, grabbed: bool) {
        self.grabbed = grabbed;
    }

    pub fn pause(&mut self) {
        self.paused = true;
        self.grabbed = false;
        self.controls.release_all();
    }

    pub fn resume(&mut self) {
        self.paused = false;
        self.pacer = Pacer::default();
    }

    pub fn focus(&mut self, focused: bool) -> bool {
        self.focused = focused;
        if !focused {
            self.pause();
            return false;
        }
        let first = !self.started;
        self.started = true;
        if first {
            self.resume();
        }
        first
    }

    pub fn key(&mut self, input: KeyInput) -> Action {
        let fresh = !input.repeat && !input.synthetic;
        if input.code == KeyCode::Escape {
            return match (input.pressed && fresh, self.paused) {
                (false, _) => Action::Stay,
                (true, false) => {
                    self.pause();
                    Action::ReleaseMouse
                }
                (true, true) => {
                    self.resume();
                    Action::TakeMouse
                }
            };
        }
        if self.paused && input.pressed {
            return match (input.code, fresh) {
                (KeyCode::KeyQ, true) => Action::Quit,
                (KeyCode::KeyR, true) => {
                    self.resume();
                    self.controls.press(Key::Restart, true);
                    Action::TakeMouse
                }
                _ => Action::Stay,
            };
        }
        let playing = self.game.mine().outcome() == Outcome::Playing;
        if input.code == KeyCode::KeyR && (playing || !input.pressed) {
            if input.pressed {
                self.controls.press(Key::Wind, fresh);
            } else {
                self.controls.release(Key::Wind);
                self.controls.release(Key::Restart);
            }
            return Action::Stay;
        }
        if let Some(key) = key_for(input.code) {
            if input.pressed {
                self.controls.press(key, fresh);
            } else {
                self.controls.release(key);
            }
        }
        Action::Stay
    }

    pub fn mouse(&mut self, dx: f64, dy: f64) {
        if self.grabbed && self.focused {
            self.controls.mouse(dx, dy);
        }
    }

    pub fn advance(&mut self, elapsed: Duration, mut on_tick: impl FnMut(&Mine, bool)) {
        if !self.running() {
            return;
        }
        for _ in 0..self.pacer.advance(elapsed) {
            let commands = self.controls.take_tick();
            let restarted = self.game.step(&commands);
            on_tick(self.game.mine(), restarted);
        }
    }

    pub fn picture(&self, width: u32, height: u32) -> (Scene3, Vec<PixelRect>) {
        let eye = self
            .game
            .eye(self.pacer.alpha(), self.controls.pending_look());
        let mine = self.game.mine();
        let scene = look::scene3(mine, self.game.ticks(), eye);
        let overlay = hud::build(
            width,
            height,
            hud::View {
                outcome: mine.outcome(),
                prompt: mine.prompt(),
                ticks: self.game.ticks(),
                ticks_since_end: self.game.ticks_since_end(),
                paused: !self.running(),
            },
        );
        (scene, overlay)
    }
}

impl Drop for Play {
    fn drop(&mut self) {
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tickora_mine::Command;

    const FRAME: Duration = Duration::from_millis(10);

    fn key(code: KeyCode, pressed: bool) -> KeyInput {
        KeyInput {
            code,
            pressed,
            repeat: false,
            synthetic: false,
        }
    }

    fn run(play: &mut Play, frames: u32) {
        for _ in 0..frames {
            play.advance(FRAME, |_, _| {});
        }
    }

    fn commands(play: &Play) -> Vec<Command> {
        play.game()
            .log()
            .events()
            .iter()
            .map(|event| event.input)
            .collect()
    }

    #[test]
    fn nothing_runs_until_the_window_has_focus() {
        let mut play = Play::new(1, 1.0);
        run(&mut play, 10);
        assert_eq!(play.game().ticks(), 0);
        assert!(play.focus(true));
        run(&mut play, 10);
        assert_eq!(play.game().ticks(), 6);
        play.never_pause();
        assert!(!play.focus(false));
        run(&mut play, 10);
        assert_eq!(play.game().ticks(), 12);
    }

    #[test]
    fn losing_focus_releases_keys_and_the_mouse_and_pauses() {
        let mut play = Play::new(1, 1.0);
        play.focus(true);
        play.set_grabbed(true);
        play.key(key(KeyCode::KeyW, true));
        run(&mut play, 5);
        play.mouse(100.0, 0.0);
        play.focus(false);
        assert!(!play.grabbed());
        let paused = play.game().ticks();
        run(&mut play, 20);
        assert_eq!(play.game().ticks(), paused);
        assert!(!play.focus(true));
        run(&mut play, 20);
        assert_eq!(play.game().ticks(), paused);
        play.resume();
        play.mouse(100.0, 0.0);
        run(&mut play, 5);
        assert_eq!(
            commands(&play),
            [
                Command::Move {
                    forward: 1,
                    right: 0
                },
                Command::Move {
                    forward: 0,
                    right: 0
                }
            ]
        );
    }

    #[test]
    fn escape_pauses_and_resumes_and_only_q_quits() {
        let mut play = Play::new(1, 1.0);
        play.focus(true);
        play.set_grabbed(true);
        assert_eq!(play.key(key(KeyCode::Escape, true)), Action::ReleaseMouse);
        assert!(!play.running());
        run(&mut play, 10);
        assert_eq!(play.game().ticks(), 0);
        assert_eq!(play.key(key(KeyCode::Escape, false)), Action::Stay);
        let held = KeyInput {
            repeat: true,
            ..key(KeyCode::Escape, true)
        };
        assert_eq!(play.key(held), Action::Stay);
        assert_eq!(play.key(key(KeyCode::Escape, true)), Action::TakeMouse);
        assert!(play.running());
        assert_eq!(play.key(key(KeyCode::KeyQ, true)), Action::Stay);
        play.pause();
        assert_eq!(play.key(key(KeyCode::KeyQ, true)), Action::Quit);
    }

    #[test]
    fn coming_back_to_the_window_waits_paused_and_escape_does_not_quit() {
        let mut play = Play::new(1, 1.0);
        play.focus(true);
        play.set_grabbed(true);
        play.focus(false);
        play.focus(true);
        assert!(!play.running());
        assert_eq!(play.key(key(KeyCode::Escape, true)), Action::TakeMouse);
        assert!(play.running());
    }

    #[test]
    fn restart_needs_the_pause_or_the_end_screen_and_r_winds_in_play() {
        let mut play = Play::new(1, 1.0);
        play.focus(true);
        play.key(key(KeyCode::KeyR, true));
        run(&mut play, 5);
        assert_eq!(commands(&play), [Command::Wind(true)]);
        play.key(key(KeyCode::KeyR, false));
        run(&mut play, 5);
        assert_eq!(commands(&play), [Command::Wind(true), Command::Wind(false)]);
        play.pause();
        assert_eq!(play.key(key(KeyCode::KeyR, true)), Action::TakeMouse);
        run(&mut play, 5);
        assert_eq!(
            commands(&play),
            [Command::Wind(true), Command::Wind(false), Command::Restart]
        );
    }

    #[test]
    fn the_picture_follows_the_mouse_before_the_next_tick() {
        let mut play = Play::new(1, 1.0);
        play.focus(true);
        play.set_grabbed(true);
        let (before, hint) = play.picture(1280, 720);
        play.mouse(200.0, 0.0);
        let (after, _) = play.picture(1280, 720);
        assert_ne!(before.camera, after.camera);
        assert!(!hint.is_empty());
    }
}
