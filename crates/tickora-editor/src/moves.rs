use egui::{Modifiers, PointerButton, PointerState};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseStyle {
    #[default]
    Unreal,
    Blender,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Look,
    Walk,
    Pan,
    Orbit,
    Dolly,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buttons {
    pub left: bool,
    pub middle: bool,
    pub right: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseMove {
    only: Option<MouseStyle>,
    with: Modifiers,
    buttons: Buttons,
    way: Way,
}

const LEFT: Buttons = Buttons {
    left: true,
    middle: false,
    right: false,
};
const MIDDLE: Buttons = Buttons {
    left: false,
    middle: true,
    right: false,
};
const RIGHT: Buttons = Buttons {
    left: false,
    middle: false,
    right: true,
};
const LEFT_AND_RIGHT: Buttons = Buttons {
    left: true,
    middle: false,
    right: true,
};

const fn when(only: MouseStyle, with: Modifiers, buttons: Buttons, way: Way) -> MouseMove {
    MouseMove {
        only: Some(only),
        with,
        buttons,
        way,
    }
}

const fn always(with: Modifiers, buttons: Buttons, way: Way) -> MouseMove {
    MouseMove {
        only: None,
        with,
        buttons,
        way,
    }
}

const MOVES: [MouseMove; 10] = [
    always(Modifiers::NONE, RIGHT, Way::Look),
    always(Modifiers::NONE, LEFT, Way::Walk),
    always(Modifiers::NONE, LEFT_AND_RIGHT, Way::Pan),
    when(MouseStyle::Unreal, Modifiers::NONE, MIDDLE, Way::Pan),
    when(MouseStyle::Blender, Modifiers::NONE, MIDDLE, Way::Orbit),
    when(MouseStyle::Blender, Modifiers::SHIFT, MIDDLE, Way::Pan),
    when(MouseStyle::Blender, Modifiers::CTRL, MIDDLE, Way::Dolly),
    always(Modifiers::ALT, LEFT, Way::Orbit),
    always(Modifiers::ALT, RIGHT, Way::Dolly),
    when(MouseStyle::Unreal, Modifiers::ALT, MIDDLE, Way::Pan),
];

impl Buttons {
    pub fn down(pointer: &PointerState) -> Buttons {
        Buttons::where_true(|button| pointer.button_down(button))
    }

    pub fn pressed(pointer: &PointerState) -> Buttons {
        Buttons::where_true(|button| pointer.button_pressed(button))
    }

    fn where_true(is: impl Fn(PointerButton) -> bool) -> Buttons {
        Buttons {
            left: is(PointerButton::Primary),
            middle: is(PointerButton::Middle),
            right: is(PointerButton::Secondary),
        }
    }

    pub fn any(self) -> bool {
        self != Buttons::default()
    }

    pub fn and(self, other: Buttons) -> Buttons {
        Buttons {
            left: self.left || other.left,
            middle: self.middle || other.middle,
            right: self.right || other.right,
        }
    }

    pub fn is_only_right(self) -> bool {
        self == RIGHT
    }

    fn words(self) -> &'static str {
        match (self.left, self.middle, self.right) {
            (true, _, true) => "left and right drag",
            (true, ..) => "left drag",
            (_, true, _) => "middle drag",
            _ => "right drag",
        }
    }
}

impl MouseStyle {
    pub const ALL: [MouseStyle; 2] = [MouseStyle::Unreal, MouseStyle::Blender];

    pub fn name(self) -> &'static str {
        match self {
            MouseStyle::Unreal => "Unreal",
            MouseStyle::Blender => "Blender",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            MouseStyle::Unreal => "The middle button pans",
            MouseStyle::Blender => {
                "The middle button orbits, with Shift it pans, with Ctrl it zooms"
            }
        }
    }

    pub fn moves(self) -> impl Iterator<Item = MouseMove> {
        let here = move |known: &MouseMove| known.only.is_none_or(|only| only == self);
        MOVES.into_iter().filter(here)
    }

    pub fn way(self, buttons: Buttons, held: Modifiers) -> Option<Way> {
        let find = |with: Modifiers| {
            let same = |known: &MouseMove| known.buttons == buttons && known.with == with;
            self.moves().find(same).map(|known| known.way)
        };
        let held = Modifiers {
            alt: held.alt,
            ctrl: held.ctrl || held.command,
            shift: held.shift,
            ..Modifiers::NONE
        };
        find(held).or_else(|| find(Modifiers::NONE))
    }

    pub fn camera_goes_with_the_mouse(self) -> bool {
        self == MouseStyle::Unreal
    }
}

impl MouseMove {
    pub fn mouse(self) -> String {
        let with = [
            (self.with.ctrl, "Ctrl + "),
            (self.with.alt, "Alt + "),
            (self.with.shift, "Shift + "),
        ];
        let with = with.into_iter().filter(|(is, _)| *is);
        let mut words: String = with.map(|(_, words)| words).collect();
        words.push_str(self.buttons.words());
        words[..1].to_uppercase() + &words[1..]
    }

    pub fn does(self) -> &'static str {
        match self.way {
            Way::Look => "Look around; the keys below fly",
            Way::Walk => "Go forward and back, turn left and right",
            Way::Pan => "Pan: slide sideways, up and down",
            Way::Orbit => "Orbit round the selection, or the point looked at",
            Way::Dolly => "Move nearer or farther",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_style_has_one_way_for_each_hold_and_other_keys_do_not_matter() {
        for style in MouseStyle::ALL {
            for one in style.moves() {
                let same = |other: &MouseMove| other.mouse() == one.mouse();
                assert_eq!(style.moves().filter(same).count(), 1, "{}", one.mouse());
                assert_eq!(style.way(one.buttons, one.with), Some(one.way));
            }
            assert_eq!(style.way(RIGHT, Modifiers::SHIFT), Some(Way::Look));
        }
        let middle = |style: MouseStyle, held| style.way(MIDDLE, held);
        assert_eq!(middle(MouseStyle::Unreal, Modifiers::NONE), Some(Way::Pan));
        let blender = [Modifiers::NONE, Modifiers::SHIFT, Modifiers::COMMAND];
        let blender = blender.map(|held| middle(MouseStyle::Blender, held).unwrap());
        assert_eq!(blender, [Way::Orbit, Way::Pan, Way::Dolly]);
    }
}
