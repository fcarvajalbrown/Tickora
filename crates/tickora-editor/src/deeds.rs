use std::collections::{BTreeMap, BTreeSet};
use std::hash::{BuildHasher, Hasher, RandomState};

use tickora_core::rng::Rng;
use tickora_project::{Edit, Field, Hundredths, Kinds, Level, Object, ObjectId, Type, Value};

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

fn without_its_number(name: &str) -> &str {
    let short = name.trim_end_matches(|letter: char| letter.is_ascii_digit());
    match short.strip_suffix(' ') {
        Some(alone) if short.len() < name.len() && !alone.is_empty() => alone,
        _ => name,
    }
}

fn next_name(name: &str, taken: &BTreeSet<String>) -> String {
    let alone = without_its_number(name);
    (2..)
        .map(|number| format!("{alone} {number}"))
        .find(|name| !taken.contains(name))
        .expect("numbers do not end")
}

pub fn copies(objects: &[Object], level: &Level, kinds: &Kinds) -> Vec<Object> {
    let mut rng = chance();
    let mut made: Vec<Object> = Vec::with_capacity(objects.len());
    for object in objects {
        let taken =
            |id: &ObjectId| level.object(id).is_some() || made.iter().any(|copy| copy.id() == id);
        let id = ObjectId::fresh(object.kind(), &mut rng, taken);
        made.push(object.copied(id));
    }
    let mut names: BTreeSet<String> = level.objects().map(|it| it.name.clone()).collect();
    for copy in made.iter_mut().filter(|copy| !copy.name.is_empty()) {
        if names.contains(&copy.name) {
            copy.name = next_name(&copy.name, &names);
        }
        names.insert(copy.name.clone());
    }
    let originals = objects.iter().map(|object| object.id().as_str());
    let new_ids = made.iter().map(|copy| copy.id().clone());
    let copy_of: BTreeMap<&str, ObjectId> = originals.zip(new_ids).collect();
    for copy in &mut made {
        point_at_the_copies(copy, &copy_of, kinds);
    }
    made
}

fn point_at_the_copies(copy: &mut Object, copy_of: &BTreeMap<&str, ObjectId>, kinds: &Kinds) {
    let Some(kind) = kinds.get(copy.kind()) else {
        return;
    };
    let mut moved: Vec<(&str, Value)> = Vec::new();
    for setting in kind.settings() {
        if matches!(setting.takes, Type::Object { .. })
            && let Some(Value::Text(id)) = copy.settings().get(kind, &setting.name)
            && let Some(new) = copy_of.get(id.as_str())
        {
            moved.push((setting.name.as_str(), Value::Text(new.to_string())));
        }
    }
    for (name, value) in moved {
        copy.set(kinds, name, value)
            .expect("the id of a copy fits where the old id did");
    }
}

pub fn copy(objects: &[Object], level: &Level, kinds: &Kinds, aside: f64) -> (Deed, Selection) {
    let mut made = copies(objects, level, kinds);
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

impl Deed {
    fn change(objects: &[Object], does: &str, fields: impl Fn(&Object) -> Vec<Field>) -> Deed {
        let edits = objects.iter().flat_map(|object| {
            let id = object.id().clone();
            let fields = fields(object).into_iter();
            fields.map(move |field| Edit::Change(id.clone(), field))
        });
        Deed {
            name: named(does, objects),
            edits: edits.collect(),
        }
    }
}

pub fn snap(objects: &[Object], step: f64) -> Result<Deed, String> {
    let on_the_grid = |object: &Object| {
        object.at.map(|part| {
            let part = part.to_f64();
            Hundredths::nearest((part / step).round() * step).unwrap_or(Hundredths::ZERO)
        })
    };
    if objects
        .iter()
        .all(|object| on_the_grid(object) == object.at)
    {
        return Err("It is on the grid already".to_string());
    }
    Ok(Deed::change(objects, "Snap", |object| {
        vec![Field::At(on_the_grid(object))]
    }))
}

pub fn reset_shape(objects: &[Object], kinds: &Kinds) -> Deed {
    Deed::change(objects, "Reset turn and size of", |object| {
        let kind = kinds.get(object.kind());
        let has = |name: &&str| kind.is_some_and(|kind| kind.setting(name).is_some());
        let sizes = ["scale", "size"].into_iter().filter(has);
        let sizes = sizes.map(|name| Field::Setting(name.to_string(), None));
        let turn = Field::Turn([Hundredths::ZERO; 3]);
        std::iter::once(turn).chain(sizes).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placed(id: &str, kind: &str, kinds: &Kinds) -> Object {
        let id = ObjectId::new(id).unwrap();
        let mut object = Object::new(id, kind, [Hundredths::ZERO; 3]);
        let model = Value::Text("meshes/a.glb".to_string());
        object.set(kinds, "model", model).unwrap();
        object
    }

    fn a_door_and_its_key(kinds: &Kinds) -> (Object, Object, Level) {
        let mut door = placed("door-aaaa", "door", kinds);
        let key = Value::Text("key-aaaa".to_string());
        door.set(kinds, "key", key).unwrap();
        let key = placed("key-aaaa", "key", kinds);
        let mut level = Level::new("Room");
        for object in [&door, &key] {
            level.insert(kinds, object.clone()).unwrap();
        }
        (door, key, level)
    }

    fn key_of<'a>(door: &'a Object, kinds: &'a Kinds) -> &'a str {
        match door.get(kinds, "key") {
            Some(Value::Text(id)) => id,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_door_copied_with_its_key_opens_with_the_copy() {
        let kinds = Kinds::engine();
        let (door, key, level) = a_door_and_its_key(&kinds);
        for objects in [[door.clone(), key.clone()], [key.clone(), door.clone()]] {
            let made = copies(&objects, &level, &kinds);
            let new_door = made.iter().find(|it| it.kind() == "door").unwrap();
            let new_key = made.iter().find(|it| it.kind() == "key").unwrap();
            assert_ne!(new_key.id(), key.id());
            assert_eq!(key_of(new_door, &kinds), new_key.id().as_str());
        }
        assert_eq!(key_of(&door, &kinds), "key-aaaa");
    }

    #[test]
    fn a_copy_has_a_name_of_its_own_with_the_next_number() {
        let kinds = Kinds::engine();
        let mut level = Level::new("Room");
        let mut lamps = Vec::new();
        for (at, name) in ["Lamp", "Lamp 2", "", "Cell 9b"].into_iter().enumerate() {
            let id = ObjectId::new(&format!("point_light-aaa{at}")).unwrap();
            let mut lamp = Object::new(id, "point_light", [Hundredths::ZERO; 3]);
            lamp.name = name.to_string();
            level.insert(&kinds, lamp.clone()).unwrap();
            lamps.push(lamp);
        }
        let made = copies(&lamps, &level, &kinds);
        let names: Vec<&str> = made.iter().map(|it| it.name.as_str()).collect();
        assert_eq!(names, ["Lamp 3", "Lamp 4", "", "Cell 9b 2"]);
    }

    #[test]
    fn a_door_copied_alone_keeps_the_key_it_had() {
        let kinds = Kinds::engine();
        let (door, key, level) = a_door_and_its_key(&kinds);
        let made = copies(&[door], &level, &kinds);
        assert_eq!(key_of(&made[0], &kinds), key.id().as_str());
    }
}
