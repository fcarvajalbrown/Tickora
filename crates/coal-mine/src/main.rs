use std::process::ExitCode;

use coal_mine::play::Play;

fn main() -> ExitCode {
    tickora_app::run::<Play>()
}
