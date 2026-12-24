use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Event, Key, Modifiers, PointerButton};
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_render::{AdapterChoice, GraphicsDevice};

const FRAMES: usize = 300;
const SIZE: (u32, u32) = (1920, 1080);

fn middle(mut times: Vec<Duration>) -> f64 {
    times.sort();
    times[times.len() / 2].as_secs_f64() * 1000.0
}

fn measure(editor: &mut Screenless) -> Result<(f64, f64), String> {
    let mut making = Vec::new();
    let mut whole = Vec::new();
    for _ in 0..FRAMES {
        let start = Instant::now();
        editor.frame(Vec::new());
        making.push(start.elapsed());
        editor.finish()?;
        whole.push(start.elapsed());
    }
    Ok((middle(making), middle(whole)))
}

fn main() -> Result<(), String> {
    let folder = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("give the folder of a project")?;
    let graphics = GraphicsDevice::new(AdapterChoice::from_env()?)?;
    println!("{} at {}x{}", graphics.info().name, SIZE.0, SIZE.1);
    let project = OpenProject::open(&folder)?;
    let mut editor = Screenless::new(&graphics, LayoutFile::none(), Some(project), SIZE)?;
    for _ in 0..10 {
        editor.frame(Vec::new());
        editor.finish()?;
    }
    let report = |name: &str, (making, whole): (f64, f64)| {
        println!("{name}: {making:.2} ms on the processor, {whole:.2} ms until the card is done");
    };
    report("nothing moves", measure(&mut editor)?);
    let drawn = editor.app().view().pictures();
    let at = editor
        .app()
        .view()
        .place()
        .ok_or("the 3D view is not shown")?
        .center();
    editor.frame(vec![
        Event::PointerMoved(at),
        Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
        Event::Key {
            key: Key::S,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
    ]);
    report("flying", measure(&mut editor)?);
    let drawn = editor.app().view().pictures() - drawn;
    println!("the level was drawn {drawn} times in {FRAMES} frames of flying");
    Ok(())
}
