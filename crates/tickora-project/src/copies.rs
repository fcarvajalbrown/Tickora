use std::collections::{BTreeMap, BTreeSet};

use tickora_core::rng::Rng;

use crate::id::ObjectId;
use crate::kind::{Kinds, Type, Value};
use crate::level::{Level, Object};
use crate::number::Hundredths;

pub const COPIED_ASIDE_CM: f64 = 10.0;
const SAME_PLACE_CM: f64 = 0.01;

pub fn named(does: &str, objects: &[Object]) -> String {
    match objects {
        [object] => format!("{does} {}", object.shown_name()),
        objects => format!("{does} {} objects", objects.len()),
    }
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

pub fn copies(objects: &[Object], level: &Level, kinds: &Kinds, rng: &mut Rng) -> Vec<Object> {
    let mut made: Vec<Object> = Vec::with_capacity(objects.len());
    for object in objects {
        let taken =
            |id: &ObjectId| level.object(id).is_some() || made.iter().any(|copy| copy.id() == id);
        let id = ObjectId::fresh(object.kind(), rng, taken);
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

pub fn moved(objects: &mut [Object], by: [f64; 3]) -> Result<(), String> {
    for object in objects {
        for (part, by) in object.at.iter_mut().zip(by) {
            *part = Hundredths::nearest(part.to_f64() + by).ok_or("That is too far away")?;
        }
    }
    Ok(())
}

pub fn aside(objects: &[Object], level: &Level, step: f64) -> f64 {
    let is_taken = |by: f64| {
        objects.iter().any(|object| {
            level.objects().any(|there| {
                let near = |axis: usize, by: f64| {
                    (there.at[axis].to_f64() - object.at[axis].to_f64() - by).abs() < SAME_PLACE_CM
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
