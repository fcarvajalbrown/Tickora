use tickora_core::console::{LONGEST_LINE, Line};
use tickora_core::input::InputCodec;
use tickora_mcp::game::{self, Field, Form, Words};

pub const MOST_LOOK: i32 = 36_000;
const MOST_PLACE: i32 = u16::MAX as i32;
const MOST_ROW: i32 = 1_000;
const MOST_NOTCHES: i32 = 100;
const CONSOLE: &str = "console";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Move { forward: i8, right: i8 },
    Run(bool),
    Look { yaw: i32, pitch: i32 },
    Lamp,
    Use,
    Restart,
    Lean { forward: i8, right: i8 },
    NotSaved { place: u16 },
    Pack,
    Journal,
    Page(u16),
    Close,
    UseItem(u16),
    Combine { row: u16, with: u16 },
    Drop(u16),
    LetGo,
    Throw,
    Turn { yaw: i32, pitch: i32 },
    Farther { notches: i32 },
    Jump,
    Crouch(bool),
    Console(Line),
}

const fn whole(name: &'static str, limit: i32) -> Field {
    Field::Whole { name, limit }
}

const fn form(name: &'static str, fields: &'static [Field]) -> Form {
    Form { name, fields }
}

impl Words for Command {
    const FORMS: &'static [Form] = &[
        form("move", &[whole("forward", 1), whole("right", 1)]),
        form("run", &[Field::Flag("on")]),
        form(
            "look",
            &[whole("yaw", MOST_LOOK), whole("pitch", MOST_LOOK)],
        ),
        form("lamp", &[]),
        form("use", &[]),
        form("restart", &[]),
        form("lean", &[whole("forward", 100), whole("right", 100)]),
        form("not_saved", &[whole("place", MOST_PLACE)]),
        form("pack", &[]),
        form("journal", &[]),
        form("page", &[whole("number", MOST_ROW)]),
        form("close", &[]),
        form("use_item", &[whole("row", MOST_ROW)]),
        form(
            "combine",
            &[whole("row", MOST_ROW), whole("with", MOST_ROW)],
        ),
        form("drop", &[whole("row", MOST_ROW)]),
        form("let_go", &[]),
        form("throw", &[]),
        form(
            "turn",
            &[whole("yaw", MOST_LOOK), whole("pitch", MOST_LOOK)],
        ),
        form("farther", &[whole("notches", MOST_NOTCHES)]),
        form("jump", &[]),
        form("crouch", &[Field::Flag("on")]),
        form(
            CONSOLE,
            &[Field::Text {
                name: "line",
                most: LONGEST_LINE,
            }],
        ),
    ];

    fn say(&self) -> (&'static str, Vec<i32>) {
        match *self {
            Command::Move { forward, right } => ("move", vec![forward.into(), right.into()]),
            Command::Run(on) => ("run", vec![on.into()]),
            Command::Look { yaw, pitch } => ("look", vec![yaw, pitch]),
            Command::Lamp => ("lamp", vec![]),
            Command::Use => ("use", vec![]),
            Command::Restart => ("restart", vec![]),
            Command::Lean { forward, right } => ("lean", vec![forward.into(), right.into()]),
            Command::NotSaved { place } => ("not_saved", vec![place.into()]),
            Command::Pack => ("pack", vec![]),
            Command::Journal => ("journal", vec![]),
            Command::Page(number) => ("page", vec![number.into()]),
            Command::Close => ("close", vec![]),
            Command::UseItem(row) => ("use_item", vec![row.into()]),
            Command::Combine { row, with } => ("combine", vec![row.into(), with.into()]),
            Command::Drop(row) => ("drop", vec![row.into()]),
            Command::LetGo => ("let_go", vec![]),
            Command::Throw => ("throw", vec![]),
            Command::Turn { yaw, pitch } => ("turn", vec![yaw, pitch]),
            Command::Farther { notches } => ("farther", vec![notches]),
            Command::Jump => ("jump", vec![]),
            Command::Crouch(on) => ("crouch", vec![on.into()]),
            Command::Console(_) => (CONSOLE, vec![]),
        }
    }

    fn hear(name: &str, values: &[i32]) -> Option<Self> {
        Some(match (name, values) {
            ("move", &[forward, right]) => Command::Move {
                forward: forward as i8,
                right: right as i8,
            },
            ("run", &[on]) => Command::Run(on != 0),
            ("look", &[yaw, pitch]) => Command::Look { yaw, pitch },
            ("lamp", []) => Command::Lamp,
            ("use", []) => Command::Use,
            ("restart", []) => Command::Restart,
            ("lean", &[forward, right]) => Command::Lean {
                forward: forward as i8,
                right: right as i8,
            },
            ("not_saved", &[place]) => Command::NotSaved {
                place: u16::try_from(place).ok()?,
            },
            ("pack", []) => Command::Pack,
            ("journal", []) => Command::Journal,
            ("page", &[number]) => Command::Page(u16::try_from(number).ok()?),
            ("close", []) => Command::Close,
            ("use_item", &[row]) => Command::UseItem(u16::try_from(row).ok()?),
            ("combine", &[row, with]) => Command::Combine {
                row: u16::try_from(row).ok()?,
                with: u16::try_from(with).ok()?,
            },
            ("drop", &[row]) => Command::Drop(u16::try_from(row).ok()?),
            ("let_go", []) => Command::LetGo,
            ("throw", []) => Command::Throw,
            ("turn", &[yaw, pitch]) => Command::Turn { yaw, pitch },
            ("farther", &[notches]) => Command::Farther { notches },
            ("jump", []) => Command::Jump,
            ("crouch", &[on]) => Command::Crouch(on != 0),
            _ => return None,
        })
    }

    fn say_text(&self) -> Option<(&'static str, &str)> {
        match self {
            Command::Console(line) => Some((CONSOLE, line.text())),
            _ => None,
        }
    }

    fn hear_text(name: &str, text: &str) -> Option<Self> {
        let line = Line::new(text).filter(|_| name == CONSOLE);
        line.map(Command::Console)
    }
}

impl InputCodec for Command {
    fn encode(&self, out: &mut Vec<u8>) {
        game::encode(self, out);
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        game::decode(bytes)
    }

    fn refusal(&self) -> Option<String> {
        game::refusal(self)
    }
}
