use std::path::PathBuf;

pub const HELP: &str = "coal-mine [options]
  --seed N                 seed of the run (default: from the clock)
  --sensitivity F          mouse sensitivity multiplier (default 1)
  --windowed-size WxH      window size in pixels (default 1280x720)
  --mute                   no audio
  --measure SECONDS        run without vsync, print frame times and exit
  --headless               with --measure: draw offscreen, no window, no audio
  --replay PATH            replay a saved .tkil headless and compare hashes
  --help                   this text
Keys: WASD move, Shift run, mouse look, F lamp, E use, R restart,
Esc frees the mouse, Esc again quits, click takes the mouse back.";

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub seed: Option<u64>,
    pub sensitivity: f64,
    pub size: (u32, u32),
    pub mute: bool,
    pub measure: Option<f64>,
    pub headless: bool,
    pub replay: Option<PathBuf>,
    pub help: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            seed: None,
            sensitivity: 1.0,
            size: (1280, 720),
            mute: false,
            measure: None,
            headless: false,
            replay: None,
            help: false,
        }
    }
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
            "--sensitivity" => options.sensitivity = positive(&name, &value()?)?,
            "--measure" => options.measure = Some(positive(&name, &value()?)?),
            "--windowed-size" => options.size = size(&value()?)?,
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
            "--seed 4 --sensitivity 1.5 --windowed-size 800x600 --mute --measure 10 --headless --replay a.tkil --help",
        )
        .unwrap();
        assert_eq!(
            options,
            Options {
                seed: Some(4),
                sensitivity: 1.5,
                size: (800, 600),
                mute: true,
                measure: Some(10.0),
                headless: true,
                replay: Some(PathBuf::from("a.tkil")),
                help: true,
            }
        );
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
