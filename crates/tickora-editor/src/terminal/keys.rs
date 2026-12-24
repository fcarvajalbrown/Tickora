use alacritty_terminal::term::TermMode;
use egui::{Event, ImeEvent, Key, Modifiers};

const CTRL_C: u8 = 0x03;
const CTRL_V: u8 = 0x16;
const CTRL_X: u8 = 0x18;
const ESCAPE: u8 = 0x1b;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goes {
    PageUp,
    PageDown,
    Top,
    Bottom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    Send(Vec<u8>),
    Compose(String),
    Copy,
    AskForClipboard,
    Scroll(Goes),
    Larger,
    Smaller,
    UsualSize,
}

#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub mode: TermMode,
    pub modifiers: Modifiers,
    pub has_selection: bool,
}

pub fn read(events: &[Event], now: Now) -> Vec<Wish> {
    let mut wishes = Vec::new();
    let mut alt = now.modifiers.alt && !now.modifiers.ctrl;
    for (at, event) in events.iter().enumerate() {
        let wish = match event {
            Event::Text(text) => {
                let mut bytes = Vec::from(text.as_bytes());
                if alt {
                    bytes.insert(0, ESCAPE);
                }
                Some(Wish::Send(bytes))
            }
            Event::Ime(ImeEvent::Preedit { text, .. }) => Some(Wish::Compose(text.clone())),
            Event::Ime(ImeEvent::Commit(text)) => {
                wishes.push(Wish::Compose(String::new()));
                Some(Wish::Send(text.clone().into_bytes()))
            }
            Event::Copy if cfg!(windows) && now.has_selection => Some(Wish::Copy),
            Event::Copy => Some(Wish::Send(vec![CTRL_C])),
            Event::Cut if now.modifiers.shift && !now.modifiers.ctrl => {
                Some(Wish::Send(b"\x1b[3;2~".to_vec()))
            }
            Event::Cut => Some(Wish::Send(vec![CTRL_X])),
            Event::Paste(text) => Some(Wish::Send(pasted(text, now.mode))),
            Event::PasteImage(_) if cfg!(windows) => Some(Wish::Send(b"\x1bv".to_vec())),
            Event::PasteImage(_) => Some(Wish::Send(vec![CTRL_V])),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                alt = modifiers.alt && !modifiers.ctrl;
                let writes = matches!(events.get(at + 1), Some(Event::Text(_)));
                own(*key, *modifiers, now.mode).or_else(|| {
                    let bytes = encode(*key, *modifiers, now.mode, writes);
                    bytes.map(Wish::Send)
                })
            }
            _ => None,
        };
        wishes.extend(wish);
    }
    wishes
}

fn own(key: Key, modifiers: Modifiers, mode: TermMode) -> Option<Wish> {
    let Modifiers {
        alt, ctrl, shift, ..
    } = modifiers;
    let scrolls = !mode.contains(TermMode::ALT_SCREEN);
    match (key, ctrl, shift, alt) {
        (Key::Plus | Key::Equals, true, _, false) => Some(Wish::Larger),
        (Key::Minus, true, false, false) => Some(Wish::Smaller),
        (Key::Num0, true, false, false) => Some(Wish::UsualSize),
        (Key::C, true, true, false) => Some(Wish::Copy),
        (Key::V, true, true, false) => Some(Wish::AskForClipboard),
        (Key::PageUp, false, true, false) if scrolls => Some(Wish::Scroll(Goes::PageUp)),
        (Key::PageDown, false, true, false) if scrolls => Some(Wish::Scroll(Goes::PageDown)),
        (Key::Home, false, true, false) if scrolls => Some(Wish::Scroll(Goes::Top)),
        (Key::End, false, true, false) if scrolls => Some(Wish::Scroll(Goes::Bottom)),
        _ => None,
    }
}

pub fn pasted(text: &str, mode: TermMode) -> Vec<u8> {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    if !mode.contains(TermMode::BRACKETED_PASTE) {
        return text.into_bytes();
    }
    let inside = text.replace(['\x1b', '\x03'], "");
    format!("\x1b[200~{inside}\x1b[201~").into_bytes()
}

