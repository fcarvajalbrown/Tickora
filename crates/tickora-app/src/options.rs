use std::path::PathBuf;

use crate::game::Place;
use crate::session::MAX_REPLAY_TICKS;

pub const DEFAULT_WINDOW: (u32, u32) = (1280, 720);

const SEED_HELP: &str = "  --seed N                 seed of the run (default: from the clock)
";
const START_HELP: &str = "  --start NAME             where to begin: ";
const MENU_HELP: &str =
    "  --skip-menu              start playing at once; --seed and --measure do too
";
const PROJECT_HELP: &str =
    "  --project FOLDER         read tickora.json and the levels from this folder
";
const REST_HELP: &str =
    "  --sensitivity F          mouse sensitivity multiplier (default: the saved setting, or 1)
  --windowed-size WxH      window of this size, not fullscreen (default 1280x720)
  --in-background          open the window without taking the keyboard; the game waits for
                           a click on it
  --mute                   start silent; with --measure, open no audio at all
  --measure SECONDS        run without vsync, print frame times and exit
  --limit MILLISECONDS     with --measure: end with an error when the slowest 1% of the frames
                           take longer than this
  --headless               no window, no audio: with --measure draw offscreen, with --ticks
                           play without drawing
  --ticks N                with --headless: play N ticks, 60 a second, with no keys and print
                           the hashes
  --record PATH            save the session to this .tkil file
  --until-input-ends       end the game when its standard input is closed
  --replay PATH            replay a saved .tkil headless and compare hashes;
                           with --measure and --headless: time it as it plays,
                           up to SECONDS, with the settings of a new player
  --data FOLDER            keep settings, sessions and the log in this folder
  --help                   this text";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Offers {
    pub menu: bool,
    pub project: bool,
}

pub fn help(name: &str, offers: Offers, starts: &[String], notes: &str) -> String {
    let menu = if offers.menu { MENU_HELP } else { "" };
    let project = if offers.project { PROJECT_HELP } else { "" };
    let start = if starts.is_empty() {
        String::new()
    } else {
        format!("{START_HELP}{}\n", starts.join(", "))
    };
    format!("{name} [options]\n{SEED_HELP}{start}{project}{menu}{REST_HELP}{notes}")
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    pub seed: Option<u64>,
    pub start: Option<String>,
    pub project: Option<PathBuf>,
    pub sensitivity: Option<f64>,
    pub size: Option<(u32, u32)>,
    pub skip_menu: bool,
    pub in_background: bool,
    pub mute: bool,
    pub measure: Option<f64>,
    pub limit: Option<f64>,
    pub headless: bool,
    pub ticks: Option<u64>,
    pub record: Option<PathBuf>,
    pub until_input_ends: bool,
    pub replay: Option<PathBuf>,
    pub data: Option<PathBuf>,
    pub help: bool,
}

pub fn parse(
    arguments: impl IntoIterator<Item = String>,
    offers: Offers,
) -> Result<Options, String> {
    let mut options = Options::default();
    let mut arguments = arguments.into_iter();
    while let Some(name) = arguments.next() {
        let mut value = || {
            arguments
                .next()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match name.as_str() {
            "--seed" => {
                let text = value()?;
                options.seed = Some(
                    text.parse()
                        .map_err(|_| format!("--seed must be a whole number, got {text:?}"))?,
                );
            }
            "--start" => options.start = Some(value()?),
            "--project" if offers.project => options.project = Some(PathBuf::from(value()?)),
            "--sensitivity" => options.sensitivity = Some(positive(&name, &value()?)?),
            "--measure" => options.measure = Some(positive(&name, &value()?)?),
            "--limit" => options.limit = Some(positive(&name, &value()?)?),
            "--windowed-size" => options.size = Some(size(&value()?)?),
            "--skip-menu" if offers.menu => options.skip_menu = true,
            "--replay" => options.replay = Some(PathBuf::from(value()?)),
            "--data" => options.data = Some(PathBuf::from(value()?)),
            "--ticks" => options.ticks = Some(ticks(&value()?)?),
            "--record" => options.record = Some(PathBuf::from(value()?)),
            "--until-input-ends" => options.until_input_ends = true,
            "--in-background" => options.in_background = true,
            "--mute" => options.mute = true,
            "--headless" => options.headless = true,
            "--help" => options.help = true,
            other => return Err(format!("unknown option {other:?}; see --help")),
        }
    }
    if options.headless && options.measure.is_some() == options.ticks.is_some() {
        return Err("--headless goes with --measure or with --ticks".to_string());
    }
    if options.ticks.is_some() && !options.headless {
        return Err("--ticks only goes with --headless".to_string());
    }
    if options.limit.is_some() && options.measure.is_none() {
        return Err("--limit only goes with --measure".to_string());
    }
    if options.replay.is_some() && options.measure.is_some() {
        if !options.headless {
            return Err("--measure with --replay also needs --headless".to_string());
        }
        if options.seed.is_some() || options.start.is_some() {
            return Err("--replay has its own seed and start".to_string());
        }
    }
    Ok(options)
}

impl Options {
    pub fn place(&self) -> Place<'_> {
        Place {
            project: self.project.as_deref(),
            start: self.start.as_deref(),
        }
    }

    pub fn opens_menu(&self) -> bool {
        !self.skip_menu
            && self.seed.is_none()
            && self.start.is_none()
            && self.measure.is_none()
            && self.ticks.is_none()
    }

    pub fn window_size(&self) -> (u32, u32) {
        self.size.unwrap_or(DEFAULT_WINDOW)
    }
}

