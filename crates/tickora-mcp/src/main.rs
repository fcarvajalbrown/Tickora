use std::process::ExitCode;

use tickora_mcp::Registry;

fn main() -> ExitCode {
    tickora_mcp::run(Registry::builtin())
}
