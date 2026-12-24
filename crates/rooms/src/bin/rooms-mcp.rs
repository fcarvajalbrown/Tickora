use std::process::ExitCode;

use rooms::rooms::Rooms;
use tickora_mcp::{GameHost, Registry};

fn main() -> ExitCode {
    tickora_mcp::run(Registry::new().with(
        "rooms",
        "a crooked hall with a stair, a ramp, a ledge to drop from and a passage to crawl through, on real physics",
        GameHost::<Rooms>::new,
    ))
}
