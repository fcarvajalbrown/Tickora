use std::path::PathBuf;

pub const DEFAULT_WINDOW: (u32, u32) = (1280, 720);

pub const HELP: &str = "coal-mine [options]
  --seed N                 seed of the run (default: from the clock)
  --skip-menu              start playing at once; --seed and --measure do too
  --sensitivity F          mouse sensitivity multiplier (default: the saved setting, or 1)
  --windowed-size WxH      window of this size, not fullscreen (default 1280x720)
  --mute                   start silent; with --measure, open no audio at all
  --measure SECONDS        run without vsync, print frame times and exit
  --headless               with --measure: draw offscreen, no window, no audio
  --replay PATH            replay a saved .tkil headless and compare hashes
  --help                   this text
Keys: WASD move, Shift run, mouse look, F lamp, E use.
Menus: arrows or W and S, Enter, Esc, or the mouse.
In the settings, Q and E or Tab change tabs.
Esc pauses; while paused, Esc resumes, R restarts and Q quits, both after asking.
Settings are saved in work/settings.txt; these options win over them.";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    pub seed: Option<u64>,
    pub sensitivity: Option<f64>,
    pub size: Option<(u32, u32)>,
    pub skip_menu: bool,
    pub mute: bool,
    pub measure: Option<f64>,
    pub headless: bool,
    pub replay: Option<PathBuf>,
    pub help: bool,
}

pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Options, String> {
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
            "--sensitivity" => options.sensitivity = Some(positive(&name, &value()?)?),
            "--measure" => options.measure = Some(positive(&name, &value()?)?),
            "--windowed-size" => options.size = Some(size(&value()?)?),
            "--skip-menu" => options.skip_menu = true,
            "--replay" => options.replay = Some(PathBuf::from(value()?)),
            "--mute" => options.mute = true,
            "--headless" => options.headless = true,
            "--help" => options.help = true,
            other => return Err(format!("unknown option {other:?}; see --help")),
        }
    }
    if options.headless && options.measure.is_none() {
        return Err("--headless only goes with --measure".to_string());
    }
    Ok(options)
}

impl Options {
    pub fn opens_menu(&self) -> bool {
        !self.skip_menu && self.seed.is_none() && self.measure.is_none()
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
        parse(line.split_whitespace().map(str::to_string))
    }

    #[test]
    fn nothing_gives_the_defaults() {
        assert_eq!(run(""), Ok(Options::default()));
    }

    #[test]
    fn every_option_is_read() {
        let options = run(
            "--seed 4 --sensitivity 1.5 --windowed-size 800x600 --mute --measure 10 --headless --replay a.tkil --skip-menu --help",
        )
        .unwrap();
        assert_eq!(
            options,
            Options {
                seed: Some(4),
                sensitivity: Some(1.5),
                size: Some((800, 600)),
                skip_menu: true,
                mute: true,
                measure: Some(10.0),
                headless: true,
                replay: Some(PathBuf::from("a.tkil")),
                help: true,
            }
        );
    }

    #[test]
    fn only_a_plain_start_opens_the_menu() {
        assert!(run("").unwrap().opens_menu());
        assert!(run("--mute --sensitivity 2").unwrap().opens_menu());
        for line in [
            "--seed 3",
            "--skip-menu",
            "--measure 2",
            "--measure 2 --headless",
        ] {
            assert!(!run(line).unwrap().opens_menu(), "{line}");
        }
    }

    #[test]
    fn mistakes_are_errors() {
        for line in [
            "--nope",
            "extra",
            "--seed",
            "--seed -1",
            "--measure 0",
            "--headless",
            "--sensitivity nan",
            "--windowed-size 800",
            "--windowed-size 10x10",
        ] {
            assert!(run(line).is_err(), "{line}");
        }
    }
}
