use std::process::ExitCode;

fn main() -> ExitCode {
    tickora_app::run::<starter_game::game::Window>()
}
