use std::fmt::Debug;

use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::{Error, StrDeserializer};
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use crate::input::Held;
use crate::pad::{Device, Names, PadButton};
use crate::store::{Stored, within};
use crate::words::Words;

pub const FILE: &str = "controls.txt";
const DEAD_ZONE: u32 = 20;
const MOST_DEAD_ZONE: u32 = 60;
const LOOK_SPEED: u32 = 180;
const LOOK_SPEEDS: (u32, u32) = (30, 600);

pub type Layout<A> = (&'static str, &'static [(A, PadButton)]);

pub trait Act: Copy + Debug + PartialEq + 'static {
    const ALL: &'static [Self];
    const KEYS: &'static [(Self, Press)];
    const LAYOUTS: &'static [Layout<Self>];

    fn name(self) -> &'static str;

    fn label(self) -> &'static str;

    fn is_offered(self) -> bool {
        true
    }
}

const NOT_SET: &str = "not set";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Key(KeyCode),
    Mouse(MouseButton),
    Pad(PadButton),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Controls<A: Act> {
    bound: Vec<(A, Press)>,
    pub dead_zone: u32,
    pub look_speed: u32,
}

impl Press {
    pub fn is_pad(self) -> bool {
        matches!(self, Press::Pad(_))
    }

    fn is_free(self) -> bool {
        !matches!(
            self,
            Press::Key(KeyCode::Escape) | Press::Pad(PadButton::Start)
        )
    }

    fn written(self) -> String {
        match self {
            Press::Key(code) => format!("key:{code:?}"),
            Press::Mouse(MouseButton::Other(number)) => format!("mouse:{number}"),
            Press::Mouse(button) => format!("mouse:{button:?}"),
            Press::Pad(button) => format!("pad:{button:?}"),
        }
    }

    fn read(text: &str) -> Option<Press> {
        let (kind, name) = text.split_once(':')?;
        match kind {
            "key" => {
                let name: StrDeserializer<Error> = name.into_deserializer();
                KeyCode::deserialize(name).ok().map(Press::Key)
            }
            "mouse" => {
                let known = [
                    MouseButton::Left,
                    MouseButton::Right,
                    MouseButton::Middle,
                    MouseButton::Back,
                    MouseButton::Forward,
                ];
                let known = known.into_iter().find(|one| format!("{one:?}") == name);
                let other = || name.parse().ok().map(MouseButton::Other);
                known.or_else(other).map(Press::Mouse)
            }
            "pad" => {
                let mut all = PadButton::ALL.into_iter();
                all.find(|one| format!("{one:?}") == name).map(Press::Pad)
            }
            _ => None,
        }
    }

    pub fn shown(self, names: Names) -> String {
        match self {
            Press::Key(code) => key_name(code),
            Press::Mouse(MouseButton::Left) => "Left mouse".to_string(),
            Press::Mouse(MouseButton::Right) => "Right mouse".to_string(),
            Press::Mouse(MouseButton::Middle) => "Middle mouse".to_string(),
            Press::Mouse(MouseButton::Back) => "Mouse 4".to_string(),
            Press::Mouse(MouseButton::Forward) => "Mouse 5".to_string(),
            Press::Mouse(MouseButton::Other(number)) => format!("Mouse {number}"),
            Press::Pad(button) => button.shown(names).to_string(),
        }
    }
}

fn key_name(code: KeyCode) -> String {
    let whole = format!("{code:?}");
    let short = ["Key", "Digit", "Arrow"]
        .iter()
        .find_map(|start| whole.strip_prefix(start))
        .filter(|rest| !rest.is_empty());
    let mut name = String::new();
    for letter in short.unwrap_or(&whole).chars() {
        if letter.is_uppercase() && !name.is_empty() {
            name.push(' ');
        }
        name.push(letter);
    }
    match name.strip_suffix(" Left").or(name.strip_suffix(" Right")) {
        Some(rest) if ["Shift", "Control", "Alt"].contains(&rest) => {
            let side = if whole.ends_with("Left") {
                "Left"
            } else {
                "Right"
            };
            format!("{side} {}", rest.to_lowercase())
        }
        _ => name,
    }
}

