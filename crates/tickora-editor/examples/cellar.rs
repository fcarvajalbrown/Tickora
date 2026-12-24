#[path = "shared/cellar.rs"]
mod cellar;

use std::path::{Path, PathBuf};

use tickora_editor::open::OpenProject;
use tickora_project::{Author, Command, Edit, Hundredths, Object, ObjectId, Value};

const IN_A_ROW: usize = 40;
const CRATES_APART_CM: f64 = 60.0;
const LIGHTS_APART_CM: f64 = 90.0;

fn at(which: usize, apart: f64, height: f64) -> Result<[Hundredths; 3], String> {
    let place = [
        (which % IN_A_ROW) as f64 * apart,
        (which / IN_A_ROW) as f64 * -apart,
        height,
    ];
    let mut at = [Hundredths::ZERO; 3];
    for (part, wanted) in at.iter_mut().zip(place) {
        *part = Hundredths::nearest(wanted).ok_or("the crowd does not fit in a level")?;
    }
    Ok(at)
}

fn crowd(folder: &Path, crates: usize, lights: usize) -> Result<(), String> {
    let mut project = OpenProject::open(folder)?;
    let kinds = project.project().kinds();
    let mut edits = Vec::new();
    for which in 0..crates {
        let id = ObjectId::new(&format!("mesh-crate{which}"))?;
        let mut object = Object::new(id, "mesh", at(which, CRATES_APART_CM, 0.0)?);
        let file = Value::Text("meshes/crates.glb".to_string());
        object
            .set(kinds, "mesh", file)
            .map_err(|error| error.to_string())?;
        edits.push(Edit::Create(object));
    }
    for which in 0..lights {
        let id = ObjectId::new(&format!("point_light-lamp{which}"))?;
        let place = at(which, LIGHTS_APART_CM, 150.0)?;
        edits.push(Edit::Create(Object::new(id, "point_light", place)));
    }
    let file = project.file().clone();
    let commands = edits.into_iter().map(|edit| Command::new(&file, edit));
    project
        .run(Author::Person, "Add a crowd", commands.collect())
        .map_err(|refusal| refusal.error.to_string())?;
    project.save().map(|_| ())
}

fn main() -> Result<(), String> {
    let mut words = std::env::args_os().skip(1);
    let folder = words
        .next()
        .map(PathBuf::from)
        .ok_or("give the folder for the new project, then how many crates and lights to add")?;
    let mut count = || match words.next() {
        Some(word) => word
            .to_string_lossy()
            .parse::<usize>()
            .map_err(|_| format!("{} is not a count", word.display())),
        None => Ok(0),
    };
    let (crates, lights) = (count()?, count()?);
    if folder.exists() {
        return Err(format!("{} is already there", folder.display()));
    }
    cellar::write(&folder).map_err(|error| error.to_string())?;
    crowd(&folder, crates, lights)?;
    println!("{} holds the level {}", folder.display(), cellar::LEVEL);
    Ok(())
}
