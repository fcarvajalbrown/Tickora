use std::collections::BTreeMap;

use crate::input::Held;

pub const FULL_LEAN: f32 = 100.0;
const LEAN_STEP: f32 = 5.0;
const COUNTS_AS_PUSHED: f32 = 0.6;
const COUNTS_AS_LET_GO: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadButton {
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    LeftTrigger,
    RightTrigger,
    Select,
    Start,
    LeftStick,
    RightStick,
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Names {
    Xbox,
    PlayStation,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Device {
    #[default]
    Keys,
    Pad(Names),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    MoveRight,
    MoveUp,
    LookRight,
    LookUp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PadEvent {
    PluggedIn(Names),
    Button(PadButton, bool),
    Axis(Axis, f32),
    Unplugged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadInput {
    pub button: PadButton,
    pub pressed: bool,
    pub by_stick: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stick {
    pub right: f32,
    pub up: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sticks {
    pub walk: Stick,
    pub look: Stick,
}

impl PadButton {
    pub const ALL: [PadButton; 16] = [
        PadButton::South,
        PadButton::East,
        PadButton::West,
        PadButton::North,
        PadButton::LeftShoulder,
        PadButton::RightShoulder,
        PadButton::LeftTrigger,
        PadButton::RightTrigger,
        PadButton::Select,
        PadButton::Start,
        PadButton::LeftStick,
        PadButton::RightStick,
        PadButton::Up,
        PadButton::Down,
        PadButton::Left,
        PadButton::Right,
    ];

    pub fn shown(self, names: Names) -> &'static str {
        let (xbox, playstation) = match self {
            PadButton::South => ("A", "Cross"),
            PadButton::East => ("B", "Circle"),
            PadButton::West => ("X", "Square"),
            PadButton::North => ("Y", "Triangle"),
            PadButton::LeftShoulder => ("LB", "L1"),
            PadButton::RightShoulder => ("RB", "R1"),
            PadButton::LeftTrigger => ("LT", "L2"),
            PadButton::RightTrigger => ("RT", "R2"),
            PadButton::Select => ("View", "Create"),
            PadButton::Start => ("Menu", "Options"),
            PadButton::LeftStick => ("Left stick", "L3"),
            PadButton::RightStick => ("Right stick", "R3"),
            PadButton::Up => ("Up", "Up"),
            PadButton::Down => ("Down", "Down"),
            PadButton::Left => ("Left", "Left"),
            PadButton::Right => ("Right", "Right"),
        };
        match names {
            Names::Xbox => xbox,
            Names::PlayStation => playstation,
        }
    }
}

impl Stick {
    pub fn length(self) -> f32 {
        self.right.hypot(self.up)
    }

    pub fn past(self, dead_zone: f32) -> Stick {
        let length = self.length();
        if length <= dead_zone || dead_zone >= 1.0 {
            return Stick::default();
        }
        let part = ((length - dead_zone) / (1.0 - dead_zone)).min(1.0) / length;
        Stick {
            right: self.right * part,
            up: self.up * part,
        }
    }

    pub fn lean(self) -> [i8; 2] {
        [self.up, self.right].map(|part| ((part * FULL_LEAN / LEAN_STEP).round() * LEAN_STEP) as i8)
    }

    fn pushes(self, held: Option<PadButton>) -> Option<PadButton> {
        let (button, by) = if self.up.abs() >= self.right.abs() {
            let up = self.up > 0.0;
            let button = if up { PadButton::Up } else { PadButton::Down };
            (button, self.up.abs())
        } else {
            let right = self.right > 0.0;
            let button = if right {
                PadButton::Right
            } else {
                PadButton::Left
            };
            (button, self.right.abs())
        };
        let enough = if held.is_some() {
            COUNTS_AS_LET_GO
        } else {
            COUNTS_AS_PUSHED
        };
        (by >= enough).then_some(held.unwrap_or(button))
    }
}

#[derive(Debug)]
struct Pad {
    names: Names,
    held: Held<PadButton>,
    sticks: Sticks,
    pushed: Option<PadButton>,
}

impl Default for Pad {
    fn default() -> Self {
        Pad {
            names: Names::Xbox,
            held: Held::default(),
            sticks: Sticks::default(),
            pushed: None,
        }
    }
}

#[derive(Debug, Default)]
pub struct Pads {
    pads: BTreeMap<usize, Pad>,
    used: Option<usize>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Heard {
    pub inputs: Vec<PadInput>,
    pub in_menus: Vec<PadInput>,
    pub used: Option<Names>,
    pub lost: bool,
}

impl Pads {
    pub fn sticks(&self) -> Sticks {
        let used = self.used.and_then(|id| self.pads.get(&id));
        used.map_or(Sticks::default(), |pad| pad.sticks)
    }

    pub fn hear(&mut self, id: usize, event: PadEvent) -> Heard {
        let mut heard = Heard::default();
        if event == PadEvent::Unplugged {
            if let Some(mut pad) = self.pads.remove(&id) {
                heard.inputs = pad.let_go();
                heard.lost = self.used == Some(id);
            }
            if heard.lost {
                self.used = None;
            }
            return heard;
        }
        let pad = self.pads.entry(id).or_default();
        let mut moved = false;
        match event {
            PadEvent::PluggedIn(names) => pad.names = names,
            PadEvent::Button(button, pressed) => {
                if pad.held.is_down(button) != pressed {
                    pad.held.set(button, pressed);
                    heard.inputs.push(PadInput {
                        button,
                        pressed,
                        by_stick: false,
                    });
                }
                moved = pressed;
            }
            PadEvent::Axis(axis, value) => {
                let value = if value.is_finite() { value } else { 0.0 };
                let value = value.clamp(-1.0, 1.0);
                let sticks = &mut pad.sticks;
                match axis {
                    Axis::MoveRight => sticks.walk.right = value,
                    Axis::MoveUp => sticks.walk.up = value,
                    Axis::LookRight => sticks.look.right = value,
                    Axis::LookUp => sticks.look.up = value,
                }
                let pushed = sticks.walk.pushes(pad.pushed);
                let turned = |button: PadButton, pressed| PadInput {
                    button,
                    pressed,
                    by_stick: true,
                };
                if pushed != pad.pushed {
                    let before = pad.pushed.map(|button| turned(button, false));
                    let now = pushed.map(|button| turned(button, true));
                    heard.in_menus.extend(before.into_iter().chain(now));
                    pad.pushed = pushed;
                }
                moved = value.abs() >= COUNTS_AS_PUSHED;
            }
            PadEvent::Unplugged => {}
        }
        if moved {
            self.used = Some(id);
            heard.used = Some(pad.names);
        }
        heard
    }

    pub fn let_go(&mut self) -> Vec<PadInput> {
        self.pads.values_mut().flat_map(Pad::let_go).collect()
    }
}

impl Pad {
    fn let_go(&mut self) -> Vec<PadInput> {
        let mut inputs = Vec::new();
        while let Some(button) = self.held.last() {
            self.held.release(button);
            inputs.push(PadInput {
                button,
                pressed: false,
                by_stick: false,
            });
        }
        self.sticks = Sticks::default();
        self.pushed = None;
        inputs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn axis(pads: &mut Pads, axis: Axis, value: f32) -> Heard {
        pads.hear(0, PadEvent::Axis(axis, value))
    }

    #[test]
    fn an_unplugged_pad_lets_go_of_its_buttons_and_sticks_and_only_its_own() {
        let mut pads = Pads::default();
        pads.hear(1, PadEvent::PluggedIn(Names::PlayStation));
        for id in [0, 1] {
            pads.hear(id, PadEvent::Button(PadButton::South, true));
        }
        pads.hear(1, PadEvent::Axis(Axis::MoveUp, 1.0));
        assert_eq!(pads.sticks().walk.up, 1.0);
        let heard = pads.hear(1, PadEvent::Unplugged);
        let released = PadInput {
            button: PadButton::South,
            pressed: false,
            by_stick: false,
        };
        assert_eq!((heard.inputs, heard.lost), (vec![released], true));
        assert_eq!(pads.sticks(), Sticks::default());
        assert_eq!(pads.hear(1, PadEvent::Unplugged), Heard::default());
        assert_eq!(pads.let_go(), [released]);
        assert!(!pads.hear(0, PadEvent::Unplugged).lost);
    }

    #[test]
    fn the_dead_zone_is_quiet_and_full_reach_stays_full_in_every_direction() {
        let stick = |right, up| Stick { right, up };
        assert_eq!(stick(0.1, -0.15).past(0.2), Stick::default());
        for (right, up) in [(1.0, 0.0), (0.0, -1.0), (0.8, 0.8)] {
            let length = stick(right, up).past(0.2).length();
            assert!((length - 1.0).abs() < 0.001, "{length}");
        }
        let half = stick(0.0, 0.6).past(0.2);
        assert!((half.up - 0.5).abs() < 0.001);
        assert_eq!(half.lean(), [50, 0]);
        assert_eq!(stick(-1.0, 0.0).past(0.2).lean(), [0, -100]);
        assert_eq!(stick(1.0, 1.0).past(1.0), Stick::default());
    }

    #[test]
    fn a_pushed_stick_moves_a_menu_once_until_it_comes_back() {
        let mut pads = Pads::default();
        let steps: Vec<usize> = [0.3, 0.7, 0.9, 0.5, 0.65, 0.2, -0.8]
            .into_iter()
            .map(|value| {
                let heard = axis(&mut pads, Axis::MoveUp, value).in_menus;
                heard.iter().filter(|input| input.pressed).count()
            })
            .collect();
        assert_eq!(steps, [0, 1, 0, 0, 0, 0, 1]);
        assert_eq!(axis(&mut pads, Axis::MoveUp, f32::NAN).in_menus.len(), 1);
        assert_eq!(pads.sticks(), Sticks::default());
    }

    #[test]
    fn a_trembling_stick_does_not_take_the_prompts_from_the_keyboard() {
        let mut pads = Pads::default();
        assert_eq!(axis(&mut pads, Axis::LookRight, 0.1).used, None);
        assert_eq!(
            axis(&mut pads, Axis::LookRight, 0.9).used,
            Some(Names::Xbox)
        );
    }
}
