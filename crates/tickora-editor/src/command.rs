use std::path::PathBuf;
use std::process::ExitCode;

use crate::apart::AS_THE_GAME;
use crate::content::Content;
use crate::fields::Target;
use crate::game::LinkedGame;
use crate::layout::LayoutFile;
use crate::look::ThemeFile;
use crate::marks::Marks;
use crate::open::OpenProject;
use crate::picture::{Wanted, picture};
use crate::settings::SettingsFile;
use crate::shades::Shade;
use crate::terminal::shells::{Shell, local};
use crate::tools::{Tool, Tools};
use tickora_project::{Conversion, ObjectId};
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::{AdapterChoice, GraphicsDevice, PerspectiveCamera, Rotator};

const HELP: &str = "\
tickora-editor [PROJECT] opens the editor, with the project in the folder PROJECT.
The editor of a game opens that game when PROJECT is left out.

  --layout FILE    read and keep the layout of the panels in FILE
  --theme NAME     the colours and sizes: canary, ash, iron or a .json file
  --picture FILE   write a PNG of the editor to FILE and open no window
  --from X,Y,Z,PITCH,YAW
                   where the 3D view of that picture stands, in centimetres and degrees
  --select ID      the object that is selected in that picture, or world
  --folder PATH    the folder the Content Browser shows in that picture
  --tool NAME      the handles in that picture: move, turn or size
  --terminal NAME  the shell in the terminal of that picture, by its name in the editor
  --line TEXT      a line that shell runs before that picture, once for each line
  --menu           the menu of a right click on the selected object in that picture
  --play TICKS     play the level that many ticks, 60 a second, before that picture
  --unlit, --lit   draw the level in that picture without its lights or with them
  --view NAME      how the level is drawn in that picture: lit, unlit, wireframe,
                   lit_wireframe, triangles, light_only, culling or cost
  --mark NAME      what is outlined in that picture: collision, triggers or senses; once
                   for each
  --size WxH       size of that picture, 1920x1080 when left out
  --scale N        points of that picture are N pixels wide, as on a display with that
                   scale, 1 when left out
  --game OPTIONS   must come first: be the game itself instead of its editor, with the
                   options of the game; --game --help lists them. Only in the editor of a game

  --version        print the version
  --help           print this text
";
const PICTURE_SIZE: (u32, u32) = (1920, 1080);
const MOST_TICKS: u64 = 36_000;
const SCALES: std::ops::RangeInclusive<f32> = 0.5..=4.0;

#[derive(Default)]
struct Options {
    project: Option<PathBuf>,
    layout: Option<PathBuf>,
    theme: Option<ThemeFile>,
    picture: Option<PathBuf>,
    from: Option<PerspectiveCamera>,
    select: Option<Target>,
    folder: Option<String>,
    tool: Option<Tool>,
    shade: Option<Shade>,
    marks: Marks,
    play: Option<u64>,
    size: Option<(u32, u32)>,
    scale: Option<f32>,
    shell: Option<Shell>,
    lines: Vec<String>,
    menu: bool,
}