impl<A: Act> Default for Controls<A> {
    fn default() -> Self {
        let mut controls = Controls {
            bound: A::KEYS.to_vec(),
            dead_zone: DEAD_ZONE,
            look_speed: LOOK_SPEED,
        };
        controls.lay_out(0);
        controls
    }
}

impl<A: Act> Controls<A> {
    pub fn act(&self, press: Press) -> Option<A> {
        let found = self.bound.iter().find(|(_, bound)| *bound == press);
        found.map(|(act, _)| *act)
    }

    pub fn of(&self, act: A) -> impl Iterator<Item = Press> {
        let own = self.bound.iter().filter(move |(one, _)| *one == act);
        own.map(|(_, press)| *press)
    }

    pub fn is_down(&self, held: &Held<Press>, act: A) -> bool {
        self.of(act).any(|press| held.is_down(press))
    }

    pub fn shown(&self, act: A, device: Device) -> String {
        let (on_pad, names) = match device {
            Device::Keys => (false, Names::Xbox),
            Device::Pad(names) => (true, names),
        };
        let press = self.of(act).find(|press| press.is_pad() == on_pad);
        press.map_or(NOT_SET.to_string(), |press| press.shown(names))
    }

    pub fn shown_in(&self, act: A, device: Device, words: &Words) -> String {
        let shown = self.shown(act, device);
        if shown == NOT_SET {
            return words.of(NOT_SET).into_owned();
        }
        shown
    }

    pub fn change(&mut self, act: A, press: Press) -> Result<Option<A>, String> {
        if !press.is_free() {
            return Err(format!(
                "{} opens the menu and cannot be changed.",
                press.shown(Names::Xbox)
            ));
        }
        let loser = self.act(press).filter(|loser| *loser != act);
        self.bound.retain(|(one, bound)| {
            *bound != press && (*one != act || bound.is_pad() != press.is_pad())
        });
        self.bound.push((act, press));
        Ok(loser)
    }

    pub fn lay_out(&mut self, layout: usize) {
        if let Some((_, buttons)) = A::LAYOUTS.get(layout) {
            self.bound.retain(|(_, press)| !press.is_pad());
            let buttons = buttons.iter();
            self.bound
                .extend(buttons.map(|(act, button)| (*act, Press::Pad(*button))));
        }
    }

    pub fn layout(&self) -> Option<usize> {
        A::LAYOUTS.iter().position(|(_, buttons)| {
            let on_pad = self.bound.iter().filter(|(_, press)| press.is_pad());
            let mut wanted = buttons.iter().map(|(act, button)| (*act, *button));
            on_pad.count() == buttons.len()
                && wanted.all(|(act, button)| self.act(Press::Pad(button)) == Some(act))
        })
    }
}

impl<A: Act> Stored for Controls<A> {
    fn to_text(&self) -> String {
        let acts = A::ALL.iter().map(|act| {
            let presses: Vec<String> = self.of(*act).map(Press::written).collect();
            format!("{}={}\n", act.name(), presses.join(" "))
        });
        let mut text: String = acts.collect();
        text += &format!(
            "stick_dead_zone={}\nstick_look_speed={}\n",
            self.dead_zone, self.look_speed
        );
        text
    }

    fn read(&mut self, name: &str, value: &str) -> bool {
        match name {
            "stick_dead_zone" => return within(value, 0, MOST_DEAD_ZONE, &mut self.dead_zone),
            "stick_look_speed" => {
                return within(value, LOOK_SPEEDS.0, LOOK_SPEEDS.1, &mut self.look_speed);
            }
            _ => {}
        }
        let Some(act) = A::ALL.iter().copied().find(|act| act.name() == name) else {
            return false;
        };
        let presses: Option<Vec<Press>> = value.split_whitespace().map(Press::read).collect();
        let Some(presses) = presses.filter(|all| all.iter().all(|press| press.is_free())) else {
            return false;
        };
        self.bound
            .retain(|(one, press)| *one != act && !presses.contains(press));
        self.bound
            .extend(presses.into_iter().map(|press| (act, press)));
        true
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub enum Deed {
        Use,
        Run,
        Lamp,
    }

    impl Act for Deed {
        const ALL: &'static [Deed] = &[Deed::Use, Deed::Run, Deed::Lamp];
        const KEYS: &'static [(Deed, Press)] = &[
            (Deed::Use, Press::Key(KeyCode::KeyE)),
            (Deed::Run, Press::Key(KeyCode::ShiftLeft)),
            (Deed::Lamp, Press::Mouse(MouseButton::Right)),
        ];
        const LAYOUTS: &'static [Layout<Deed>] = &[
            (
                "Face buttons",
                &[
                    (Deed::Use, PadButton::South),
                    (Deed::Run, PadButton::LeftStick),
                    (Deed::Lamp, PadButton::West),
                ],
            ),
            (
                "Triggers",
                &[
                    (Deed::Use, PadButton::RightTrigger),
                    (Deed::Run, PadButton::LeftTrigger),
                    (Deed::Lamp, PadButton::RightShoulder),
                ],
            ),
        ];