fn encode(key: Key, modifiers: Modifiers, mode: TermMode, writes: bool) -> Option<Vec<u8>> {
    let Modifiers {
        alt, ctrl, shift, ..
    } = modifiers;
    let held = 1 + u8::from(shift) + 2 * u8::from(alt) + 4 * u8::from(ctrl);
    if let Some(end) = letter_after_escape(key) {
        let plain = held == 1;
        let function = matches!(key, Key::F1 | Key::F2 | Key::F3 | Key::F4);
        let start = if function || mode.contains(TermMode::APP_CURSOR) {
            'O'
        } else {
            '['
        };
        return Some(if plain {
            format!("\x1b{start}{end}").into_bytes()
        } else {
            format!("\x1b[1;{held}{end}").into_bytes()
        });
    }
    if let Some(number) = number_after_escape(key) {
        return Some(match held {
            1 => format!("\x1b[{number}~").into_bytes(),
            _ => format!("\x1b[{number};{held}~").into_bytes(),
        });
    }
    let byte = match key {
        Key::Enter if shift && !alt => Some(b'\n'),
        Key::Enter => Some(b'\r'),
        Key::Tab if shift => return Some(b"\x1b[Z".to_vec()),
        Key::Tab => Some(b'\t'),
        Key::Escape => Some(ESCAPE),
        Key::Backspace if ctrl && cfg!(windows) => Some(0x08),
        Key::Backspace if ctrl => Some(0x17),
        Key::Backspace => Some(0x7f),
        _ if writes => None,
        _ if ctrl => control(key),
        _ if alt => written(key, shift),
        _ => None,
    }?;
    Some(if alt { vec![ESCAPE, byte] } else { vec![byte] })
}

fn letter_after_escape(key: Key) -> Option<char> {
    Some(match key {
        Key::ArrowUp => 'A',
        Key::ArrowDown => 'B',
        Key::ArrowRight => 'C',
        Key::ArrowLeft => 'D',
        Key::End => 'F',
        Key::Home => 'H',
        Key::F1 => 'P',
        Key::F2 => 'Q',
        Key::F3 => 'R',
        Key::F4 => 'S',
        _ => return None,
    })
}

fn number_after_escape(key: Key) -> Option<u8> {
    Some(match key {
        Key::Insert => 2,
        Key::Delete => 3,
        Key::PageUp => 5,
        Key::PageDown => 6,
        Key::F5 => 15,
        Key::F6 => 17,
        Key::F7 => 18,
        Key::F8 => 19,
        Key::F9 => 20,
        Key::F10 => 21,
        Key::F11 => 23,
        Key::F12 => 24,
        Key::F13 => 25,
        Key::F14 => 26,
        Key::F15 => 28,
        Key::F16 => 29,
        Key::F17 => 31,
        Key::F18 => 32,
        Key::F19 => 33,
        Key::F20 => 34,
        _ => return None,
    })
}

fn letter(key: Key) -> Option<u8> {
    match key.name().as_bytes() {
        [letter @ b'A'..=b'Z'] => Some(*letter),
        _ => None,
    }
}

fn control(key: Key) -> Option<u8> {
    if let Some(letter) = letter(key) {
        return Some(letter & 0x1f);
    }
    Some(match key {
        Key::Space | Key::Num2 => 0x00,
        Key::OpenBracket => 0x1b,
        Key::Backslash => 0x1c,
        Key::CloseBracket => 0x1d,
        Key::Num6 => 0x1e,
        Key::Minus | Key::Slash => 0x1f,
        _ => return None,
    })
}