pub fn start(game: Option<LinkedGame>) -> ExitCode {
    let mut words: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|word| word.to_string_lossy().into_owned())
        .collect();
    if words.first().is_some_and(|word| word == AS_THE_GAME) {
        let Some(game) = game else {
            eprintln!("{AS_THE_GAME} works only in the editor of a game");
            return ExitCode::from(2);
        };
        return ExitCode::from(game.run(words.split_off(1)));
    }
    if words.iter().any(|word| word == "--help") {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if words.iter().any(|word| word == "--version") {
        println!("tickora-editor {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    match read_options(words) {
        Ok(options) => match open(options, game) {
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
            "--theme" => options.theme = Some(ThemeFile::named(&value()?)?),
            "--picture" => options.picture = Some(value()?.into()),
            "--from" => options.from = Some(read_camera(&value()?)?),
            "--select" => options.select = Some(read_target(&value()?)?),
            "--folder" => options.folder = Some(value()?),
            "--tool" => options.tool = Some(read_tool(&value()?)?),
            "--play" => options.play = Some(read_ticks(&value()?)?),
            "--terminal" => options.shell = Some(read_shell(&value()?)?),
            "--line" => options.lines.push(value()?),
            "--menu" => options.menu = true,
            "--unlit" => options.shade = Some(Shade::Unlit),
            "--lit" => options.shade = Some(Shade::Lit),
            "--view" => options.shade = Some(read_view(&value()?)?),
            "--mark" => mark(&mut options.marks, &value()?)?,
            "--scale" => options.scale = Some(read_scale(&value()?)?),
            "--size" => options.size = Some(read_size(&value()?)?),
            _ if word.starts_with('-') || options.project.is_some() => {
                return Err(format!("{word:?} is not an option"));
            }
            _ => options.project = Some(word.into()),
        }
    }
    let of_a_picture = options.size.is_some()
        || options.scale.is_some()
        || options.from.is_some()
        || options.select.is_some()
        || options.folder.is_some()
        || options.tool.is_some()
        || options.play.is_some()
        || options.shell.is_some()
        || !options.lines.is_empty()
        || options.menu
        || options.shade.is_some()
        || options.marks != Marks::default();
    if of_a_picture && options.picture.is_none() {
        let words = "--size, --scale, --from, --select, --folder, --tool, --terminal, --line, \
                     --menu, --play, --view, --mark, --unlit and --lit";
        return Err(format!("{words} go with --picture"));
    }
    if options.shell.is_none() && !options.lines.is_empty() {
        return Err("--line needs --terminal".to_string());
    }
    let on_an_object = matches!(options.select, Some(Target::Object(_)));
    if options.menu && (!on_an_object || options.play.is_some()) {
        return Err("--menu needs --select with an object, and no --play".to_string());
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

fn read_view(text: &str) -> Result<Shade, String> {
    Shade::named(text).ok_or(format!("{text:?} is not a view; --help lists them"))
}

fn mark(marks: &mut Marks, text: &str) -> Result<(), String> {
    let on = match text {
        "collision" => &mut marks.collision,
        "triggers" => &mut marks.triggers,
        "senses" => &mut marks.senses,
        _ => {
            return Err(format!(
                "{text:?} cannot be outlined; --help lists what can"
            ));
        }
    };
    *on = true;
    Ok(())
}

fn read_tool(text: &str) -> Result<Tool, String> {
    Tool::ALL
        .into_iter()
        .find(|tool| tool.name().eq_ignore_ascii_case(text))
        .ok_or(format!("{text:?} is not move, turn or size"))
}

fn read_shell(text: &str) -> Result<Shell, String> {
    let mut shells = local();
    let names: Vec<String> = shells.iter().map(|shell| shell.name.clone()).collect();
    match names
        .iter()
        .position(|name| name.eq_ignore_ascii_case(text))
    {
        Some(at) => Ok(shells.swap_remove(at)),
        None => Err(format!("{text:?} is not one of {}", names.join(", "))),
    }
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

fn check_folder(folder: &str, project: Option<&OpenProject>) -> Result<(), String> {
    let project = project.ok_or("--folder needs a project")?;
    let levels = project.project().levels().map(|(file, _)| file);
    let assets = project.assets().files();
    let content = Content::new(project.folder().root(), assets, levels);
    if content.has_folder(folder) {
        Ok(())
    } else {
        Err(format!("the Content Browser has no folder {folder:?}"))
    }
}

fn read_size(text: &str) -> Result<(u32, u32), String> {
    text.split_once('x')
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .ok_or(format!("{text:?} is not a size such as 1920x1080"))
}

fn read_ticks(text: &str) -> Result<u64, String> {
    text.parse()
        .ok()
        .filter(|ticks| (1..=MOST_TICKS).contains(ticks))
        .ok_or(format!(
            "{text:?} is not a number of ticks from 1 to {MOST_TICKS}"
        ))
}

fn read_scale(text: &str) -> Result<f32, String> {
    text.parse()
        .ok()
        .filter(|scale| SCALES.contains(scale))
        .ok_or(format!(
            "{text:?} is not a scale from {} to {}",
            SCALES.start(),
            SCALES.end()
        ))
}

fn open(options: Options, game: Option<LinkedGame>) -> Result<(), String> {
    let home = game.as_ref().map(|game| game.home().to_path_buf());
    let folder = options.project.or(home);
    let has_a_window = options.picture.is_none();
    let found = folder.as_deref().map(Conversion::look).transpose()?;
    let is_older = has_a_window && found.is_some_and(|found| found.is_needed());
    let (older, folder) = if is_older {
        (folder, None)
    } else {
        (None, folder)
    };
    let project = folder
        .map(|folder| OpenProject::open(&folder))
        .transpose()?;
    let Some(file) = options.picture else {
        let path = options.layout.unwrap_or_else(crate::layout_path);
        let own = crate::theme_path();
        let own = own.exists().then(|| ThemeFile::open(&own));
        let settings = SettingsFile::open(&crate::settings_path());
        let layout = LayoutFile::open(&path);
        let theme = options.theme.or(own);
        return crate::open_window(layout, settings, theme, (project, older), game);
    };
    let layout = match options.layout {
        Some(path) => LayoutFile::open(&path).read_only(),
        None => LayoutFile::none(),
    };
    if let Some(target) = &options.select {
        check_target(target, project.as_ref())?;
    }
    if let Some(folder) = &options.folder {
        check_folder(folder, project.as_ref())?;
    }
    let graphics = GraphicsDevice::new(AdapterChoice::from_env()?)?;
    let tools = Tools {
        tool: options.tool.unwrap_or(Tool::Move),
        ..Tools::default()
    };
    let image = picture(
        &graphics,
        Wanted {
            layout,
            theme: options.theme.unwrap_or_default(),
            project,
            game,
            play: options.play,
            camera: options.from,
            selected: options.select,
            folder: options.folder,
            tools,
            shade: options.shade,
            marks: options.marks,
            shell: options.shell,
            lines: options.lines,
            menu: options.menu,
            size: options.size.unwrap_or(PICTURE_SIZE),
            scale: options.scale.unwrap_or(1.0),
        },
    )?;
    std::fs::write(&file, image.to_png()?)
        .map_err(|error| format!("{} cannot be written: {error}", file.display()))
}
