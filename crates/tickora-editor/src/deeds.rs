use std::hash::{BuildHasher, Hasher, RandomState};

use tickora_core::rng::Rng;
use tickora_project::{Edit, Field, Hundredths, Level, Object, ObjectId};

use crate::fields::shown_name;
use crate::open::OpenProject;
use crate::selection::Selection;

#[derive(Clone, Debug, PartialEq)]
pub struct Deed {
    pub name: String,
    pub edits: Vec<Edit>,
}

pub fn named(does: &str, objects: &[Object]) -> String {
    match objects {
        [object] => format!("{does} {}", shown_name(object)),
        objects => format!("{does} {} objects", objects.len()),
    }
}

pub fn chosen(selection: &Selection, level: &Level) -> Vec<Object> {
    selection.objects(level).cloned().collect()
}

pub fn copies(objects: &[Object], level: &Level) -> Vec<Object> {
    let mut rng = Rng::from_seed(RandomState::new().build_hasher().finish());
    let mut made: Vec<Object> = Vec::with_capacity(objects.len());
    for object in objects {
        let taken =
            |id: &ObjectId| level.object(id).is_some() || made.iter().any(|copy| copy.id() == id);
        let id = ObjectId::fresh(object.kind(), &mut rng, taken);
        made.push(object.copied(id));
    }
    made
}

pub fn copy(objects: &[Object], level: &Level, aside: f64) -> (Deed, Selection) {
    let mut made = copies(objects, level);
    for copy in &mut made {
        for part in &mut copy.at[..2] {
            *part = Hundredths::nearest(part.to_f64() + aside).unwrap_or(*part);
        }
    }
    let selection = Selection::of(made.iter().map(|copy| copy.id().clone()));
    let name = named("Copy", objects);
    let edits = made.into_iter().map(Edit::Create).collect();
    (Deed { name, edits }, selection)
}

pub fn delete(objects: &[Object]) -> Deed {
    Deed {
        name: named("Delete", objects),
        edits: objects
            .iter()
            .map(|object| Edit::Delete(object.id().clone()))
            .collect(),
    }
}

pub fn drop_to_floor(objects: &[Object], project: &OpenProject) -> Result<Deed, String> {
    let nothing_below = "There is no surface below it";
    let source = project.source().ok_or(nothing_below)?;
    let mut from_below: Vec<(f64, &Object)> = objects
        .iter()
        .filter_map(|object| Some((source.extent(object.id())?.0[2], object)))
        .collect();
    from_below.sort_by(|one, other| one.0.total_cmp(&other.0));
    let mut edits = Vec::new();
    let mut level = source.level.clone();
    for (_, object) in from_below {
        let now = tickora_level::Source {
            level: &level,
            ..source
        };
        let Some(fall) = now.fall(object.id()) else {
            continue;
        };
        let mut at = object.at;
        at[2] = Hundredths::nearest(at[2].to_f64() - fall).unwrap_or(at[2]);
        edits.push(Edit::Change(object.id().clone(), Field::At(at)));
        level = project
            .project()
            .preview(project.file(), edits.clone())
            .map_err(|error| error.to_string())?;
    }
    if edits.is_empty() {
        return Err(nothing_below.to_string());
    }
    Ok(Deed {
        name: format!("{} to the floor", named("Drop", objects)),
        edits,
    })
}