fn written(key: Key, shift: bool) -> Option<u8> {
    if let Some(letter) = letter(key) {
        return Some(if shift {
            letter
        } else {
            letter.to_ascii_lowercase()
        });
    }
    match key.symbol_or_name().as_bytes() {
        _ if key == Key::Space => Some(b' '),
        [sign @ 0x21..=0x7e] => Some(*sign),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL: Modifiers = Modifiers {
        ctrl: true,
        command: true,
        ..Modifiers::NONE
    };

    fn press(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn wishes(events: &[Event], mode: TermMode) -> Vec<Wish> {
        let now = Now {
            mode,
            modifiers: Modifiers::NONE,
            has_selection: false,
        };
        read(events, now)
    }

    fn sent(events: &[Event], mode: TermMode) -> String {
        let bytes = wishes(events, mode)
            .into_iter()
            .flat_map(|wish| match wish {
                Wish::Send(bytes) => bytes,
                other => panic!("{other:?} is not sent"),
            });
        String::from_utf8(bytes.collect()).unwrap()
    }

    #[test]
    fn every_key_sends_what_xterm_sends() {
        let none = Modifiers::NONE;
        let shift = Modifiers::SHIFT;
        let alt = Modifiers::ALT;
        for (key, modifiers, bytes) in [
            (Key::Enter, none, "\r"),
            (Key::Enter, shift, "\n"),
            (Key::Enter, alt, "\x1b\r"),
            (Key::Tab, none, "\t"),
            (Key::Tab, shift, "\x1b[Z"),
            (Key::Escape, none, "\x1b"),
            (Key::Backspace, none, "\x7f"),
            (Key::Backspace, alt, "\x1b\x7f"),
            (Key::ArrowUp, none, "\x1b[A"),
            (Key::ArrowLeft, CTRL, "\x1b[1;5D"),
            (Key::ArrowRight, shift, "\x1b[1;2C"),
            (Key::Home, none, "\x1b[H"),
            (Key::End, none, "\x1b[F"),
            (Key::End, CTRL, "\x1b[1;5F"),
            (Key::Insert, none, "\x1b[2~"),
            (Key::Delete, none, "\x1b[3~"),
            (Key::Delete, CTRL, "\x1b[3;5~"),
            (Key::PageUp, none, "\x1b[5~"),
            (Key::F1, none, "\x1bOP"),
            (Key::F4, shift, "\x1b[1;2S"),
            (Key::F5, none, "\x1b[15~"),
            (Key::F12, CTRL, "\x1b[24;5~"),
            (Key::A, CTRL, "\x01"),
            (Key::D, CTRL, "\x04"),
            (Key::Z, CTRL, "\x1a"),
            (Key::Space, CTRL, "\0"),
            (Key::OpenBracket, CTRL, "\x1b"),
            (Key::Minus, CTRL | shift, "\x1f"),
            (Key::B, alt, "\x1bb"),
            (Key::B, alt | shift, "\x1bB"),
            (Key::Period, alt, "\x1b."),
            (Key::B, CTRL | alt, "\x1b\x02"),
        ] {
            let events = [press(key, modifiers)];
            let name = format!("{key:?} with {modifiers:?}");
            assert_eq!(sent(&events, TermMode::default()), bytes, "{name}");
        }
        let cursor = TermMode::APP_CURSOR;
        assert_eq!(sent(&[press(Key::ArrowUp, none)], cursor), "\x1bOA");
        assert_eq!(sent(&[press(Key::Home, none)], cursor), "\x1bOH");
        assert_eq!(sent(&[press(Key::ArrowUp, CTRL)], cursor), "\x1b[1;5A");
    }

    #[test]
    fn a_letter_is_sent_once_with_accents_dead_keys_and_alt_gr() {
        let text = |text: &str| Event::Text(text.to_string());
        let none = Modifiers::NONE;
        let mode = TermMode::default();
        let typed = |events: &[Event]| sent(events, mode);
        assert_eq!(typed(&[press(Key::A, none), text("a")]), "a");
        assert_eq!(typed(&[press(Key::Semicolon, none), text("ñ")]), "ñ");
        assert_eq!(typed(&[press(Key::Quote, none)]), "");
        let accent = [press(Key::Quote, none), press(Key::A, none), text("á")];
        assert_eq!(typed(&accent), "á");
        assert_eq!(typed(&[press(Key::Num2, none), text("@")]), "@");
        let alt_gr = CTRL | Modifiers::ALT;
        assert_eq!(typed(&[press(Key::Q, alt_gr), text("@")]), "@");
        let with_alt = [press(Key::B, Modifiers::ALT), text("b")];
        assert_eq!(typed(&with_alt), "\x1bb");
        let released = Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: none,
        };
        assert_eq!(typed(&[released]), "");
        let japanese = Event::Ime(ImeEvent::Commit("日本".to_string()));
        assert_eq!(
            wishes(&[japanese], mode),
            [
                Wish::Compose(String::new()),
                Wish::Send("日本".as_bytes().to_vec())
            ]
        );
    }

    #[test]
    fn copy_and_interrupt_share_a_key_as_on_the_system() {
        let mode = TermMode::default();
        let selected = Now {
            mode,
            modifiers: CTRL,
            has_selection: true,
        };
        let wanted = if cfg!(windows) {
            Wish::Copy
        } else {
            Wish::Send(vec![CTRL_C])
        };
        assert_eq!(read(&[Event::Copy], selected), [wanted]);
        assert_eq!(wishes(&[Event::Copy], mode), [Wish::Send(vec![CTRL_C])]);
        let both = CTRL | Modifiers::SHIFT;
        assert_eq!(wishes(&[press(Key::C, both)], mode), [Wish::Copy]);
        assert_eq!(
            wishes(&[press(Key::V, both)], mode),
            [Wish::AskForClipboard]
        );
        assert_eq!(wishes(&[Event::Cut], mode), [Wish::Send(vec![CTRL_X])]);
    }

    #[test]
    fn pasted_text_cannot_leave_its_brackets() {
        let text = Event::Paste("one\ntwo\x1b[201~rm\r\n".to_string());
        let plain = sent(std::slice::from_ref(&text), TermMode::default());
        assert_eq!(plain, "one\rtwo\x1b[201~rm\r");
        let inside = sent(&[text], TermMode::BRACKETED_PASTE);
        assert_eq!(inside, "\x1b[200~one\rtwo[201~rm\r\x1b[201~");
    }

    #[test]
    fn size_and_scroll_keys_are_not_sent() {
        let shift = Modifiers::SHIFT;
        let mode = TermMode::default();
        assert_eq!(wishes(&[press(Key::Plus, CTRL)], mode), [Wish::Larger]);
        assert_eq!(wishes(&[press(Key::Minus, CTRL)], mode), [Wish::Smaller]);
        assert_eq!(wishes(&[press(Key::Num0, CTRL)], mode), [Wish::UsualSize]);
        let page = [press(Key::PageUp, shift)];
        assert_eq!(wishes(&page, mode), [Wish::Scroll(Goes::PageUp)]);
        assert_eq!(sent(&page, TermMode::ALT_SCREEN), "\x1b[5;2~");
    }
}
