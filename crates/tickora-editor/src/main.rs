use std::path::PathBuf;
use std::process::ExitCode;

use tickora_editor::fields::Target;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::picture;
use tickora_editor::tools::{Tool, Tools};
use tickora_project::ObjectId;
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::{AdapterChoice, GraphicsDevice, PerspectiveCamera, Rotator};

const HELP: &str = "\
tickora-editor [PROJECT] opens the editor, with the project in the folder PROJECT.

  --layout FILE    read and keep the layout of the panels in FILE
  --picture FILE   write a PNG of the editor to FILE and open no window
  --from X,Y,Z,PITCH,YAW
                   where the 3D view of that picture stands, in centimetres and degrees
  --select ID      the object that is selected in that picture, or world
  --tool NAME      the handles in that picture: move, turn or size
  --unlit          draw the level in that picture without lights
  --size WxH       size of that picture, 1920x1080 when left out
  --version        print the version
  --help           print this text
";
const PICTURE_SIZE: (u32, u32) = (1920, 1080);

#[derive(Default)]
struct Options {
    project: Option<PathBuf>,
    layout: Option<PathBuf>,
    picture: Option<PathBuf>,
    from: Option<PerspectiveCamera>,
    select: Option<Target>,
    tool: Option<Tool>,
    unlit: bool,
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
            "--from" => options.from = Some(read_camera(&value()?)?),
            "--select" => options.select = Some(read_target(&value()?)?),
            "--tool" => options.tool = Some(read_tool(&value()?)?),
            "--unlit" => options.unlit = true,
            "--size" => options.size = Some(read_size(&value()?)?),
            _ if word.starts_with('-') || options.project.is_some() => {
                return Err(format!("{word:?} is not an option"));
            }
            _ => options.project = Some(word.into()),
        }
    }
    let of_a_picture = options.size.is_some()
        || options.from.is_some()
        || options.select.is_some()
        || options.tool.is_some()
        || options.unlit;
    if of_a_picture && options.picture.is_none() {
        return Err("--size, --from, --select, --tool and --unlit go with --picture".to_string());
    }
    Ok(options)
}

fn read_camera(text: &str) -> Result<PerspectiveCamera, String> {
    let numbers: Result<Vec<f64>, _> = text.split(',').map(str::parse).collect();
    let Ok([x, y, z, pitch, yaw]) = numbers.as_deref() else {
        return Err(format!("{text:?} is not five numbers such as 0,0,170,0,90"));
    };
    PerspectiveCamera::new([*x, *y, *z], Rotator::new(*pitch, *yaw, 0.0), DEFAULT_FOV)
}

fn read_target(text: &str) -> Result<Target, String> {
    match text {
        "world" => Ok(Target::World),
        id => ObjectId::new(id).map(Target::Object),
    }
}

fn read_tool(text: &str) -> Result<Tool, String> {
    Tool::ALL
        .into_iter()
        .find(|tool| tool.name().eq_ignore_ascii_case(text))
        .ok_or(format!("{text:?} is not move, turn or size"))
}

fn check_target(target: &Target, project: Option<&OpenProject>) -> Result<(), String> {
    let level = project
        .and_then(OpenProject::level)
        .ok_or("--select needs a project")?;
    match target {
        Target::Object(id) if level.object(id).is_none() => {
            Err(format!("there is no {id} in this level"))
        }
        _ => Ok(()),
    }
}

fn read_size(text: &str) -> Result<(u32, u32), String> {
    text.split_once('x')
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .ok_or(format!("{text:?} is not a size such as 1920x1080"))
}

fn start(options: Options) -> Result<(), String> {
    let project = options
        .project
        .map(|folder| OpenProject::open(&folder))
        .transpose()?;
    let Some(file) = options.picture else {
        let path = options.layout.unwrap_or_else(tickora_editor::layout_path);
        return tickora_editor::run(LayoutFile::open(&path), project);
    };
    let layout = match options.layout {
        Some(path) => LayoutFile::open(&path).read_only(),
        None => LayoutFile::none(),
    };
    if let Some(target) = &options.select {
        check_target(target, project.as_ref())?;
    }
    let (width, height) = options.size.unwrap_or(PICTURE_SIZE);
    let graphics = GraphicsDevice::new(AdapterChoice::from_env()?)?;
    let tools = Tools {
        tool: options.tool.unwrap_or(Tool::Move),
        unlit: options.unlit,
        ..Tools::default()
    };
    let image = picture(
        &graphics,
        layout,
        project,
        options.from,
        options.select,
        tools,
        (width, height),
    )?;
    std::fs::write(&file, image.to_png()?)
        .map_err(|error| format!("{} cannot be written: {error}", file.display()))
}
