use tickora_core::input::InputCodec;

pub const MAX_LOOK: i32 = 36_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Move { forward: i8, right: i8 },
    Run(bool),
    Look { yaw: i32, pitch: i32 },
    Lamp,
    Use,
    Restart,
    Wind(bool),
    Hold(bool),
    Shutter,
    Begin,
    Creep(bool),
}

impl Command {
    pub fn starts_over(self) -> bool {
        matches!(self, Command::Restart | Command::Begin)
    }

    pub fn is_valid(self) -> bool {
        match self {
            Command::Move { forward, right } => {
                (-1..=1).contains(&forward) && (-1..=1).contains(&right)
            }
            Command::Look { yaw, pitch } => {
                let range = -MAX_LOOK..=MAX_LOOK;
                range.contains(&yaw) && range.contains(&pitch)
            }
            _ => true,
        }
    }
}

impl InputCodec for Command {
    fn encode(&self, out: &mut Vec<u8>) {
        match *self {
            Command::Move { forward, right } => {
                out.push(0);
                out.extend_from_slice(&forward.to_le_bytes());
                out.extend_from_slice(&right.to_le_bytes());
            }
            Command::Run(on) => out.extend_from_slice(&[1, u8::from(on)]),
            Command::Look { yaw, pitch } => {
                out.push(2);
                out.extend_from_slice(&yaw.to_le_bytes());
                out.extend_from_slice(&pitch.to_le_bytes());
            }
            Command::Lamp => out.push(3),
            Command::Use => out.push(4),
            Command::Restart => out.push(5),
            Command::Wind(on) => out.extend_from_slice(&[6, u8::from(on)]),
            Command::Hold(on) => out.extend_from_slice(&[7, u8::from(on)]),
            Command::Shutter => out.push(8),
            Command::Begin => out.push(9),
            Command::Creep(on) => out.extend_from_slice(&[10, u8::from(on)]),
        }
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let command = match *bytes {
            [0, forward, right] => Command::Move {
                forward: i8::from_le_bytes([forward]),
                right: i8::from_le_bytes([right]),
            },
            [1, on @ (0 | 1)] => Command::Run(on == 1),
            [2, a, b, c, d, e, f, g, h] => Command::Look {
                yaw: i32::from_le_bytes([a, b, c, d]),
                pitch: i32::from_le_bytes([e, f, g, h]),
            },
            [3] => Command::Lamp,
            [4] => Command::Use,
            [5] => Command::Restart,
            [6, on @ (0 | 1)] => Command::Wind(on == 1),
            [7, on @ (0 | 1)] => Command::Hold(on == 1),
            [8] => Command::Shutter,
            [9] => Command::Begin,
            [10, on @ (0 | 1)] => Command::Creep(on == 1),
            _ => return None,
        };
        command.is_valid().then_some(command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_survives_the_codec() {
        for command in [
            Command::Move {
                forward: -1,
                right: 1,
            },
            Command::Run(true),
            Command::Run(false),
            Command::Look {
                yaw: -9_000,
                pitch: 1_234,
            },
            Command::Lamp,
            Command::Use,
            Command::Restart,
            Command::Wind(true),
            Command::Wind(false),
            Command::Hold(true),
            Command::Hold(false),
            Command::Shutter,
            Command::Begin,
            Command::Creep(true),
            Command::Creep(false),
        ] {
            let mut bytes = Vec::new();
            command.encode(&mut bytes);
            assert_eq!(Command::decode(&bytes), Some(command));
        }
    }

    #[test]
    fn bad_payloads_are_refused() {
        for bytes in [
            &[][..],
            &[11],
            &[10],
            &[10, 2],
            &[1, 2],
            &[0, 5, 0],
            &[3, 0],
            &[6],
            &[6, 2],
            &[7, 2],
            &[8, 1],
            &[9, 1],
        ] {
            assert_eq!(Command::decode(bytes), None);
        }
    }
}
