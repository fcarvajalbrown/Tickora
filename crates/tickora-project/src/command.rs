use std::fmt;

use tickora_core::path::AssetPath;

use crate::error::LevelError;
use crate::id::ObjectId;
use crate::kind::Value;
use crate::level::{Level, Object};
use crate::light_file::LightBytes;
use crate::line::Line;
use crate::number::Hundredths;

#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub file: AssetPath,
    pub edit: Edit,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    CreateFile(Level),
    DeleteFile,
    MoveFile(AssetPath),
    Script(Option<String>),
    Text(Option<String>),
    Light(Option<LightBytes>),
    NameLevel(String),
    World(String, Option<Value>),
    On(Vec<Line>),
    Create(Object),
    Delete(ObjectId),
    Change(ObjectId, Field),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    Name(String),
    Folder(String),
    At([Hundredths; 3]),
    Turn([Hundredths; 3]),
    Setting(String, Option<Value>),
    On(Vec<Line>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub position: usize,
    pub file: AssetPath,
    pub error: LevelError,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file, self.error)
    }
}

impl std::error::Error for Refusal {}

impl Command {
    pub fn new(file: &AssetPath, edit: Edit) -> Command {
        Command {
            file: file.clone(),
            edit,
        }
    }
}

impl Object {
    pub(crate) fn swap(&mut self, field: Field) -> Field {
        match field {
            Field::Name(name) => Field::Name(std::mem::replace(&mut self.name, name)),
            Field::Folder(folder) => Field::Folder(std::mem::replace(&mut self.folder, folder)),
            Field::At(at) => Field::At(std::mem::replace(&mut self.at, at)),
            Field::Turn(turn) => Field::Turn(std::mem::replace(&mut self.turn, turn)),
            Field::On(lines) => Field::On(std::mem::replace(&mut self.on, lines)),
            Field::Setting(name, value) => {
                let old = self.settings.swap(&name, value);
                Field::Setting(name, old)
            }
        }
    }
}

impl Level {
    pub(crate) fn swap(&mut self, edit: Edit) -> Result<Edit, LevelError> {
        Ok(match edit {
            Edit::NameLevel(name) => Edit::NameLevel(std::mem::replace(&mut self.name, name)),
            Edit::World(name, value) => {
                let old = self.world.swap(&name, value);
                Edit::World(name, old)
            }
            Edit::On(lines) => Edit::On(std::mem::replace(&mut self.on, lines)),
            Edit::Create(object) => {
                let id = object.id().clone();
                self.objects.insert(id.clone(), object);
                Edit::Delete(id)
            }
            Edit::Delete(id) => {
                Edit::Create(self.objects.remove(&id).ok_or_else(|| no_object(&id))?)
            }
            Edit::Change(id, field) => {
                let object = self.objects.get_mut(&id).ok_or_else(|| no_object(&id))?;
                let old = object.swap(field);
                Edit::Change(id, old)
            }
            Edit::CreateFile(_)
            | Edit::DeleteFile
            | Edit::MoveFile(_)
            | Edit::Script(_)
            | Edit::Text(_)
            | Edit::Light(_) => {
                return Err(LevelError::new("a level cannot change its own file"));
            }
        })
    }
}

pub(crate) fn no_object(id: &ObjectId) -> LevelError {
    LevelError::about(id, "is not in this level")
}
