use std::collections::BTreeMap;

use tickora_core::path::AssetPath;
use tickora_core::rng::Rng;

use crate::error::LevelError;
use crate::id::ObjectId;
use crate::json::Json;
use crate::kind::{Kinds, Value, no_longer_played};
use crate::line::{self, Line, MOST_LINES_IN_LEVEL};
use crate::number::Hundredths;
use crate::settings::Settings;

#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    id: ObjectId,
    kind: String,
    pub name: String,
    pub folder: String,
    pub at: [Hundredths; 3],
    pub turn: [Hundredths; 3],
    pub(crate) settings: Settings,
    pub(crate) on: Vec<Line>,
    pub(crate) extra: BTreeMap<String, Json>,
}

impl Object {
    pub fn new(id: ObjectId, kind: &str, at: [Hundredths; 3]) -> Object {
        Object {
            id,
            kind: kind.to_string(),
            name: String::new(),
            folder: String::new(),
            at,
            turn: [Hundredths::ZERO; 3],
            settings: Settings::default(),
            on: Vec::new(),
            extra: BTreeMap::new(),
        }
    }

    pub fn copied(&self, id: ObjectId) -> Object {
        Object { id, ..self.clone() }
    }

    pub fn shown_name(&self) -> &str {
        if self.name.is_empty() {
            self.id.as_str()
        } else {
            &self.name
        }
    }

    pub fn id(&self) -> &ObjectId {
        &self.id
    }

    pub fn kind(&self) -> &str {
        &self.kind
    }

    pub fn on(&self) -> &[Line] {
        &self.on
    }

    pub fn base_kind<'a>(&'a self, kinds: &'a Kinds) -> &'a str {
        kinds.base_of(&self.kind)
    }

    pub fn lines<'a>(&'a self, kinds: &'a Kinds) -> impl Iterator<Item = &'a Line> {
        let of_the_kind = kinds.get(&self.kind).map_or(&[][..], |kind| kind.on());
        let is_new = |line: &&Line| !of_the_kind.iter().any(|it| it.is_same(line));
        of_the_kind.iter().chain(self.on.iter().filter(is_new))
    }

