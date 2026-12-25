use std::path::Path;
use std::time::{Duration, Instant};

use tickora_editor::layout::LayoutFile;
use tickora_editor::look::ThemeFile;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_editor::terminal::Terminals;
use tickora_editor::terminal::shells::{Shells, local};
use tickora_render::{AdapterChoice, GraphicsDevice};

const HELP: &str = "\
terminal_picture PROJECT FILE WxH THEME SECONDS SHELL [LINE...]
writes a picture of the editor in which the shell named SHELL ran each LINE";

fn wait(editor: &mut Screenless, seconds: f64) {
    let start = Instant::now();
    while start.elapsed().as_secs_f64() < seconds {
        editor.frame(Vec::new());
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn main() -> Result<(), String> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [project, file, size, theme, seconds, name, lines @ ..] = &words[..] else {
        return Err(HELP.to_string());
    };
    let (width, height) = size.split_once('x').ok_or(HELP)?;
    let read = |number: &str| number.parse::<u32>().map_err(|_| HELP.to_string());
    let size = (read(width)?, read(height)?);
    let seconds: f64 = seconds.parse().map_err(|_| HELP.to_string())?;
    let mut shells = local();
    let chosen = shells.iter().position(|shell| shell.name == *name);
    shells.swap(0, chosen.ok_or(format!("there is no {name}"))?);
    let graphics = GraphicsDevice::new(AdapterChoice::from_env()?)?;
    let project = OpenProject::open(Path::new(project))?;
    let mut editor = Screenless::new(&graphics, LayoutFile::none(), Some(project), size)?
        .with_theme(&ThemeFile::named(theme)?)
        .with_system_fonts();
    editor
        .app_mut()
        .use_terminals(Terminals::with_shells(Shells::of(shells)));
    editor.app_mut().terminals_mut().ask_for_keyboard();
    wait(&mut editor, seconds);
    for line in lines {
        let terminals = editor.app().terminals();
        if let Some(session) = terminals.current().and_then(|tab| tab.session()) {
            session.write(format!("{line}\r").into_bytes());
        }
        wait(&mut editor, seconds);
    }
    std::fs::write(file, editor.picture()?.to_png()?).map_err(|error| error.to_string())
}
