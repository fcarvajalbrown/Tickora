use std::path::PathBuf;

pub const DEFAULT_WINDOW: (u32, u32) = (1280, 720);

const SEED_HELP: &str = "  --seed N                 seed of the run (default: from the clock)
";
const START_HELP: &str = "  --start NAME             where to begin: ";
const MENU_HELP: &str =
    "  --skip-menu              start playing at once; --seed and --measure do too
";
const REST_HELP: &str =
    "  --sensitivity F          mouse sensitivity multiplier (default: the saved setting, or 1)
  --windowed-size WxH      window of this size, not fullscreen (default 1280x720)
  --mute                   start silent; with --measure, open no audio at all
  --measure SECONDS        run without vsync, print frame times and exit
  --headless               with --measure: draw offscreen, no window, no audio
  --replay PATH            replay a saved .tkil headless and compare hashes;
                           with --measure and --headless: time it as it plays,
                           up to SECONDS, with the settings of a new player
  --data FOLDER            keep settings, sessions and the log in this folder
  --help                   this text";

pub fn help(name: &str, has_menu: bool, starts: &[String], notes: &str) -> String {
    let menu = if has_menu { MENU_HELP } else { "" };
    let start = if starts.is_empty() {
        String::new()
    } else {
        format!("{START_HELP}{}\n", starts.join(", "))
    };
    format!("{name} [options]\n{SEED_HELP}{start}{menu}{REST_HELP}{notes}")
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    pub seed: Option<u64>,
    pub start: Option<String>,
    pub sensitivity: Option<f64>,
    pub size: Option<(u32, u32)>,
    pub skip_menu: bool,
    pub mute: bool,
    pub measure: Option<f64>,
    pub headless: bool,
    pub replay: Option<PathBuf>,
    pub data: Option<PathBuf>,
    pub help: bool,
}

pub fn parse(
    arguments: impl IntoIterator<Item = String>,
    has_menu: bool,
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
            "--sensitivity" => options.sensitivity = Some(positive(&name, &value()?)?),
            "--measure" => options.measure = Some(positive(&name, &value()?)?),
            "--windowed-size" => options.size = Some(size(&value()?)?),
            "--skip-menu" if has_menu => options.skip_menu = true,
            "--replay" => options.replay = Some(PathBuf::from(value()?)),
            "--data" => options.data = Some(PathBuf::from(value()?)),
            "--mute" => options.mute = true,
            "--headless" => options.headless = true,
            "--help" => options.help = true,
            other => return Err(format!("unknown option {other:?}; see --help")),
        }
    }
    if options.headless && options.measure.is_none() {
        return Err("--headless only goes with --measure".to_string());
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
    pub fn opens_menu(&self) -> bool {
        !self.skip_menu && self.seed.is_none() && self.start.is_none() && self.measure.is_none()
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

fn size(text: &str) -> Result<(u32, u32), String> {
    text.split_once('x')
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .filter(|&(width, height)| (320..=8192).contains(&width) && (240..=8192).contains(&height))
        .ok_or_else(|| format!("--windowed-size must be WxH, at least 320x240, got {text:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(line: &str) -> Result<Options, String> {
        parse(line.split_whitespace().map(str::to_string), true)
    }

    #[test]
    fn nothing_gives_the_defaults() {
        assert_eq!(run(""), Ok(Options::default()));
    }

    #[test]
    fn every_option_is_read() {
        let options = run(
            "--seed 4 --start cellar --sensitivity 1.5 --windowed-size 800x600 --mute --measure 10 --headless --data b --skip-menu --help",
        )
        .unwrap();
        assert_eq!(
            options,
            Options {
                seed: Some(4),
                start: Some("cellar".to_string()),
                sensitivity: Some(1.5),
                size: Some((800, 600)),
                skip_menu: true,
                mute: true,
                measure: Some(10.0),
                headless: true,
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
        ] {
            assert!(!run(line).unwrap().opens_menu(), "{line}");
        }
    }

    #[test]
    fn a_game_without_a_menu_has_no_option_to_skip_it() {
        assert!(parse(["--skip-menu".to_string()], false).is_err());
        assert!(help("game", true, &[], "").contains("--skip-menu"));
        assert!(!help("game", false, &[], "").contains("--skip-menu"));
    }

    #[test]
    fn the_help_lists_the_starts_of_a_game_that_has_some() {
        let starts = ["attic", "cellar"].map(str::to_string);
        assert!(help("game", true, &starts, "").contains("begin: attic, cellar\n"));
        assert!(!help("game", true, &[], "").contains("--start"));
    }

    #[test]
    fn mistakes_are_errors() {
        for line in [
            "--nope",
            "extra",
            "--seed",
            "--start",
            "--seed -1",
            "--measure 0",
            "--headless",
            "--sensitivity nan",
            "--data",
            "--windowed-size 800",
            "--windowed-size 10x10",
        ] {
            assert!(run(line).is_err(), "{line}");
        }
    }
}
