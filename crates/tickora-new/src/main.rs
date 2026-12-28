use std::process::ExitCode;

use tickora_new::{Order, create, engine_folder, next_steps};

const HELP: &str = "\
Usage: cargo run -p tickora-new -- <name> [options]

Writes a small first-person horror game that builds, runs and passes its tests.
The name is lower case words joined by hyphens, such as drowned-chapel.

Options:
  --path <folder>  where the game goes; the folder must not exist
                   (default: a folder with its name, beside the engine's)
  --git <url>      depend on the engine from a git repository
                   (default: on this copy of the engine, by path)
  --rev <commit>   the commit of the git repository to stay on
  --help           print this";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.iter().any(|argument| argument == "--help") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let order = match Order::read(arguments) {
        Ok(order) => order,
        Err(error) => {
            eprintln!("{error}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    match create(&engine_folder(env!("CARGO_MANIFEST_DIR")), &order) {
        Ok(folder) => {
            println!("{}", next_steps(&order.name, &folder));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
