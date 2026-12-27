use std::collections::BTreeSet;

use crate::command::{Edit, Field};
use crate::id::ObjectId;
use crate::kind::Value;
use crate::level::{Level, Object};
use crate::settings::Settings;

fn settings(from: &Settings, to: &Settings) -> Vec<(String, Option<Value>)> {
    let names: BTreeSet<&str> = from
        .written()
        .chain(to.written())
        .map(|(name, _)| name)
        .collect();
    let value = |of: &Settings, name: &str| {
        let mut written = of.written();
        written
            .find(|(known, _)| *known == name)
            .map(|(_, value)| value.clone())
    };
    names
        .into_iter()
        .filter_map(|name| {
            let wanted = value(to, name);
            (value(from, name) != wanted).then(|| (name.to_string(), wanted))
        })
        .collect()
}

pub(crate) fn fields(from: &Object, to: &Object) -> Vec<Field> {
    let mut fields = Vec::new();
    if from.name != to.name {
        fields.push(Field::Name(to.name.clone()));
    }
    if from.folder != to.folder {
        fields.push(Field::Folder(to.folder.clone()));
    }
    if from.at != to.at {
        fields.push(Field::At(to.at));
    }
    if from.turn != to.turn {
        fields.push(Field::Turn(to.turn));
    }
    let changed = settings(from.settings(), to.settings());
    fields.extend(
        changed
            .into_iter()
            .map(|(name, value)| Field::Setting(name, value)),
    );
    if from.on() != to.on() {
        fields.push(Field::On(to.on().to_vec()));
    }
    fields
}

impl Level {
    pub fn difference(&self, to: &Level) -> Vec<Edit> {
        let mut edits = Vec::new();
        if self.name != to.name {
            edits.push(Edit::NameLevel(to.name.clone()));
        }
        let world = settings(self.world(), to.world());
        edits.extend(
            world
                .into_iter()
                .map(|(name, value)| Edit::World(name, value)),
        );
        if self.on() != to.on() {
            edits.push(Edit::On(to.on().to_vec()));
        }
        let stays = |object: &Object| {
            to.object(object.id())
                .is_some_and(|other| other.kind() == object.kind())
        };
        let gone = self.objects().filter(|object| !stays(object));
        edits.extend(gone.map(|object| Edit::Delete(object.id().clone())));
        for object in to.objects() {
            match self
                .object(object.id())
                .filter(|old| old.kind() == object.kind())
            {
                None => edits.push(Edit::Create(object.clone())),
                Some(old) => {
                    let id = object.id();
                    let changed = fields(old, object).into_iter();
                    edits.extend(changed.map(|field| Edit::Change(id.clone(), field)));
                }
            }
        }
        edits
    }
}

pub(crate) fn whole_difference(from: &Level, to: &Level) -> Vec<Edit> {
    if from.extra != to.extra {
        return vec![Edit::DeleteFile, Edit::CreateFile(to.clone())];
    }
    let is_unlike = |id: &ObjectId| match (from.object(id), to.object(id)) {
        (Some(old), Some(new)) => old.kind() == new.kind() && old.extra != new.extra,
        _ => false,
    };
    let mut edits = from.difference(to);
    edits.retain(|edit| !matches!(edit, Edit::Change(id, _) if is_unlike(id)));
    for object in to.objects().filter(|object| is_unlike(object.id())) {
        edits.push(Edit::Delete(object.id().clone()));
        edits.push(Edit::Create(object.clone()));
    }
    edits
}
