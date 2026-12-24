use std::collections::{BTreeMap, VecDeque};

use tickora_core::path::AssetPath;

use crate::command::{Command, Edit, Field, Refusal, no_object};
use crate::error::LevelError;
use crate::kind::Kinds;
use crate::level::Level;

pub const LEVEL_FOLDER: &str = "levels/";
pub const LEVEL_ENDING: &str = ".level.json";
const STEPS_KEPT: usize = 1_000;
const HISTORY_FITS: &str = "every change of a project is in its history";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Author {
    Person,
    Agent,
    Outside,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    done: Command,
    undone: Command,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    name: String,
    by: Author,
    changes: Vec<Change>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    kinds: Kinds,
    levels: BTreeMap<AssetPath, Level>,
    done: VecDeque<Step>,
    undone: Vec<Step>,
    steps_kept: usize,
}

impl Change {
    pub fn done(&self) -> &Command {
        &self.done
    }

    pub fn undone(&self) -> &Command {
        &self.undone
    }
}

impl Step {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn by(&self) -> Author {
        self.by
    }

    pub fn changes(&self) -> &[Change] {
        &self.changes
    }
}

fn check_name(file: &AssetPath) -> Result<(), String> {
    let good = file.as_str().starts_with(LEVEL_FOLDER)
        && !file.folder().to_lowercase().contains(LEVEL_ENDING)
        && file
            .file_name()
            .strip_suffix(LEVEL_ENDING)
            .is_some_and(|name| !name.is_empty());
    if good {
        Ok(())
    } else {
        Err(format!(
            "a level is a file like {LEVEL_FOLDER}cellar{LEVEL_ENDING}, found {:?}",
            file.as_str()
        ))
    }
}

impl Project {
    pub fn new(
        kinds: Kinds,
        levels: impl IntoIterator<Item = (AssetPath, Level)>,
    ) -> Result<Project, Refusal> {
        let mut project = Project {
            kinds,
            levels: BTreeMap::new(),
            done: VecDeque::new(),
            undone: Vec::new(),
            steps_kept: STEPS_KEPT,
        };
        for (position, (file, level)) in levels.into_iter().enumerate() {
            let command = Command::new(&file, Edit::CreateFile(level));
            project.change(command).map_err(|error| Refusal {
                position,
                file,
                error,
            })?;
        }
        Ok(project)
    }

    pub fn kinds(&self) -> &Kinds {
        &self.kinds
    }

    pub fn level(&self, file: &AssetPath) -> Option<&Level> {
        self.levels.get(file)
    }

    pub fn levels(&self) -> impl ExactSizeIterator<Item = (&AssetPath, &Level)> {
        self.levels.iter()
    }

    pub fn done(&self) -> impl DoubleEndedIterator<Item = &Step> + ExactSizeIterator {
        self.done.iter()
    }

    pub fn undone(&self) -> impl DoubleEndedIterator<Item = &Step> + ExactSizeIterator {
        self.undone.iter().rev()
    }

    pub fn keep_steps(&mut self, most: usize) {
        self.steps_kept = most;
        self.drop_oldest();
    }

    pub fn run(
        &mut self,
        by: Author,
        name: &str,
        commands: Vec<Command>,
    ) -> Result<Option<&Step>, Refusal> {
        let mut changes = Vec::with_capacity(commands.len());
        for (position, command) in commands.into_iter().enumerate() {
            let file = command.file.clone();
            match self.change(command) {
                Ok(change) => changes.push(change),
                Err(error) => {
                    self.take_back(&changes);
                    return Err(Refusal {
                        position,
                        file,
                        error,
                    });
                }
            }
        }
        changes.retain(|change| change.done != change.undone);
        if changes.is_empty() {
            return Ok(None);
        }
        self.done.push_back(Step {
            name: name.to_string(),
            by,
            changes,
        });
        self.undone.clear();
        self.drop_oldest();
        Ok(self.done.back())
    }

