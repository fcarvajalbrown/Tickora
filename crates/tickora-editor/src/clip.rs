use tickora_level::Surface;
use tickora_project::{Edit, Hundredths, Kinds, Level, Object};

use crate::deeds::{self, Deed};
use crate::open::OpenProject;
use crate::selection::Selection;
use crate::tools::Snap;

const NAME: &str = "Copied objects";

pub fn text(objects: &[Object], kinds: &Kinds) -> Result<String, String> {
    let mut level = Level::new(NAME);
    for object in objects {
        level
            .insert(kinds, object.clone())
            .map_err(|error| error.to_string())?;
    }
    Ok(level.write())
}

pub fn read(text: &str, kinds: &Kinds) -> Result<Vec<Object>, String> {
    let level = Level::read(kinds, text.as_bytes())
        .map_err(|_| "The clipboard holds no objects of a level".to_string())?;
    let objects: Vec<Object> = level.objects().cloned().collect();
    if objects.is_empty() {
        return Err("The clipboard holds no objects".to_string());
    }
    Ok(objects)
}

fn moved(objects: &mut [Object], by: [f64; 3]) -> Result<(), String> {
    for object in objects {
        for (part, by) in object.at.iter_mut().zip(by) {
            *part = Hundredths::nearest(part.to_f64() + by).ok_or("That is too far away")?;
        }
    }
    Ok(())
}

fn aside(objects: &[Object], level: &Level, step: f64) -> f64 {
    let is_taken = |by: f64| {
        objects.iter().any(|object| {
            level.objects().any(|there| {
                let near = |axis: usize, by: f64| {
                    (there.at[axis].to_f64() - object.at[axis].to_f64() - by).abs() < 0.01
                };
                there.kind() == object.kind() && near(0, by) && near(1, by) && near(2, 0.0)
            })
        })
    };
    let mut by = 0.0;
    while is_taken(by) {
        by += step;
    }
    by
}

pub fn paste(
    objects: &[Object],
    project: &OpenProject,
    here: Option<Surface>,
    step: f64,
    snap: Snap,
) -> Result<(Deed, Selection), String> {
    let level = project.level().ok_or("No level is open")?;
    let mut made = deeds::copies(objects, level, project.project().kinds());
    let by = match here {
        None => {
            let by = aside(&made, level, step);
            [by, by, 0.0]
        }
        Some(surface) => crate::placing::onto(&made, project, surface, snap)?,
    };
    moved(&mut made, by)?;
    let selection = Selection::of(made.iter().map(|object| object.id().clone()));
    let name = deeds::named("Paste", &made);
    let edits = made.into_iter().map(Edit::Create).collect();
    Ok((Deed { name, edits }, selection))
}