    pub fn set_on(&mut self, lines: Vec<Line>) -> Result<(), LevelError> {
        line::check(&lines).map_err(|reason| LevelError::about(&self.id, reason))?;
        self.on = lines;
        Ok(())
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn set(&mut self, kinds: &Kinds, name: &str, value: Value) -> Result<(), LevelError> {
        kinds
            .known(&self.kind)
            .and_then(|kind| self.settings.set(kind, name, value))
            .map_err(|reason| LevelError::about(&self.id, reason))
    }

    pub fn get<'a>(&'a self, kinds: &'a Kinds, name: &str) -> Option<&'a Value> {
        self.settings.get(kinds.get(&self.kind)?, name)
    }

    pub(crate) fn settle_setting(
        &self,
        kinds: &Kinds,
        name: &str,
        value: Option<Value>,
    ) -> Result<Option<Value>, LevelError> {
        kinds
            .known(&self.kind)
            .and_then(|kind| self.settings.settle(kind, name, value))
            .map_err(|reason| LevelError::about(&self.id, reason))
    }

    pub(crate) fn settled(mut self, kinds: &Kinds) -> Result<Object, LevelError> {
        if let Some(kind) = kinds.get(&self.kind) {
            self.settings = self
                .settings
                .settled(kind)
                .and_then(|settings| kind.check_turn(&self.turn).map(|()| settings))
                .map_err(|reason| LevelError::about(&self.id, reason))?;
        }
        Ok(self)
    }

    pub(crate) fn check(&self, kinds: &Kinds) -> Result<(), LevelError> {
        kinds
            .get(&self.kind)
            .map_or(Ok(()), |kind| {
                self.settings
                    .check_complete(kind)
                    .and_then(|()| kind.check_turn(&self.turn))
            })
            .map_err(|reason| LevelError::about(&self.id, reason))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Level {
    pub name: String,
    pub(crate) world: Settings,
    pub(crate) on: Vec<Line>,
    pub(crate) objects: BTreeMap<ObjectId, Object>,
    pub(crate) extra: BTreeMap<String, Json>,
}

impl Level {
    pub fn new(name: &str) -> Level {
        Level {
            name: name.to_string(),
            ..Level::default()
        }
    }

    pub fn shown_name<'a>(&'a self, file: &'a AssetPath) -> &'a str {
        if self.name.is_empty() {
            file.as_str()
        } else {
            &self.name
        }
    }

    pub fn no_longer_played(&self, kinds: &Kinds) -> Option<String> {
        let mut unknown = self.objects().filter(|it| kinds.get(&it.kind).is_none());
        unknown.find_map(|it| Some(format!("{} {}", it.id, no_longer_played(&it.kind)?)))
    }

    pub fn world(&self) -> &Settings {
        &self.world
    }

    pub fn on(&self) -> &[Line] {
        &self.on
    }

    pub fn set_on(&mut self, lines: Vec<Line>) -> Result<(), LevelError> {
        line::check(&lines).map_err(|reason| LevelError::about("the level", reason))?;
        self.on = lines;
        Ok(())
    }

    pub(crate) fn check_lines(&self, more: usize, less: usize) -> Result<(), LevelError> {
        if more == 0 {
            return Ok(());
        }
        let there = self.on.len() + self.objects().map(|it| it.on.len()).sum::<usize>();
        let all = there + more - less;
        if all > MOST_LINES_IN_LEVEL {
            return Err(LevelError::new(format!(
                "the level would hold {all} lines under \"on\"; it holds up to {MOST_LINES_IN_LEVEL}"
            )));
        }
        Ok(())
    }

    pub fn set_world(&mut self, kinds: &Kinds, name: &str, value: Value) -> Result<(), LevelError> {
        self.world
            .set(kinds.world(), name, value)
            .map_err(LevelError::new)
    }

    pub(crate) fn settled(mut self, kinds: &Kinds) -> Result<Level, LevelError> {
        self.world = self
            .world
            .settled(kinds.world())
            .map_err(|reason| LevelError::about("the world", reason))?;
        self.objects = self
            .objects
            .into_iter()
            .map(|(id, object)| Ok((id, object.settled(kinds)?)))
            .collect::<Result<_, LevelError>>()?;
        Ok(self)
    }

    pub fn fresh_id(&self, kind: &str, rng: &mut Rng) -> ObjectId {
        ObjectId::fresh(kind, rng, |id| self.objects.contains_key(id))
    }

    pub(crate) fn check_room(&self, kinds: &Kinds, object: &Object) -> Result<(), LevelError> {
        let Some(kind) = kinds.get(&object.kind) else {
            return Ok(());
        };
        let is_one = |it: &&Object| it.base_kind(kinds) == kind.base();
        let there = || self.objects().filter(is_one).count();
        kind.check_room(there)
            .map_err(|reason| LevelError::about(&object.id, reason))
    }

    pub fn insert(&mut self, kinds: &Kinds, object: Object) -> Result<(), LevelError> {
        object.check(kinds)?;
        self.check_room(kinds, &object)?;
        self.check_lines(object.on.len(), 0)?;
        if self.objects.contains_key(&object.id) {
            return Err(LevelError::about(&object.id, "is there twice"));
        }
        self.objects.insert(object.id.clone(), object);
        Ok(())
    }

    pub fn remove(&mut self, id: &ObjectId) -> Option<Object> {
        self.objects.remove(id)
    }

    pub fn object(&self, id: &ObjectId) -> Option<&Object> {
        self.objects.get(id)
    }

    pub fn object_mut(&mut self, id: &ObjectId) -> Option<&mut Object> {
        self.objects.get_mut(id)
    }

    pub fn objects(&self) -> impl ExactSizeIterator<Item = &Object> {
        self.objects.values()
    }
}