    pub fn undo(&mut self) -> Option<&Step> {
        let step = self.done.pop_back()?;
        self.take_back(&step.changes);
        self.undone.push(step);
        self.undone.last()
    }

    pub fn redo(&mut self) -> Option<&Step> {
        let step = self.undone.pop()?;
        for change in &step.changes {
            self.swap(change.done.clone()).expect(HISTORY_FITS);
        }
        self.done.push_back(step);
        self.done.back()
    }

    fn drop_oldest(&mut self) {
        let extra = self.done.len().saturating_sub(self.steps_kept);
        self.done.drain(..extra);
    }

    fn take_back(&mut self, changes: &[Change]) {
        for change in changes.iter().rev() {
            self.swap(change.undone.clone()).expect(HISTORY_FITS);
        }
    }

    fn change(&mut self, command: Command) -> Result<Change, LevelError> {
        let done = self.check(command)?;
        let undone = self.swap(done.clone())?;
        Ok(Change { done, undone })
    }

    fn check(&self, command: Command) -> Result<Command, LevelError> {
        let Command { file, edit } = command;
        let edit = match edit {
            Edit::CreateFile(level) => {
                self.check_free(&file, None)?;
                Edit::CreateFile(level.settled(&self.kinds)?)
            }
            Edit::MoveFile(to) => {
                self.need(&file)?;
                self.check_free(&to, Some(&file))?;
                Edit::MoveFile(to)
            }
            Edit::World(name, value) => {
                let world = self.need(&file)?.world();
                let value = world
                    .settle(self.kinds.world(), &name, value)
                    .map_err(|reason| LevelError::about("the world", reason))?;
                Edit::World(name, value)
            }
            Edit::Create(object) => {
                let id = object.id();
                if self.need(&file)?.object(id).is_some() {
                    return Err(LevelError::about(id, "is already in this level"));
                }
                self.kinds
                    .known(object.kind())
                    .map_err(|reason| LevelError::about(id, reason))?;
                Edit::Create(object.settled(&self.kinds)?)
            }
            Edit::Change(id, Field::Setting(name, value)) => {
                let value = self
                    .need(&file)?
                    .object(&id)
                    .ok_or_else(|| no_object(&id))?
                    .settle_setting(&self.kinds, &name, value)?;
                Edit::Change(id, Field::Setting(name, value))
            }
            other => other,
        };
        Ok(Command { file, edit })
    }

    fn need(&self, file: &AssetPath) -> Result<&Level, LevelError> {
        self.level(file).ok_or_else(no_file)
    }

    fn check_free(&self, file: &AssetPath, moving: Option<&AssetPath>) -> Result<(), LevelError> {
        check_name(file).map_err(LevelError::new)?;
        let wanted = file.as_str().to_lowercase();
        let taken = self
            .levels
            .keys()
            .filter(|other| Some(*other) != moving)
            .find(|other| other.as_str().to_lowercase() == wanted);
        match taken {
            Some(other) => Err(LevelError::new(format!(
                "the name {:?} is taken by {:?}",
                file.as_str(),
                other.as_str()
            ))),
            None => Ok(()),
        }
    }

    fn swap(&mut self, command: Command) -> Result<Command, LevelError> {
        let Command { file, edit } = command;
        let back = match edit {
            Edit::CreateFile(level) => {
                self.levels.insert(file.clone(), level);
                Edit::DeleteFile
            }
            Edit::DeleteFile => Edit::CreateFile(self.levels.remove(&file).ok_or_else(no_file)?),
            Edit::MoveFile(to) => {
                let level = self.levels.remove(&file).ok_or_else(no_file)?;
                self.levels.insert(to.clone(), level);
                return Ok(Command {
                    file: to,
                    edit: Edit::MoveFile(file),
                });
            }
            inside => self
                .levels
                .get_mut(&file)
                .ok_or_else(no_file)?
                .swap(inside)?,
        };
        Ok(Command { file, edit: back })
    }
}

fn no_file() -> LevelError {
    LevelError::new("there is no such level")
}
