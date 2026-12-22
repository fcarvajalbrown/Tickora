use tickora_mine::Command;

pub const HUNDREDTHS_PER_COUNT: f64 = 5.0;
const LOOK_LIMIT: f64 = 36_000.0;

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
}

const KEYS: usize = 10;

impl Key {
    fn is_action(self) -> bool {
        matches!(self, Key::Lamp | Key::Use | Key::Restart | Key::Wind)
    }
}

#[derive(Debug)]
pub struct Controls {
    per_count: f64,
    invert_y: bool,
    run_toggle: bool,
    run_switched: bool,
    held: [bool; KEYS],
    sent_move: (i8, i8),
    sent_run: bool,
    sent_wind: bool,
    queue: Vec<Command>,
    yaw: f64,
    pitch: f64,
}

impl Controls {
    pub fn new(sensitivity: f64) -> Self {
        Controls {
            per_count: HUNDREDTHS_PER_COUNT * sensitivity,
            invert_y: false,
            run_toggle: false,
            run_switched: false,
            held: [false; KEYS],
            sent_move: (0, 0),
            sent_run: false,
            sent_wind: false,
            queue: Vec::new(),
            yaw: 0.0,
            pitch: 0.0,
        }
    }

    pub fn configure(&mut self, sensitivity: f64, invert_y: bool, run_toggle: bool) {
        self.per_count = HUNDREDTHS_PER_COUNT * sensitivity;
        self.invert_y = invert_y;
        if self.run_toggle != run_toggle {
            self.run_toggle = run_toggle;
            self.run_switched = false;
            self.sync();
        }
    }

    pub fn press(&mut self, key: Key, fresh: bool) {
        if self.held[key as usize] || (key.is_action() && !fresh) {
            return;
        }
        self.held[key as usize] = true;
        if fresh && matches!(key, Key::RunLeft | Key::RunRight) {
            self.run_switched = !self.run_switched;
        }
        match key {
            Key::Lamp => self.queue.push(Command::Lamp),
            Key::Use => self.queue.push(Command::Use),
            Key::Restart => {
                self.queue.push(Command::Restart);
                self.sent_move = (0, 0);
                self.sent_run = false;
                self.sent_wind = false;
                self.yaw = 0.0;
                self.pitch = 0.0;
                self.sync();
            }
            _ => self.sync(),
        }
    }

    pub fn release(&mut self, key: Key) {
        self.held[key as usize] = false;
        self.sync();
    }

    pub fn release_all(&mut self) {
        self.held = [false; KEYS];
        self.run_switched = false;
        self.yaw = 0.0;
        self.pitch = 0.0;
        self.sync();
    }

    pub fn mouse(&mut self, dx: f64, dy: f64) {
        self.yaw += dx * self.per_count;
        let up = if self.invert_y { dy } else { -dy };
        self.pitch += up * self.per_count;
    }

    pub fn pending_look(&self) -> (i32, i32) {
        let whole = |value: f64| value.trunc().clamp(-LOOK_LIMIT, LOOK_LIMIT) as i32;
        (whole(self.yaw), whole(self.pitch))
    }

    pub fn take_tick(&mut self) -> Vec<Command> {
        let mut commands = std::mem::take(&mut self.queue);
        let (yaw, pitch) = self.pending_look();
        if (yaw, pitch) != (0, 0) {
            self.yaw -= f64::from(yaw);
            self.pitch -= f64::from(pitch);
            commands.push(Command::Look { yaw, pitch });
        }
        commands
    }

    fn sync(&mut self) {
        let held = |key: Key| self.held[key as usize];
        let axis = |plus: Key, minus: Key| i8::from(held(plus)) - i8::from(held(minus));
        let wanted = (axis(Key::Forward, Key::Back), axis(Key::Right, Key::Left));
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
        let wind = self.held[Key::Wind as usize];
        if wind != self.sent_wind {
            self.sent_wind = wind;
            self.queue.push(Command::Wind(wind));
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
