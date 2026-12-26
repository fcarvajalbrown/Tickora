use std::path::Path;

use egui::{Event, Modifiers, PointerButton};
use tickora_editor::fields::Target;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::panel::Panel;
use tickora_editor::picture::Screenless;
use tickora_project::ObjectId;
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::{AdapterChoice, GraphicsDevice, PerspectiveCamera, Rotator};

const HELP: &str = "\
object_picture PROJECT FILE WxH OBJECT X,Y,Z,PITCH,YAW [--script] [WORDS...]
writes a picture of the editor with OBJECT selected, seen from X,Y,Z,
after a click on each of the WORDS it shows";

fn wait(editor: &mut Screenless) {
    for _ in 0..6 {
        editor.frame(Vec::new());
    }
}

fn click(editor: &mut Screenless, words: &str) -> Result<(), String> {
    let texts = editor.texts();
    let found = texts.iter().rev().find(|text| text.text == words);
    let pos = found
        .ok_or_else(|| format!("{words:?} is not shown"))?
        .place
        .center();
    editor.frame(vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        editor.frame(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    wait(editor);
    Ok(())
}

fn main() -> Result<(), String> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [project, file, size, object, from, more @ ..] = &words[..] else {
        return Err(HELP.to_string());
    };
    let read = |number: &str| number.parse::<f64>().map_err(|_| HELP.to_string());
    let (width, height) = size.split_once('x').ok_or(HELP)?;
    let size = (read(width)? as u32, read(height)? as u32);
    let from: Vec<f64> = from.split(',').map(read).collect::<Result<_, _>>()?;
    let [x, y, z, pitch, yaw] = from[..] else {
        return Err(HELP.to_string());
    };
    let camera = PerspectiveCamera::new([x, y, z], Rotator::new(pitch, yaw, 0.0), DEFAULT_FOV)
        .map_err(|error| error.to_string())?;
    let graphics = GraphicsDevice::new(AdapterChoice::from_env()?)?;
    let project = OpenProject::open(Path::new(project))?;
    let mut editor = Screenless::new(&graphics, LayoutFile::none(), Some(project), size)?;
    let object = ObjectId::new(object)?;
    editor.app_mut().select(Some(Target::Object(object)));
    editor.app_mut().view_mut().stand_at(camera);
    wait(&mut editor);
    for words in more {
        if words == "--script" {
            editor.app_mut().open(Panel::Script);
            wait(&mut editor);
        } else {
            click(&mut editor, words)?;
        }
    }
    std::fs::write(file, editor.picture()?.to_png()?).map_err(|error| error.to_string())
}
