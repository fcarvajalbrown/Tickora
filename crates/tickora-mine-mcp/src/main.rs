use std::process::ExitCode;

fn main() -> ExitCode {
    tickora_mcp::run(tickora_mine_mcp::registry())
}
