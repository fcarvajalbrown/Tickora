use tickora_app::KeyCode;
use tickora_app::input::{Held, MouseLook};
use tickora_mine::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Forward,
    Back,
    Left,
    Right,
    RunLeft,
    RunRight,
    Lamp,
    Use,
    Restart,
    Wind,
    Throw,
}

pub const KEYS: [(KeyCode, Key); 10] = [
    (KeyCode::KeyW, Key::Forward),
    (KeyCode::KeyS, Key::Back),
    (KeyCode::KeyA, Key::Left),
    (KeyCode::KeyD, Key::Right),
    (KeyCode::ShiftLeft, Key::RunLeft),
    (KeyCode::ShiftRight, Key::RunRight),
    (KeyCode::KeyF, Key::Lamp),
    (KeyCode::KeyE, Key::Use),
    (KeyCode::KeyG, Key::Throw),
    (KeyCode::KeyR, Key::Restart),
];

impl Key {
    fn is_action(self) -> bool {
        matches!(
            self,
            Key::Lamp | Key::Use | Key::Restart | Key::Wind | Key::Throw
        )
    }
}

#[derive(Debug)]
pub struct Controls {
    look: MouseLook,
    run_toggle: bool,
    run_switched: bool,
    held: Held<Key>,
    sent_move: (i8, i8),
    sent_run: bool,
    sent_wind: bool,
    sent_hold: bool,
    queue: Vec<Command>,
}

impl Controls {
    pub fn new(sensitivity: f64) -> Self {
        Controls {
            look: MouseLook::new(sensitivity),
            run_toggle: false,
            run_switched: false,
            held: Held::default(),
            sent_move: (0, 0),
            sent_run: false,
            sent_wind: false,
            sent_hold: false,
            queue: Vec::new(),
        }
    }

    pub fn configure(&mut self, sensitivity: f64, invert_y: bool, run_toggle: bool) {
        self.look.configure(sensitivity, invert_y);
        if self.run_toggle != run_toggle {
            self.run_toggle = run_toggle;
            self.run_switched = false;
            self.sync();
        }
    }

    pub fn press(&mut self, key: Key, fresh: bool) {
        if self.held.is_down(key) || (key.is_action() && !fresh) {
            return;
        }
        self.held.press(key);
        if fresh && matches!(key, Key::RunLeft | Key::RunRight) {
            self.run_switched = !self.run_switched;
        }
        match key {
            Key::Lamp => self.queue.push(Command::Lamp),
            Key::Throw => self.queue.push(Command::Throw),
            Key::Use => {
                self.queue.push(Command::Use);
                self.sync();
            }
            Key::Restart => {
                self.queue.push(Command::Restart);
                self.sent_move = (0, 0);
                self.sent_run = false;
                self.sent_wind = false;
                self.sent_hold = false;
                self.look.clear();
                self.sync();
            }
            _ => self.sync(),
        }
    }

    pub fn release(&mut self, key: Key) {
        self.held.release(key);
        self.sync();
    }

    pub fn release_all(&mut self) {
        self.held.release_all();
        self.run_switched = false;
        self.look.clear();
        self.sync();
    }

    pub fn mouse(&mut self, dx: f64, dy: f64) {
        self.look.moved(dx, dy);
    }

    pub fn pending_look(&self) -> (i32, i32) {
        self.look.pending()
    }

    pub fn take_tick(&mut self) -> Vec<Command> {
        let mut commands = std::mem::take(&mut self.queue);
        if let Some((yaw, pitch)) = self.look.take() {
            commands.push(Command::Look { yaw, pitch });
        }
        commands
    }

