use std::panic::{self, AssertUnwindSafe, PanicHookInfo};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tickora_render::AdapterChoice;
use winit::event_loop::EventLoop;

use crate::game::{Game, Place};
use crate::leash::Leash;
use crate::options::{self, Offers, Options};
use crate::pacing::TICK_RATE;
use crate::session::{self, Summary, said};
use crate::{crash, data, measure, report, starts, window};

const TICK: Duration = Duration::from_nanos(1_000_000_000 / TICK_RATE as u64);

const DONE: u8 = 0;
const FAILED: u8 = 1;
const UNUSABLE: u8 = 2;

pub fn run<G: Game>() -> ExitCode {
    ExitCode::from(run_from::<G>(std::env::args().skip(1)))
}

pub fn run_from<G: Game>(arguments: impl IntoIterator<Item = String>) -> u8 {
    let offers = Offers {
        menu: G::HAS_MENU,
        project: G::HAS_PROJECT,
    };
    let options = match options::parse(arguments, offers) {
        Ok(options) => options,
        Err(error) => return finish::<G>(Err((UNUSABLE, error))),
    };
    if options.help {
        let help = options::help(
            G::NAME,
            offers,
            &G::starts(options.project.as_deref()),
            G::HELP,
        );
        return finish::<G>(Ok((DONE, help)));
    }
    let mut options = options;
    if let Some(path) = &options.replay {
        let default = || data::home(G::NAME, G::FOLDER).folder;
        let folder = options.data.clone().unwrap_or_else(default);
        let path = session_file::<G>(path, &folder);
        if options.measure.is_none() {
            return finish::<G>(replay::<G>(&path, options.project.as_deref()));
        }
        options.replay = Some(path);
    }
    if let Err(error) = starts::check::<G>(options.place()) {
        return finish::<G>(Err((UNUSABLE, error)));
    }
    if let (Some(seconds), true) = (options.measure, options.headless) {
        let measured = measure_headless::<G>(&options, seconds);
        return match measured {
            Ok(told) => {
                let is_wrong = told.mismatch || told.too_slow.is_some();
                let code = if is_wrong { FAILED } else { DONE };
                finish::<G>(Ok((code, told.text)));
                told.too_slow.into_iter().for_each(report::tell);
                code
            }
            Err(error) => finish::<G>(Err((FAILED, error))),
        };
    }
    play_and_report::<G>(options)
}

fn finish<G: Game>(answer: Result<(u8, String), (u8, String)>) -> u8 {
    match answer {
        Ok((code, text)) => {
            report::answer(G::TITLE, &text);
            code
        }
        Err((code, error)) => {
            report::failed(G::TITLE, &error, None);
            code
        }
    }
}

fn session_file<G: Game>(path: &Path, folder: &Path) -> PathBuf {
    if path.exists() {
        return path.to_path_buf();
    }
    let saved = data::existing(folder, Path::new(G::SESSIONS).join(path));
    if saved.exists() {
        saved
    } else {
        path.to_path_buf()
    }
}

fn play_and_report<G: Game>(mut options: Options) -> u8 {
    let mut news = None;
    if !options.headless && options.data.is_none() {
        let home = data::home(G::NAME, G::FOLDER);
        options.data = Some(home.folder);
        news = home.news;
    }
    let data = options.data.clone();
    let log = data.as_deref().and_then(report::open);
    report::note(format!(
        "{} on Tickora {}",
        G::NAME,
        env!("CARGO_PKG_VERSION")
    ));
    if let Some(news) = news {
        report::note(news);
    }
    let print = panic::take_hook();
    let place = Arc::new(Mutex::new(String::new()));
    let seen = place.clone();
    panic::set_hook(Box::new(move |info: &PanicHookInfo| {
        report::note(info);
        if let Some(at) = info.location() {
            *seen.lock().unwrap_or_else(PoisonError::into_inner) = format!(" ({at})");
        }
        print(info);
    }));
    let played = panic::catch_unwind(AssertUnwindSafe(|| play::<G>(options)));
    let error = match played {
        Ok(Ok(code)) => return code,
        Ok(Err(error)) => error,
        Err(panic) => {
            let place = place.lock().unwrap_or_else(PoisonError::into_inner);
            format!("The game had to stop.\nDetails: {}{place}", said(&*panic))
        }
    };
    let kept = data.map(|data| crash::keep(&data, G::NAME, &error, unix_seconds()));
    let kept = kept.transpose().unwrap_or_else(|reason| {
        report::note(format!("no crash folder: {reason}"));
        None
    });
    report::failed(G::TITLE, &error, kept.or(log).as_deref());
    FAILED
}

