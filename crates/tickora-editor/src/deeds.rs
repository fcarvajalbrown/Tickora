use std::hash::{BuildHasher, Hasher, RandomState};

use tickora_core::rng::Rng;
pub use tickora_project::named;
use tickora_project::{Edit, Field, Hundredths, Kinds, Level, Object, ObjectId};

use crate::open::OpenProject;
use crate::selection::Selection;

#[derive(Clone, Debug, PartialEq)]
pub struct Deed {
    pub name: String,
    pub edits: Vec<Edit>,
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

pub fn copies(objects: &[Object], level: &Level, kinds: &Kinds) -> Vec<Object> {
    tickora_project::copies(objects, level, kinds, &mut chance())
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
    use tickora_project::Value;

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
