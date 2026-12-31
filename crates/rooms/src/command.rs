use tickora_core::input::InputCodec;
use tickora_mcp::game::{self, Field, Form, Words};

pub const MOST_LOOK: i32 = 36_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Move { forward: i8, right: i8 },
    Run(bool),
    Crouch(bool),
    Jump,
    Look { yaw: i32, pitch: i32 },
    Lamp,
    Restart,
    Use,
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
        form("crouch", &[Field::Flag("on")]),
        form("jump", &[]),
        form(
            "look",
            &[whole("yaw", MOST_LOOK), whole("pitch", MOST_LOOK)],
        ),
        form("lamp", &[]),
        form("restart", &[]),
        form("use", &[]),
    ];

    fn say(&self) -> (&'static str, Vec<i32>) {
        match *self {
            Command::Move { forward, right } => ("move", vec![forward.into(), right.into()]),
            Command::Run(on) => ("run", vec![on.into()]),
            Command::Crouch(on) => ("crouch", vec![on.into()]),
            Command::Jump => ("jump", vec![]),
            Command::Look { yaw, pitch } => ("look", vec![yaw, pitch]),
            Command::Lamp => ("lamp", vec![]),
            Command::Restart => ("restart", vec![]),
            Command::Use => ("use", vec![]),
        }
    }

    fn hear(name: &str, values: &[i32]) -> Option<Self> {
        Some(match (name, values) {
            ("move", &[forward, right]) => Command::Move {
                forward: forward as i8,
                right: right as i8,
            },
            ("run", &[on]) => Command::Run(on != 0),
            ("crouch", &[on]) => Command::Crouch(on != 0),
            ("jump", []) => Command::Jump,
            ("look", &[yaw, pitch]) => Command::Look { yaw, pitch },
            ("lamp", []) => Command::Lamp,
            ("restart", []) => Command::Restart,
            ("use", []) => Command::Use,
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

    fn refusal(&self) -> Option<String> {
        game::refusal(self)
    }
}