    fn sync(&mut self) {
        let held = |key: Key| self.held.is_down(key);
        let wanted = (
            self.held.axis(Key::Forward, Key::Back),
            self.held.axis(Key::Right, Key::Left),
        );
        let run = if self.run_toggle {
            self.run_switched
        } else {
            held(Key::RunLeft) || held(Key::RunRight)
        };
        if wanted != self.sent_move {
            self.sent_move = wanted;
            self.queue.push(Command::Move {
                forward: wanted.0,
                right: wanted.1,
            });
        }
        if run != self.sent_run {
            self.sent_run = run;
            self.queue.push(Command::Run(run));
        }
        let wind = held(Key::Wind);
        if wind != self.sent_wind {
            self.sent_wind = wind;
            self.queue.push(Command::Wind(wind));
        }
        let hold = held(Key::Use);
        if hold != self.sent_hold {
            self.sent_hold = hold;
            self.queue.push(Command::Hold(hold));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moves(forward: i8, right: i8) -> Command {
        Command::Move { forward, right }
    }

    #[test]
    fn look_keeps_the_fraction_between_ticks() {
        let mut controls = Controls::new(0.1);
        controls.mouse(3.0, 0.0);
        assert_eq!(controls.pending_look(), (1, 0));
        assert_eq!(controls.take_tick(), [Command::Look { yaw: 1, pitch: 0 }]);
        controls.mouse(1.0, 0.0);
        assert_eq!(controls.take_tick(), [Command::Look { yaw: 1, pitch: 0 }]);
        assert!(controls.take_tick().is_empty());
    }

    #[test]
    fn mouse_motion_becomes_one_command_with_up_positive() {
        let mut controls = Controls::new(1.0);
        controls.mouse(10.0, 4.0);
        controls.mouse(-2.0, -10.0);
        assert_eq!(controls.take_tick(), [Command::Look { yaw: 40, pitch: 30 }]);
    }

    #[test]
    fn a_huge_motion_is_split_over_ticks() {
        let mut controls = Controls::new(1.0);
        controls.mouse(8_000.0, 0.0);
        assert_eq!(
            controls.take_tick(),
            [Command::Look {
                yaw: 36_000,
                pitch: 0
            }]
        );
        assert_eq!(
            controls.take_tick(),
            [Command::Look {
                yaw: 4_000,
                pitch: 0
            }]
        );
    }

    #[test]
    fn held_keys_send_only_changes() {
        let mut controls = Controls::new(1.0);
        controls.press(Key::Forward, true);
        controls.press(Key::Forward, false);
        controls.press(Key::RunLeft, true);
        controls.press(Key::RunRight, true);
        controls.release(Key::RunLeft);
        assert_eq!(controls.take_tick(), [moves(1, 0), Command::Run(true)]);
        controls.press(Key::Back, true);
        controls.release(Key::Forward);
        assert_eq!(controls.take_tick(), [moves(0, 0), moves(-1, 0)]);
        controls.release_all();
        assert_eq!(controls.take_tick(), [moves(0, 0), Command::Run(false)]);
    }

    #[test]
    fn auto_repeat_does_not_retrigger_actions() {
        let mut controls = Controls::new(1.0);
        controls.press(Key::Lamp, true);
        controls.press(Key::Lamp, false);
        controls.press(Key::Use, false);
        controls.release_all();
        controls.press(Key::Restart, false);
        assert_eq!(controls.take_tick(), [Command::Lamp]);
    }

    #[test]
    fn inverted_y_turns_the_pitch_round_and_leaves_yaw() {
        let mut controls = Controls::new(1.0);
        controls.configure(2.0, true, false);
        controls.mouse(1.0, 1.0);
        assert_eq!(controls.take_tick(), [Command::Look { yaw: 10, pitch: 10 }]);
    }

    #[test]
    fn toggled_run_switches_on_each_fresh_press() {
        let mut controls = Controls::new(1.0);
        controls.configure(1.0, false, true);
        controls.press(Key::RunLeft, true);
        controls.release(Key::RunLeft);
        assert_eq!(controls.take_tick(), [Command::Run(true)]);
        controls.press(Key::RunRight, false);
        controls.release(Key::RunRight);
        assert!(controls.take_tick().is_empty());
        controls.press(Key::RunLeft, true);
        assert_eq!(controls.take_tick(), [Command::Run(false)]);
        controls.release(Key::RunLeft);
        controls.press(Key::RunLeft, true);
        controls.release_all();
        assert_eq!(
            controls.take_tick(),
            [Command::Run(true), Command::Run(false)]
        );
    }

    #[test]
    fn restart_sends_the_held_keys_again() {
        let mut controls = Controls::new(1.0);
        controls.press(Key::Forward, true);
        controls.press(Key::RunLeft, true);
        controls.take_tick();
        controls.mouse(10.0, 0.0);
        controls.press(Key::Restart, true);
        assert_eq!(
            controls.take_tick(),
            [Command::Restart, moves(1, 0), Command::Run(true)]
        );
    }
}