fn measure_headless<G: Game>(options: &Options, seconds: f64) -> Result<measure::Measured, String> {
    let choice = match AdapterChoice::from_env()? {
        AdapterChoice::Auto => AdapterChoice::Hardware,
        chosen => chosen,
    };
    measure::headless::<G>(options, seconds, choice)
}

fn since_1970() -> Duration {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.unwrap_or_default()
}

fn unix_seconds() -> u64 {
    since_1970().as_secs()
}

fn play<G: Game>(options: Options) -> Result<u8, String> {
    let leash = if options.until_input_ends {
        Leash::on_the_input()
    } else {
        Leash::default()
    };
    if let Some(ticks) = options.ticks {
        let summary = play_unseen::<G>(&options, ticks, &leash)?;
        report::answer(G::TITLE, &summary.to_text());
        return Ok(DONE);
    }
    let clock = since_1970();
    let seed = options.seed.unwrap_or(clock.as_nanos() as u64);
    let folder = options.data.clone().unwrap_or_default();
    let path = recorded_to(&options, &folder.join(G::SESSIONS), clock.as_secs());
    let event_loop = EventLoop::new().map_err(report::no_desktop)?;
    let mut app = window::App::<G>::new(options, seed, path, leash)?;
    let ran = event_loop.run_app(&mut app);
    let (error, too_slow) = (app.error.take(), app.too_slow.take());
    drop(app);
    ran.map_err(|e| format!("the window system failed: {e}"))?;
    if let Some(error) = error {
        return Err(error);
    }
    let code = if too_slow.is_some() { FAILED } else { DONE };
    too_slow.into_iter().for_each(report::tell);
    Ok(code)
}

fn recorded_to(options: &Options, sessions: &Path, unix_seconds: u64) -> PathBuf {
    let chosen = options.record.clone();
    chosen.unwrap_or_else(|| session::new_path(sessions, unix_seconds))
}

fn play_unseen<G: Game>(options: &Options, ticks: u64, leash: &Leash) -> Result<Summary, String> {
    let mut game: G = starts::open(options.seed.unwrap_or(1), options)?;
    game.stage_mut().never_pause();
    if let Some(path) = &options.record {
        game.stage_mut().record_to(path.clone());
    }
    for _ in 0..ticks {
        if leash.is_let_go() {
            break;
        }
        game.elapsed(TICK);
        game.tick();
        game.stage_mut().save_if_due(Instant::now());
    }
    Ok(game.stage().summary())
}

