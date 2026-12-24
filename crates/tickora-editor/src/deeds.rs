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

fn chance() -> Rng {
    Rng::from_seed(RandomState::new().build_hasher().finish())
}

pub fn fresh_id(kind: &str, level: &Level) -> ObjectId {
    ObjectId::fresh(kind, &mut chance(), |id| level.object(id).is_some())
}

pub fn copies(objects: &[Object], level: &Level) -> Vec<Object> {
    let mut rng = chance();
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
    let ids: Vec<ObjectId> = objects.iter().map(|object| object.id().clone()).collect();
    let dropped = source.dropped(&ids).into_iter();
    let edits: Vec<Edit> = dropped
        .map(|(id, at)| Edit::Change(id, Field::At(at)))
        .collect();
    if edits.is_empty() {
        return Err(nothing_below.to_string());
    }
    Ok(Deed {
        name: format!("{} to the floor", named("Drop", objects)),
        edits,
    })
}