        fn name(self) -> &'static str {
            match self {
                Deed::Use => "use",
                Deed::Run => "run",
                Deed::Lamp => "lamp",
            }
        }

        fn label(self) -> &'static str {
            match self {
                Deed::Use => "Use",
                Deed::Run => "Run",
                Deed::Lamp => "Lamp",
            }
        }
    }

    const E: Press = Press::Key(KeyCode::KeyE);

    #[test]
    fn a_button_given_to_another_action_leaves_the_first_one_without_it() {
        let mut controls = Controls::<Deed>::default();
        assert_eq!(controls.change(Deed::Lamp, E), Ok(Some(Deed::Use)));
        assert_eq!(controls.act(E), Some(Deed::Lamp));
        assert_eq!(controls.act(Press::Mouse(MouseButton::Right)), None);
        assert_eq!(controls.shown(Deed::Use, Device::Keys), "not set");
        let pad = Device::Pad(Names::PlayStation);
        assert_eq!(controls.shown(Deed::Use, pad), "Cross");
        assert_eq!(controls.change(Deed::Lamp, E), Ok(None));
        for kept in [Press::Key(KeyCode::Escape), Press::Pad(PadButton::Start)] {
            assert!(controls.change(Deed::Use, kept).is_err());
        }
    }

    #[test]
    fn a_layout_changes_the_pad_and_nothing_else_and_one_change_makes_it_the_players_own() {
        let mut controls = Controls::<Deed>::default();
        assert_eq!(controls.layout(), Some(0));
        controls.lay_out(1);
        assert_eq!(controls.layout(), Some(1));
        assert_eq!(controls.act(E), Some(Deed::Use));
        assert_eq!(controls.act(Press::Pad(PadButton::South)), None);
        controls
            .change(Deed::Use, Press::Pad(PadButton::South))
            .unwrap();
        assert_eq!(controls.layout(), None);
    }

    #[test]
    fn changed_controls_come_back_from_their_file_and_a_bad_line_keeps_the_default() {
        let mut controls = Controls::<Deed>::default();
        controls
            .change(Deed::Use, Press::Key(KeyCode::KeyF))
            .unwrap();
        controls
            .change(Deed::Run, Press::Key(KeyCode::KeyF))
            .unwrap();
        controls
            .change(Deed::Lamp, Press::Mouse(MouseButton::Other(7)))
            .unwrap();
        controls.lay_out(1);
        controls.dead_zone = 35;
        let (read, messages) = Controls::<Deed>::parse(&controls.to_text());
        assert_eq!(messages, Vec::<String>::new());
        assert_eq!(read.to_text(), controls.to_text());
        assert_eq!(read.shown(Deed::Use, Device::Keys), "not set");
        let bad = "use=key:Nope\nrun=key:Escape\nstick_dead_zone=99\nfly=key:KeyF\n";
        let (read, messages) = Controls::<Deed>::parse(bad);
        assert_eq!((read, messages.len()), (Controls::default(), 4));
    }

    #[test]
    fn keys_are_shown_in_words() {
        let shown = |code| Press::Key(code).shown(Names::Xbox);
        assert_eq!(shown(KeyCode::KeyE), "E");
        assert_eq!(shown(KeyCode::Digit4), "4");
        assert_eq!(shown(KeyCode::ArrowUp), "Up");
        assert_eq!(shown(KeyCode::ShiftLeft), "Left shift");
        assert_eq!(shown(KeyCode::ControlRight), "Right control");
        assert_eq!(shown(KeyCode::PageDown), "Page Down");
        assert_eq!(shown(KeyCode::Space), "Space");
    }
}
