use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use tickora_render::AdapterChoice;
use winit::event_loop::EventLoop;

use crate::game::Game;
use crate::options::{self, Options};
use crate::session::{self, Summary};
use crate::{measure, window};

const DONE: u8 = 0;
const FAILED: u8 = 1;
const UNUSABLE: u8 = 2;

pub fn run<G: Game>() -> ExitCode {
    ExitCode::from(run_from::<G>(std::env::args().skip(1)))
}

pub fn run_from<G: Game>(arguments: impl IntoIterator<Item = String>) -> u8 {
    let options = match options::parse(arguments, G::HAS_MENU) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            return UNUSABLE;
        }
    };
    if options.help {
        println!("{}", options::help(G::NAME, G::HAS_MENU, G::HELP));
        return DONE;
    }
    if let Some(path) = &options.replay {
        return replay::<G>(path);
    }
    if let (Some(seconds), true) = (options.measure, options.headless) {
        return report(measure_headless::<G>(&options, seconds));
    }
    report(play::<G>(options))
}

fn report(result: Result<(), String>) -> u8 {
    match result {
        Ok(()) => DONE,
        Err(error) => {
            eprintln!("{error}");
            FAILED
        }
    }
}

fn measure_headless<G: Game>(options: &Options, seconds: f64) -> Result<(), String> {
    let choice = match AdapterChoice::from_env()? {
        AdapterChoice::Auto => AdapterChoice::Hardware,
        chosen => chosen,
    };
    print!("{}", measure::headless::<G>(options, seconds, choice)?);
    Ok(())
}

fn play<G: Game>(options: Options) -> Result<(), String> {
    let clock = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seed = options.seed.unwrap_or(clock.as_nanos() as u64);
    let path = session::new_path(Path::new(G::SESSIONS), clock.as_secs());
    let event_loop =
        EventLoop::new().map_err(|e| format!("cannot start the window system: {e}"))?;
    let mut app = window::App::<G>::new(options, seed, path);
    let ran = event_loop.run_app(&mut app);
    let error = app.error.take();
    drop(app);
    ran.map_err(|e| format!("the window system failed: {e}"))?;
    error.map_or(Ok(()), Err)
}

fn replay<G: Game>(path: &Path) -> u8 {
    let (log, saved) = match session::load(path) {
        Ok(loaded) => loaded,
        Err(error) => {
            eprintln!("{error}");
            return UNUSABLE;
        }
    };
    let start = saved.start.as_deref();
    let (fresh, sim) = match (G::sim_at(saved.seed, start), G::sim_at(saved.seed, start)) {
        (Ok(fresh), Ok(sim)) => (fresh, sim),
        (Err(error), _) | (_, Err(error)) => {
            eprintln!("{error}");
            return UNUSABLE;
        }
    };
    let runner = session::replay(sim, &log, saved.seed, saved.ticks);
    let got = Summary::of(&runner, saved.seed, start);
    println!("seed: {}  ticks: {}", saved.seed, saved.ticks);
    println!(
        "state_hash: saved {:016x} replayed {:016x}",
        saved.state_hash, got.state_hash
    );
    println!(
        "replay_hash: saved {:016x} replayed {:016x}",
        saved.replay_hash, got.replay_hash
    );
    for line in G::replay_lines(&fresh, runner.sim()) {
        println!("{line}");
    }
    if got == saved {
        println!("match");
        DONE
    } else {
        println!("MISMATCH");
        FAILED
    }
}