fn replay<G: Game>(path: &Path, project: Option<&Path>) -> Result<(u8, String), (u8, String)> {
    let unusable = |error| (UNUSABLE, error);
    let (log, saved) = session::load(path).map_err(unusable)?;
    let start = saved.start.as_deref();
    let place = Place { project, start };
    let fresh = G::sim_at(saved.seed, place).map_err(unusable)?;
    let sim = G::sim_at(saved.seed, place).map_err(unusable)?;
    let (runner, broke) = session::replay_until_it_breaks(sim, &log, &saved);
    let got = Summary {
        level: saved.level,
        broke,
        changed: saved.changed,
        ..Summary::of(&runner, saved.seed, start)
    };
    let (code, verdict) = if got == saved {
        (DONE, "match")
    } else {
        (FAILED, "MISMATCH")
    };
    let mut lines = vec![
        format!("seed: {}  ticks: {}", saved.seed, saved.ticks),
        format!(
            "state_hash: saved {:016x} replayed {:016x}",
            saved.state_hash, got.state_hash
        ),
        format!(
            "replay_hash: saved {:016x} replayed {:016x}",
            saved.replay_hash, got.replay_hash
        ),
    ];
    if saved.level.is_some() && saved.level != starts::fingerprint::<G>(place) {
        lines.push("the level has changed since this session was saved".to_string());
    }
    if let Some(tick) = saved.changed {
        lines.push(format!(
            "the level was changed while it was played, in tick {tick}; only what came before replays the same"
        ));
    }
    match (&got.broke, &saved.broke) {
        (Some(reason), _) => lines.push(format!("broke in tick {}: {reason}", got.ticks + 1)),
        (None, Some(reason)) => lines.push(format!("did not break as it did: {reason}")),
        (None, None) => lines.extend(G::replay_lines(&fresh, runner.sim())),
    }
    lines.push(verdict.to_string());
    Ok((code, lines.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::tests::alone_with_the_log;
    use crate::toy::{BREAKS, CELLAR, Push, Toy};

    #[test]
    fn a_panic_is_reported_in_its_own_words() {
        assert_eq!(said(&"plain"), "plain");
        assert_eq!(said(&format!("made {}", 1)), "made 1");
        assert_eq!(said(&7), "");
    }

    #[test]
    fn a_game_played_unseen_saves_what_a_replay_gives_again() {
        let folder = std::env::temp_dir().join(format!("tickora-unseen-{}", std::process::id()));
        let path = folder.join("1.tkil");
        CELLAR.set("####".to_string());
        let words = [
            "--headless",
            "--ticks",
            "30",
            "--start",
            "cellar",
            "--record",
        ];
        let words = words.map(str::to_string);
        let named = path.to_string_lossy().into_owned();
        assert_eq!(run_from::<Toy>(words.into_iter().chain([named])), DONE);
        let (_, saved) = session::load::<crate::toy::Push>(&path).unwrap();
        let level = starts::fingerprint::<Toy>(Place::named("cellar"));
        assert_eq!((saved.ticks, saved.seed, saved.level), (30, 1, level));
        assert_eq!(saved.start.as_deref(), Some("cellar"));
        let (code, text) = replay::<Toy>(&path, None).unwrap();
        assert_eq!(code, DONE, "{text}");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_game_that_breaks_leaves_a_folder_whose_session_breaks_again() {
        let _alone = alone_with_the_log();
        let data = std::env::temp_dir().join(format!("tickora-broken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        CELLAR.set(BREAKS.to_string());
        let session = data.join("sessions").join("1.tkil");
        let words = "--headless --ticks 30 --start cellar --data";
        let words = words.split_whitespace().map(str::to_string);
        let named = |path: &Path| path.to_string_lossy().into_owned();
        let places = [named(&data), "--record".to_string(), named(&session)];
        assert_eq!(run_from::<Toy>(words.chain(places)), FAILED);
        let left = std::fs::read_dir(data.join(crash::FOLDER)).unwrap();
        let left: Vec<PathBuf> = left.map(|one| one.unwrap().path()).collect();
        assert_eq!(left.len(), 1, "{left:?}");
        let log = std::fs::read_to_string(left[0].join(report::LOG)).unwrap();
        assert!(log.contains("The game had to stop."), "{log}");
        assert!(log.contains("the floor gave way"), "{log}");
        let kept = left[0].join(crash::SESSION);
        let (_, saved) = session::load::<Push>(&kept).unwrap();
        assert_eq!(saved.broke.as_deref(), Some("the floor gave way"));
        let (code, text) = replay::<Toy>(&kept, None).unwrap();
        assert_eq!(code, DONE, "{text}");
        CELLAR.set(String::new());
        report::close();
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn a_measured_game_above_its_limit_ends_with_an_error() {
        let measured = |limit: &str| {
            let words = "--headless --measure 0.2 --windowed-size 320x240 --limit";
            let words = words.split_whitespace().chain([limit]);
            run_from::<Toy>(words.map(str::to_string))
        };
        assert_eq!(measured("86400"), DONE);
        assert_eq!(measured("0.000001"), FAILED);
    }

    #[test]
    fn a_session_goes_where_it_is_told_to_or_among_the_others() {
        let sessions = Path::new("no such folder");
        let mut options = Options::default();
        assert_eq!(recorded_to(&options, sessions, 5), sessions.join("5.tkil"));
        options.record = Some(PathBuf::from("a/b.tkil"));
        assert_eq!(recorded_to(&options, sessions, 5), Path::new("a/b.tkil"));
    }

    #[test]
    fn a_game_played_unseen_ends_when_its_leash_is_let_go() {
        let ends = |leash: &Leash| {
            let options = Options::default();
            play_unseen::<Toy>(&options, 9, leash).unwrap().ticks
        };
        let leash = Leash::default();
        assert_eq!(ends(&leash), 9);
        leash.let_go();
        assert_eq!(ends(&leash), 0);
    }

    #[test]
    fn replaying_a_session_of_a_changed_level_says_so() {
        let folder = std::env::temp_dir().join(format!("tickora-replay-{}", std::process::id()));
        let path = folder.join("1.tkil");
        CELLAR.set("####".to_string());
        let options = Options {
            start: Some("cellar".to_string()),
            ..Options::default()
        };
        let mut toy: Toy = starts::open(1, &options).unwrap();
        toy.stage.record_to(path.clone());
        toy.stage.step([]);
        drop(toy);
        let (code, text) = replay::<Toy>(&path, None).unwrap();
        assert_eq!(code, DONE, "{text}");
        assert!(!text.contains("changed"), "{text}");
        CELLAR.set("#####".to_string());
        let (code, text) = replay::<Toy>(&path, None).unwrap();
        assert_eq!(code, FAILED, "{text}");
        assert!(text.contains("the level has changed"), "{text}");
        CELLAR.set("#..#".to_string());
        let (code, text) = replay::<Toy>(&path, None).unwrap();
        assert_eq!(code, DONE, "{text}");
        assert!(text.contains("the level has changed"), "{text}");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
