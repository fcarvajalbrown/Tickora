use std::process::ExitCode;

fn main() -> ExitCode {
    tickora_editor::run_adding::<starter_game::game::Window>(
        &starter_game::level::home(),
        starter_game::added::to_the_level,
    )
}
