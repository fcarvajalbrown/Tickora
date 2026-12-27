use winit::keyboard::KeyCode;

use crate::bindings::Press;
use crate::pad::PadButton;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    Pick,
    Back,
}

pub fn nav(press: Press) -> Option<Nav> {
    match press {
        Press::Key(KeyCode::ArrowUp | KeyCode::KeyW) | Press::Pad(PadButton::Up) => Some(Nav::Up),
        Press::Key(KeyCode::ArrowDown | KeyCode::KeyS) | Press::Pad(PadButton::Down) => {
            Some(Nav::Down)
        }
        Press::Key(KeyCode::ArrowLeft | KeyCode::KeyA) | Press::Pad(PadButton::Left) => {
            Some(Nav::Left)
        }
        Press::Key(KeyCode::ArrowRight | KeyCode::KeyD) | Press::Pad(PadButton::Right) => {
            Some(Nav::Right)
        }
        Press::Key(KeyCode::Enter | KeyCode::Space | KeyCode::KeyE)
        | Press::Pad(PadButton::South) => Some(Nav::Pick),
        Press::Key(KeyCode::Escape) | Press::Pad(PadButton::East | PadButton::Start) => {
            Some(Nav::Back)
        }
        _ => None,
    }
}

pub fn stepped(selected: usize, nav: Nav, count: usize) -> usize {
    match nav {
        Nav::Up | Nav::Left if count > 0 => (selected + count - 1) % count,
        Nav::Down | Nav::Right if count > 0 => (selected + 1) % count,
        _ => selected,
    }
}

pub fn scrolled(selected: usize, nav: Nav) -> usize {
    match nav {
        Nav::Up => selected.saturating_sub(1),
        Nav::Down => selected + 1,
        _ => selected,
    }
}
