use alacritty_terminal::term::TermMode;
use egui::{Modifiers, PointerButton};

const LAST_IN_OLD_FORM: usize = 222;
const MOVED: u8 = 32;
const WHEEL: u8 = 64;
const NO_BUTTON: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Press(PointerButton),
    Release(PointerButton),
    Move(Option<PointerButton>),
    WheelUp,
    WheelDown,
}

pub fn is_told(mode: TermMode, modifiers: Modifiers) -> bool {
    mode.intersects(TermMode::MOUSE_MODE) && !modifiers.shift
}

fn number(button: PointerButton) -> Option<u8> {
    match button {
        PointerButton::Primary => Some(0),
        PointerButton::Middle => Some(1),
        PointerButton::Secondary => Some(2),
        PointerButton::Extra1 | PointerButton::Extra2 => None,
    }
}

pub fn report(
    act: Act,
    [column, line]: [usize; 2],
    modifiers: Modifiers,
    mode: TermMode,
) -> Option<Vec<u8>> {
    let in_new_form = mode.contains(TermMode::SGR_MOUSE);
    let code = match act {
        Act::Press(button) => number(button)?,
        Act::Release(button) if in_new_form => number(button)?,
        Act::Release(_) => NO_BUTTON,
        Act::Move(Some(button))
            if mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) =>
        {
            number(button)? + MOVED
        }
        Act::Move(None) if mode.contains(TermMode::MOUSE_MOTION) => NO_BUTTON + MOVED,
        Act::Move(_) => return None,
        Act::WheelUp => WHEEL,
        Act::WheelDown => WHEEL + 1,
    };
    let held =
        4 * u8::from(modifiers.shift) + 8 * u8::from(modifiers.alt) + 16 * u8::from(modifiers.ctrl);
    let code = code + held;
    if in_new_form {
        let end = if matches!(act, Act::Release(_)) {
            'm'
        } else {
            'M'
        };
        return Some(format!("\x1b[<{code};{};{}{end}", column + 1, line + 1).into_bytes());
    }
    if column.max(line) > LAST_IN_OLD_FORM {
        return None;
    }
    let place = |cells: usize| cells as u8 + 33;
    Some(vec![
        0x1b,
        b'[',
        b'M',
        code + 32,
        place(column),
        place(line),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: PointerButton = PointerButton::Primary;

    fn told(act: Act, mode: TermMode) -> Option<String> {
        let bytes = report(act, [4, 9], Modifiers::NONE, mode)?;
        Some(String::from_utf8(bytes).unwrap())
    }

    #[test]
    fn presses_moves_and_the_wheel_are_told_in_the_new_form() {
        let clicks = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
        let drags = TermMode::MOUSE_DRAG | TermMode::SGR_MOUSE;
        let moves = TermMode::MOUSE_MOTION | TermMode::SGR_MOUSE;
        let is = |act, mode, words: Option<&str>| assert_eq!(told(act, mode).as_deref(), words);
        is(Act::Press(LEFT), clicks, Some("\x1b[<0;5;10M"));
        is(Act::Release(LEFT), clicks, Some("\x1b[<0;5;10m"));
        is(
            Act::Press(PointerButton::Secondary),
            clicks,
            Some("\x1b[<2;5;10M"),
        );
        is(Act::WheelUp, clicks, Some("\x1b[<64;5;10M"));
        is(Act::WheelDown, clicks, Some("\x1b[<65;5;10M"));
        is(Act::Move(Some(LEFT)), clicks, None);
        is(Act::Move(Some(LEFT)), drags, Some("\x1b[<32;5;10M"));
        is(Act::Move(None), drags, None);
        is(Act::Move(None), moves, Some("\x1b[<35;5;10M"));
    }

    #[test]
    fn the_old_form_ends_where_its_numbers_end() {
        let mode = TermMode::MOUSE_REPORT_CLICK;
        assert_eq!(told(Act::Press(LEFT), mode).as_deref(), Some("\x1b[M %*"));
        assert_eq!(told(Act::Release(LEFT), mode).as_deref(), Some("\x1b[M#%*"));
        let far = report(Act::Press(LEFT), [223, 0], Modifiers::NONE, mode);
        assert_eq!(far, None);
    }

    #[test]
    fn shift_keeps_the_mouse_for_the_editor() {
        let mode = TermMode::MOUSE_REPORT_CLICK;
        assert!(is_told(mode, Modifiers::NONE));
        assert!(!is_told(mode, Modifiers::SHIFT));
        assert!(!is_told(TermMode::default(), Modifiers::NONE));
    }
}
