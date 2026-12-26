use tickora_core::input::InputCodec;
use tickora_mcp::game::{self, Field, Form, Words};

pub const MOST_LOOK: i32 = 36_000;
const MOST_PLACE: i32 = u16::MAX as i32;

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
            _ => return None,
        })
    }
}

impl InputCodec for Command {
    fn encode(&self, out: &mut Vec<u8>) {
        game::encode(self, out);
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        game::decode(bytes)
    }
}
