use std::process::ExitCode;

fn main() -> ExitCode {
    tickora_app::run::<rooms::game::Window>()
}
