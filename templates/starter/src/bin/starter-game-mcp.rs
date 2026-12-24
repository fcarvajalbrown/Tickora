use std::process::ExitCode;

use starter_game::cellar::Cellar;
use tickora_mcp::{GameHost, Registry};

fn main() -> ExitCode {
    tickora_mcp::run(Registry::new().with(
        "starter-game",
        "a dark cellar with a lamp that runs down, a creature that hears, a door and a way out",
        GameHost::<Cellar>::new,
    ))
}
