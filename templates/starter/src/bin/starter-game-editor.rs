use std::process::ExitCode;

fn main() -> ExitCode {
    tickora_editor::run::<starter_game::game::Window>(&starter_game::level::home())
}
