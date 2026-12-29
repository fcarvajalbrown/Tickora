use std::collections::{BTreeMap, VecDeque};

use tickora_core::path::AssetPath;

use crate::command::{Command, Edit, Field, Refusal, no_object};
use crate::error::LevelError;
use crate::id::LEVEL;
use crate::kind::Kinds;
use crate::level::Level;
use crate::light_file::LightBytes;
use crate::{light_file, line, script, text_file};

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
    scripts: BTreeMap<AssetPath, String>,
    texts: BTreeMap<AssetPath, String>,
    lights: BTreeMap<AssetPath, LightBytes>,
    timeline: VecDeque<Step>,
    now: usize,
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

pub(crate) fn check_name(file: &AssetPath) -> Result<(), String> {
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
        let project = Project {
            kinds,
            levels: BTreeMap::new(),
            scripts: BTreeMap::new(),
            texts: BTreeMap::new(),
            lights: BTreeMap::new(),
            timeline: VecDeque::new(),
            now: 0,
            steps_kept: STEPS_KEPT,
        };
        project.with_levels(levels)
    }

    pub(crate) fn with_levels(
        mut self,
        levels: impl IntoIterator<Item = (AssetPath, Level)>,
    ) -> Result<Project, Refusal> {
        for (position, (file, level)) in levels.into_iter().enumerate() {
            let command = Command::new(&file, Edit::CreateFile(level));
            self.change(command).map_err(|error| Refusal {
                position,
                file,
                error,
            })?;
        }
        Ok(self)
    }

    pub fn with_scripts(
        mut self,
        scripts: impl IntoIterator<Item = (AssetPath, String)>,
    ) -> Result<Project, Refusal> {
        for (position, (file, text)) in scripts.into_iter().enumerate() {
            let command = Command::new(&file, Edit::Script(Some(text)));
            self.change(command).map_err(|error| Refusal {
                position,
                file,
                error,
            })?;
        }
        Ok(self)
    }

    pub fn with_texts(
        mut self,
        texts: impl IntoIterator<Item = (AssetPath, String)>,
    ) -> Result<Project, Refusal> {
        for (position, (file, text)) in texts.into_iter().enumerate() {
            let command = Command::new(&file, Edit::Text(Some(text)));
            self.change(command).map_err(|error| Refusal {
                position,
                file,
                error,
            })?;
        }
        Ok(self)
    }

    pub fn with_lights(
        mut self,
        lights: impl IntoIterator<Item = (AssetPath, LightBytes)>,
    ) -> Result<Project, Refusal> {
        for (position, (file, bytes)) in lights.into_iter().enumerate() {
            let command = Command::new(&file, Edit::Light(Some(bytes)));
            self.change(command).map_err(|error| Refusal {
                position,
                file,
                error,
            })?;
        }
        Ok(self)
    }

    pub fn light(&self, file: &AssetPath) -> Option<&LightBytes> {
        self.lights.get(file)
    }

    pub fn lights(&self) -> impl ExactSizeIterator<Item = (&AssetPath, &LightBytes)> {
        self.lights.iter()
    }

    pub fn text(&self, file: &AssetPath) -> Option<&str> {
        self.texts.get(file).map(String::as_str)
    }

    pub fn texts(&self) -> impl ExactSizeIterator<Item = (&AssetPath, &str)> {
        self.texts.iter().map(|(file, text)| (file, text.as_str()))
    }

    pub fn script(&self, file: &AssetPath) -> Option<&str> {
        self.scripts.get(file).map(String::as_str)
    }

    pub fn functions(&self) -> impl ExactSizeIterator<Item = (&AssetPath, &str)> {
        self.scripts
            .iter()
            .map(|(file, text)| (file, text.as_str()))
    }

    pub fn scripts(&self) -> impl Iterator<Item = (&AssetPath, &str)> {
        self.functions()
            .filter(|(file, _)| !script::is_graph(file.as_str()))
    }

    pub fn graphs(&self) -> impl Iterator<Item = (&AssetPath, &str)> {
        self.functions()
            .filter(|(file, _)| script::is_graph(file.as_str()))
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
        self.timeline.range(..self.now)
    }

    pub fn undone(&self) -> impl DoubleEndedIterator<Item = &Step> + ExactSizeIterator {
        self.timeline.range(self.now..)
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
                    self.replay(
                        changes
                            .into_iter()
                            .rev()
                            .map(|change| change.undone)
                            .collect(),
                    );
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
        self.timeline.truncate(self.now);
        self.timeline.push_back(Step {
            name: name.to_string(),
            by,
            changes,
        });
        self.now += 1;
        self.drop_oldest();
        Ok(self.now.checked_sub(1).map(|last| &self.timeline[last]))
    }

    pub fn preview(&self, file: &AssetPath, edits: Vec<Edit>) -> Result<Level, LevelError> {
        let level = self.need(file)?.clone();
        let mut aside = Project {
            kinds: self.kinds.clone(),
            levels: BTreeMap::from([(file.clone(), level)]),
            scripts: BTreeMap::new(),
            texts: BTreeMap::new(),
            lights: BTreeMap::new(),
            timeline: VecDeque::new(),
            now: 0,
            steps_kept: 0,
        };
        for edit in edits {
            aside.change(Command::new(file, edit))?;
        }
        aside.levels.remove(file).ok_or_else(no_file)
    }

    pub fn undo(&mut self) -> Option<&Step> {
        let last = self.now.checked_sub(1)?;
        let back = self.timeline[last]
            .changes
            .iter()
            .rev()
            .map(|change| change.undone.clone())
            .collect();
        self.replay(back);
        self.now = last;
        self.timeline.get(last)
    }

    pub fn redo(&mut self) -> Option<&Step> {
        let next = self.now;
        let again = self
            .timeline
            .get(next)?
            .changes
            .iter()
            .map(|change| change.done.clone())
            .collect();
        self.replay(again);
        self.now += 1;
        self.timeline.get(next)
    }

    fn drop_oldest(&mut self) {
        let extra = self.now.saturating_sub(self.steps_kept);
        self.timeline.drain(..extra);
        self.now -= extra;
    }

    fn replay(&mut self, commands: Vec<Command>) {
        for command in commands {
            self.swap(command).expect(HISTORY_FITS);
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
            Edit::Script(text) => {
                script::check_name(&file).map_err(LevelError::new)?;
                if text.is_some() && !self.scripts.contains_key(&file) {
                    check_not_taken(&file, self.scripts.keys())?;
                }
                Edit::Script(text)
            }
            Edit::Text(text) => {
                text_file::check_name(&file).map_err(LevelError::new)?;
                if text.is_some() && !self.texts.contains_key(&file) {
                    check_not_taken(&file, self.texts.keys())?;
                }
                Edit::Text(text)
            }
            Edit::Light(bytes) => {
                light_file::check_name(&file).map_err(LevelError::new)?;
                if bytes.is_some() && !self.lights.contains_key(&file) {
                    check_not_taken(&file, self.lights.keys())?;
                }
                Edit::Light(bytes)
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
                self.need(&file)?.check_room(&self.kinds, &object)?;
                self.need(&file)?.check_lines(object.on().len(), 0)?;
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
            Edit::On(lines) => {
                let level = self.need(&file)?;
                line::check_new(Some(self.kinds.world()), LEVEL, level.on(), &lines)
                    .map_err(|reason| LevelError::about("the level", reason))?;
                level.check_lines(lines.len(), level.on().len())?;
                Edit::On(lines)
            }
            Edit::Change(id, Field::On(lines)) => {
                let level = self.need(&file)?;
                let object = level.object(&id).ok_or_else(|| no_object(&id))?;
                let kind = self.kinds.get(object.kind());
                line::check_new(kind, object.kind(), object.on(), &lines)
                    .map_err(|reason| LevelError::about(&id, reason))?;
                level.check_lines(lines.len(), object.on().len())?;
                Edit::Change(id, Field::On(lines))
            }
            Edit::Change(id, Field::Turn(turn)) => {
                let level = self.need(&file)?;
                let object = level.object(&id).ok_or_else(|| no_object(&id))?;
                if let Some(kind) = self.kinds.get(object.kind()) {
                    kind.check_turn(&turn)
                        .map_err(|reason| LevelError::about(&id, reason))?;
                }
                Edit::Change(id, Field::Turn(turn))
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
        let others = self.levels.keys();
        check_not_taken(file, others.filter(|other| Some(*other) != moving))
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
            Edit::Script(text) => Edit::Script(match text {
                Some(text) => self.scripts.insert(file.clone(), text),
                None => self.scripts.remove(&file),
            }),
            Edit::Text(text) => Edit::Text(match text {
                Some(text) => self.texts.insert(file.clone(), text),
                None => self.texts.remove(&file),
            }),
            Edit::Light(bytes) => Edit::Light(match bytes {
                Some(bytes) => self.lights.insert(file.clone(), bytes),
                None => self.lights.remove(&file),
            }),
            inside => self
                .levels
                .get_mut(&file)
                .ok_or_else(no_file)?
                .swap(inside)?,
        };
        Ok(Command { file, edit: back })
    }
}

pub(crate) fn check_not_taken<'a>(
    file: &AssetPath,
    mut others: impl Iterator<Item = &'a AssetPath>,
) -> Result<(), LevelError> {
    let wanted = file.as_str().to_lowercase();
    match others.find(|other| other.as_str().to_lowercase() == wanted) {
        Some(other) => Err(LevelError::new(format!(
            "the name {:?} is taken by {:?}",
            file.as_str(),
            other.as_str()
        ))),
        None => Ok(()),
    }
}

fn no_file() -> LevelError {
    LevelError::new("there is no such level")
}
