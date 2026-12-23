mod app;
mod audio;

use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use coal_mine::options::{self, HELP, Options};
use coal_mine::{measure, session};
use tickora_render::AdapterChoice;
use winit::event_loop::EventLoop;

fn main() -> ExitCode {
    let options = match options::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    if options.help {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if let Some(path) = &options.replay {
        return replay(path);
    }
    if let (Some(seconds), true) = (options.measure, options.headless) {
        return report(measure_headless(&options, seconds));
    }
    report(play(options))
}

fn report(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn measure_headless(options: &Options, seconds: f64) -> Result<(), String> {
    let choice = match AdapterChoice::from_env()? {
        AdapterChoice::Auto => AdapterChoice::Hardware,
        chosen => chosen,
    };
    let seed = options.seed.unwrap_or(1);
    let text = measure::headless(seed, options.window_size(), seconds, choice)?;
    print!("{text}");
    Ok(())
}

fn play(options: Options) -> Result<(), String> {
    let clock = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seed = options.seed.unwrap_or(clock.as_nanos() as u64);
    let path = session::new_path(Path::new("work/sessions"), clock.as_secs());
    let event_loop =
        EventLoop::new().map_err(|e| format!("cannot start the window system: {e}"))?;
    let mut app = app::App::new(options, seed, path);
    let ran = event_loop.run_app(&mut app);
    let error = app.error.take();
    drop(app);
    ran.map_err(|e| format!("the window system failed: {e}"))?;
    error.map_or(Ok(()), Err)
}

fn replay(path: &Path) -> ExitCode {
    let (log, saved) = match session::load(path) {
        Ok(loaded) => loaded,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let replayed = session::replay(&log, saved.seed, saved.start, saved.ticks);
    let got = replayed.summary;
    println!("seed: {}  ticks: {}", saved.seed, saved.ticks);
    println!(
        "state_hash: saved {:016x} replayed {:016x}",
        saved.state_hash, got.state_hash
    );
    println!(
        "replay_hash: saved {:016x} replayed {:016x}",
        saved.replay_hash, got.replay_hash
    );
    println!(
        "player: start {:.2} {:.2} end {:.2} {:.2}",
        replayed.start[0], replayed.start[1], replayed.end[0], replayed.end[1]
    );
    println!("outcome: {}", replayed.outcome.name());
    if got == saved {
        println!("match");
        ExitCode::SUCCESS
    } else {
        println!("MISMATCH");
        ExitCode::FAILURE
    }
}