fn positive(name: &str, text: &str) -> Result<f64, String> {
    text.parse::<f64>()
        .ok()
        .filter(|value| value.is_finite() && *value > 0.0 && *value <= 86_400.0)
        .ok_or_else(|| format!("{name} must be a number above 0, got {text:?}"))
}

fn ticks(text: &str) -> Result<u64, String> {
    text.parse()
        .ok()
        .filter(|ticks| (1..=MAX_REPLAY_TICKS).contains(ticks))
        .ok_or_else(|| format!("--ticks must be from 1 to {MAX_REPLAY_TICKS}, got {text:?}"))
}

fn size(text: &str) -> Result<(u32, u32), String> {
    text.split_once('x')
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .filter(|&(width, height)| (320..=8192).contains(&width) && (240..=8192).contains(&height))
        .ok_or_else(|| format!("--windowed-size must be WxH, at least 320x240, got {text:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Offers = Offers {
        menu: true,
        project: true,
    };

    fn run(line: &str) -> Result<Options, String> {
        parse(line.split_whitespace().map(str::to_string), ALL)
    }

    #[test]
    fn nothing_gives_the_defaults() {
        assert_eq!(run(""), Ok(Options::default()));
    }

    #[test]
    fn every_option_is_read() {
        let options = run(
            "--seed 4 --start cellar --project house --sensitivity 1.5 --windowed-size 800x600 --in-background --mute --measure 10 --limit 33.3 --headless --record c.tkil --until-input-ends --data b --skip-menu --help",
        )
        .unwrap();
        assert_eq!(
            options,
            Options {
                seed: Some(4),
                start: Some("cellar".to_string()),
                project: Some(PathBuf::from("house")),
                sensitivity: Some(1.5),
                size: Some((800, 600)),
                skip_menu: true,
                in_background: true,
                mute: true,
                measure: Some(10.0),
                limit: Some(33.3),
                headless: true,
                ticks: None,
                record: Some(PathBuf::from("c.tkil")),
                until_input_ends: true,
                replay: None,
                data: Some(PathBuf::from("b")),
                help: true,
            }
        );
    }

    #[test]
    fn a_recording_can_be_replayed_or_measured() {
        let recording = Some(PathBuf::from("a.tkil"));
        assert_eq!(run("--replay a.tkil").unwrap().replay, recording);
        let measured = run("--replay a.tkil --measure 5 --headless").unwrap();
        assert_eq!((measured.replay, measured.measure), (recording, Some(5.0)));
        assert!(run("--replay a.tkil --measure 5").is_err());
        assert!(run("--replay a.tkil --measure 5 --headless --seed 1").is_err());
    }

    #[test]
    fn only_a_plain_start_opens_the_menu() {
        assert!(run("").unwrap().opens_menu());
        assert!(run("--mute --sensitivity 2").unwrap().opens_menu());
        for line in [
            "--seed 3",
            "--start cellar",
            "--skip-menu",
            "--measure 2",
            "--measure 2 --headless",
            "--ticks 2 --headless",
        ] {
            assert!(!run(line).unwrap().opens_menu(), "{line}");
        }
    }

    #[test]
    fn a_game_offers_only_the_options_it_can_follow() {
        for (line, offers) in [
            (
                "--skip-menu",
                Offers {
                    project: false,
                    ..ALL
                },
            ),
            ("--project x", Offers { menu: false, ..ALL }),
        ] {
            let words = || line.split_whitespace().map(str::to_string);
            let option = line.split_whitespace().next().unwrap();
            assert!(parse(words(), offers).is_ok());
            assert!(parse(words(), Offers::default()).is_err());
            assert!(help("game", offers, &[], "").contains(option));
            assert!(!help("game", Offers::default(), &[], "").contains(option));
        }
    }

    #[test]
    fn the_help_lists_the_starts_of_a_game_that_has_some() {
        let starts = ["attic", "cellar"].map(str::to_string);
        assert!(help("game", ALL, &starts, "").contains("begin: attic, cellar\n"));
        assert!(!help("game", ALL, &[], "").contains("--start"));
    }

    #[test]
    fn mistakes_are_errors() {
        for line in [
            "--nope",
            "extra",
            "--seed",
            "--start",
            "--project",
            "--seed -1",
            "--measure 0",
            "--limit 20",
            "--measure 5 --limit 0",
            "--headless",
            "--ticks 5",
            "--headless --ticks 0",
            "--headless --ticks 5184001",
            "--headless --ticks 5 --measure 5",
            "--record",
            "--sensitivity nan",
            "--data",
            "--windowed-size 800",
            "--windowed-size 10x10",
        ] {
            assert!(run(line).is_err(), "{line}");
        }
    }
}
