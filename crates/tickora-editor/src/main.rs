use std::path::PathBuf;
use std::process::ExitCode;

use tickora_editor::layout::LayoutFile;
use tickora_editor::picture::picture;
use tickora_render::{AdapterChoice, GraphicsDevice};

const HELP: &str = "\
tickora-editor opens the editor.

  --layout FILE    read and keep the layout of the panels in FILE
  --picture FILE   write a PNG of the editor to FILE and open no window
  --size WxH       size of that picture, 1920x1080 when left out
  --version        print the version
  --help           print this text
";
const PICTURE_SIZE: (u32, u32) = (1920, 1080);

#[derive(Default)]
struct Options {
    layout: Option<PathBuf>,
    picture: Option<PathBuf>,
    size: Option<(u32, u32)>,
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|word| word.to_string_lossy().into_owned())
        .collect();
    if words.iter().any(|word| word == "--help") {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if words.iter().any(|word| word == "--version") {
        println!("tickora-editor {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    match read_options(words) {
        Ok(options) => match start(options) {
            Ok(()) => ExitCode::SUCCESS,
            Err(reason) => {
                eprintln!("{reason}");
                ExitCode::FAILURE
            }
        },
        Err(reason) => {
            eprintln!("{reason}\n\n{HELP}");
            ExitCode::from(2)
        }
    }
}

fn read_options(words: Vec<String>) -> Result<Options, String> {
    let mut options = Options::default();
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or(format!("{word} needs a value"));
        match word.as_str() {
            "--layout" => options.layout = Some(value()?.into()),
            "--picture" => options.picture = Some(value()?.into()),
            "--size" => options.size = Some(read_size(&value()?)?),
            _ => return Err(format!("{word:?} is not an option")),
        }
    }
    if options.size.is_some() && options.picture.is_none() {
        return Err("--size goes with --picture".to_string());
    }
    Ok(options)
}

fn read_size(text: &str) -> Result<(u32, u32), String> {
    text.split_once('x')
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .ok_or(format!("{text:?} is not a size such as 1920x1080"))
}

fn start(options: Options) -> Result<(), String> {
    let Some(file) = options.picture else {
        let path = options.layout.unwrap_or_else(tickora_editor::layout_path);
        return tickora_editor::run(LayoutFile::open(&path));
    };
    let layout = match options.layout {
        Some(path) => LayoutFile::open(&path).read_only(),
        None => LayoutFile::none(),
    };
    let (width, height) = options.size.unwrap_or(PICTURE_SIZE);
    let graphics = GraphicsDevice::new(AdapterChoice::from_env()?)?;
    let image = picture(&graphics, layout, width, height)?;
    std::fs::write(&file, image.to_png()?)
        .map_err(|error| format!("{} cannot be written: {error}", file.display()))
}
