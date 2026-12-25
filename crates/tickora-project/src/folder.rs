use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use tickora_core::path::AssetPath;

use crate::error::{LevelError, Warning};
use crate::json::Json;
use crate::kind::Kinds;
use crate::level::Level;
use crate::project::{LEVEL_ENDING, LEVEL_FOLDER, Project};
use crate::read;
use crate::write;

pub const PROJECT_FILE: &str = "tickora.json";
pub const ASSET_FOLDER: &str = "assets";
const FORMAT: &str = "tickora-project";
const VERSION: u32 = 0;
const FIRST_LEVEL: &str = "main";
const FIRST_LEVEL_NAME: &str = "Main";
const HALF_WRITTEN: &str = ".saving";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Saving {
    #[default]
    Places,
    Menu,
    Automatic,
}

impl Saving {
    pub const ALL: [Saving; 3] = [Saving::Places, Saving::Menu, Saving::Automatic];

    pub fn name(self) -> &'static str {
        match self {
            Saving::Places => "places",
            Saving::Menu => "menu",
            Saving::Automatic => "automatic",
        }
    }

    fn read(text: &str) -> Result<Saving, String> {
        let known = Saving::ALL.into_iter().find(|way| way.name() == text);
        known.ok_or_else(|| {
            format!("\"saving\" is \"places\", \"menu\" or \"automatic\", found {text:?}")
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WhileReading {
    #[default]
    Stops,
    GoesOn,
}

impl WhileReading {
    pub const ALL: [WhileReading; 2] = [WhileReading::Stops, WhileReading::GoesOn];

    pub fn name(self) -> &'static str {
        match self {
            WhileReading::Stops => "stops",
            WhileReading::GoesOn => "goes_on",
        }
    }

    fn read(text: &str) -> Result<WhileReading, String> {
        let known = WhileReading::ALL.into_iter();
        let mut known = known.filter(|way| way.name() == text);
        known
            .next()
            .ok_or_else(|| format!("\"reading\" is \"stops\" or \"goes_on\", found {text:?}"))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProjectFile {
    pub name: String,
    pub first_level: Option<AssetPath>,
    pub saving: Option<Saving>,
    pub reading: Option<WhileReading>,
    extra: BTreeMap<String, Json>,
}

#[derive(Clone, Debug)]
struct Saved {
    bytes: Vec<u8>,
    level: Level,
}

#[derive(Clone, Debug)]
pub struct ProjectFolder {
    root: PathBuf,
    about: ProjectFile,
    about_is_new: bool,
    saved: BTreeMap<AssetPath, Saved>,
    warnings: Vec<Warning>,
}

struct Pending<'a> {
    file: AssetPath,
    path: PathBuf,
    bytes: Vec<u8>,
    level: Option<&'a Level>,
}

impl ProjectFile {
    pub fn new(name: &str) -> ProjectFile {
        ProjectFile {
            name: name.to_string(),
            ..ProjectFile::default()
        }
    }

    pub fn read(bytes: &[u8]) -> Result<ProjectFile, LevelError> {
        let json = read::parse(bytes)?;
        if let Some(name) = json.repeated_name() {
            return Err(LevelError::new(format!("has {name:?} twice")));
        }
        ProjectFile::from_json(&json).map_err(LevelError::new)
    }

    fn from_json(json: &Json) -> Result<ProjectFile, String> {
        let mut members = read::Members::of(json)?;
        let format = members.need("format")?;
        read::check_format(format, FORMAT, VERSION, "project")?;
        let name = members.text("name")?.to_string();
        let first_level = match members.text("first_level")? {
            "" => None,
            text => {
                Some(AssetPath::new(text).map_err(|reason| format!("\"first_level\": {reason}"))?)
            }
        };
        let saving = match members.text("saving")? {
            "" => None,
            text => Some(Saving::read(text)?),
        };
        let reading = match members.text("reading")? {
            "" => None,
            text => Some(WhileReading::read(text)?),
        };
        Ok(ProjectFile {
            name,
            first_level,
            saving,
            reading,
            extra: members.rest(),
        })
    }

    pub fn write(&self) -> String {
        let mut members = write::Members::default();
        members.add("format", Json::Text(format!("{FORMAT} {VERSION}")));
        members.add("name", Json::Text(self.name.clone()));
        if let Some(level) = &self.first_level {
            members.add_text("first_level", level.as_str());
        }
        if let Some(saving) = self.saving {
            members.add_text("saving", saving.name());
        }
        if let Some(reading) = self.reading {
            members.add_text("reading", reading.name());
        }
        members.finish(&self.extra).print()
    }
}

fn plain(text: &str) -> AssetPath {
    AssetPath::new(text).expect("the engine's own file names are valid")
}

fn place(root: &Path, file: &AssetPath) -> Result<PathBuf, String> {
    let failed = |error: std::io::Error| format!("{file} cannot be reached: {error}");
    let path = root.join(file.as_str());
    let root = match root.canonicalize() {
        Ok(root) => root,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(path),
        Err(error) => return Err(failed(error)),
    };
    if !root.is_dir() {
        return Err("a project is a folder, and this is a file".to_string());
    }
    for part in path.ancestors() {
        match fs::symlink_metadata(part) {
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(failed(error)),
            Ok(_) if part.canonicalize().map_err(failed)?.starts_with(&root) => return Ok(path),
            Ok(_) => break,
        }
    }
    Err(format!("{file} is a link that leaves the project folder"))
}

fn contents(path: &Path, file: &AssetPath) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{file} cannot be read: {error}")),
    }
}

fn find_levels(
    folder: &Path,
    shown: &str,
    files: &mut Vec<AssetPath>,
    warnings: &mut Vec<Warning>,
) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("{shown} cannot be listed: {error}");
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(failed(error)),
    };
    for entry in entries {
        let entry = entry.map_err(failed)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let is = entry.file_type().map_err(failed)?;
        let inside = format!("{shown}/{name}");
        let mut skip = |reason: String| {
            warnings.push(Warning {
                object: None,
                reason: format!("{inside} is not read: {reason}"),
            });
        };
        if is.is_dir() {
            find_levels(&entry.path(), &inside, files, warnings)?;
        } else if is.is_symlink() {
            skip("it is a link".to_string());
        } else if name.ends_with(LEVEL_ENDING) {
            match AssetPath::new(&inside) {
                Ok(file) => files.push(file),
                Err(reason) => skip(reason),
            }
        }
    }
    Ok(())
}

fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut name = path.file_name().map(OsString::from).unwrap_or_default();
    name.push(HALF_WRITTEN);
    let half = path.with_file_name(name);
    let written = fs::File::create(&half)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&half, path));
    if written.is_err() {
        let _ = fs::remove_file(&half);
    }
    written
}

fn half_saved(file: &AssetPath, error: &std::io::Error, written: &[AssetPath]) -> String {
    let failed = format!("{file} cannot be written: {error}");
    if written.is_empty() {
        return format!("nothing is saved: {failed}");
    }
    let written: Vec<&str> = written.iter().map(AssetPath::as_str).collect();
    format!("{failed}; already saved: {}", written.join(", "))
}

pub fn level_file(name: &str) -> String {
    format!("{LEVEL_FOLDER}{name}{LEVEL_ENDING}")
}

pub fn level_name(file: &AssetPath) -> Option<&str> {
    file.as_str()
        .strip_prefix(LEVEL_FOLDER)?
        .strip_suffix(LEVEL_ENDING)
}

fn level_files(root: &Path, warnings: &mut Vec<Warning>) -> Result<Vec<AssetPath>, String> {
    let shown = LEVEL_FOLDER.trim_end_matches('/');
    let folder = place(root, &plain(shown))?;
    let mut files = Vec::new();
    find_levels(&folder, shown, &mut files, warnings)?;
    files.sort();
    Ok(files)
}

pub fn level_names(root: &Path) -> Result<Vec<String>, String> {
    let files = level_files(root, &mut Vec::new())?;
    Ok(files
        .iter()
        .filter_map(level_name)
        .map(str::to_string)
        .collect())
}

impl ProjectFolder {
    pub fn open(root: &Path, kinds: Kinds) -> Result<(ProjectFolder, Project), String> {
        let file = plain(PROJECT_FILE);
        let bytes = contents(&place(root, &file)?, &file)?
            .ok_or_else(|| format!("there is no project here: {PROJECT_FILE} is missing"))?;
        let about = ProjectFile::read(&bytes).map_err(|error| format!("{file}: {error}"))?;
        let mut folder = ProjectFolder::around(root, about, false);
        let project = folder.read_levels(kinds)?;
        if let Some(first) = &folder.about.first_level
            && project.level(first).is_none()
        {
            folder.warnings.push(Warning {
                object: None,
                reason: format!("{PROJECT_FILE} starts with {first}, which is not there"),
            });
        }
        Ok((folder, project))
    }

    pub fn create(
        root: &Path,
        name: &str,
        kinds: Kinds,
    ) -> Result<(ProjectFolder, Project), String> {
        let file = plain(PROJECT_FILE);
        if fs::symlink_metadata(place(root, &file)?).is_ok() {
            return Err(format!("there is already a project here: {PROJECT_FILE}"));
        }
        let mut folder = ProjectFolder::around(root, ProjectFile::new(name), true);
        let mut project = folder.read_levels(kinds)?;
        if project.levels().len() == 0 {
            let file = plain(&level_file(FIRST_LEVEL));
            project = Project::new(
                project.kinds().clone(),
                [(file, Level::new(FIRST_LEVEL_NAME))],
            )
            .map_err(|refusal| refusal.to_string())?;
        }
        folder.about.first_level = project.levels().next().map(|(file, _)| file.clone());
        Ok((folder, project))
    }

    fn around(root: &Path, about: ProjectFile, about_is_new: bool) -> ProjectFolder {
        ProjectFolder {
            root: root.to_path_buf(),
            about,
            about_is_new,
            saved: BTreeMap::new(),
            warnings: Vec::new(),
        }
    }

    fn read_levels(&mut self, kinds: Kinds) -> Result<Project, String> {
        let files = level_files(&self.root, &mut self.warnings)?;
        let mut faults = Vec::new();
        for file in files {
            let read = contents(&place(&self.root, &file)?, &file)?
                .ok_or_else(|| format!("{file} went away while it was read"))
                .and_then(|bytes| match Level::read(&kinds, &bytes) {
                    Ok(level) => Ok(Saved { bytes, level }),
                    Err(error) => Err(format!("{file}: {error}")),
                });
            match read {
                Ok(saved) => {
                    self.saved.insert(file, saved);
                }
                Err(fault) => faults.push(fault),
            }
        }
        if !faults.is_empty() {
            return Err(faults.join("\n"));
        }
        let levels = self
            .saved
            .iter()
            .map(|(file, saved)| (file.clone(), saved.level.clone()));
        Project::new(kinds, levels).map_err(|refusal| refusal.to_string())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn about(&self) -> &ProjectFile {
        &self.about
    }

    pub fn first_level<'a>(&'a self, project: &'a Project) -> Option<&'a AssetPath> {
        self.about
            .first_level
            .as_ref()
            .filter(|file| project.level(file).is_some())
            .or_else(|| project.levels().next().map(|(file, _)| file))
    }

    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }

    fn differs(&self, file: &AssetPath, level: &Level) -> bool {
        self.saved
            .get(file)
            .is_none_or(|saved| saved.level != *level)
    }

    fn gone<'a>(&'a self, project: &'a Project) -> impl Iterator<Item = &'a AssetPath> {
        self.saved
            .keys()
            .filter(|file| project.level(file).is_none())
    }

    pub fn unsaved(&self, project: &Project) -> Vec<AssetPath> {
        let about = self.about_is_new.then(|| plain(PROJECT_FILE));
        let changed = project
            .levels()
            .filter(|(file, level)| self.differs(file, level))
            .map(|(file, _)| file);
        about
            .into_iter()
            .chain(self.gone(project).chain(changed).cloned())
            .collect()
    }

    pub fn save(&mut self, project: &Project) -> Result<Vec<AssetPath>, String> {
        if let Some(file) = self.gone(project).next() {
            return Err(format!(
                "nothing is saved: {file} was deleted or moved, and saving does not delete files"
            ));
        }
        self.write_levels(project, |_| true)
    }

    pub fn save_level(&mut self, project: &Project, file: &AssetPath) -> Result<(), String> {
        self.write_levels(project, |other| other == file)
            .map(|_| ())
    }

    fn write_levels(
        &mut self,
        project: &Project,
        is_wanted: impl Fn(&AssetPath) -> bool,
    ) -> Result<Vec<AssetPath>, String> {
        let mut pending = Vec::new();
        for (file, level) in project.levels() {
            if is_wanted(file) && self.differs(file, level) {
                pending.push(self.pending(file.clone(), level.write(), Some(level))?);
            }
        }
        if self.about_is_new {
            pending.push(self.pending(plain(PROJECT_FILE), self.about.write(), None)?);
        }
        let mut written = Vec::with_capacity(pending.len());
        for Pending {
            file,
            path,
            bytes,
            level,
        } in pending
        {
            write_whole(&path, &bytes).map_err(|error| half_saved(&file, &error, &written))?;
            match level.cloned() {
                Some(level) => {
                    self.saved.insert(file.clone(), Saved { bytes, level });
                }
                None => self.about_is_new = false,
            }
            written.push(file);
        }
        Ok(written)
    }

    pub fn write_copy(&self, project: &Project, root: &Path) -> Result<(), String> {
        let about = (plain(PROJECT_FILE), self.about.write());
        let levels = project
            .levels()
            .map(|(file, level)| (file.clone(), level.write()));
        for (file, text) in std::iter::once(about).chain(levels) {
            let path = place(root, &file)?;
            write_whole(&path, text.as_bytes())
                .map_err(|error| format!("{} cannot be written: {error}", path.display()))?;
        }
        Ok(())
    }

    fn pending<'a>(
        &self,
        file: AssetPath,
        text: String,
        level: Option<&'a Level>,
    ) -> Result<Pending<'a>, String> {
        let path = place(&self.root, &file)?;
        let bytes = text.into_bytes();
        let known = self.saved.get(&file).map(|saved| &saved.bytes);
        let found = contents(&path, &file)?;
        if found.as_ref() != known && found.as_ref() != Some(&bytes) {
            return Err(format!(
                "nothing is saved: another program changed {file} since the project was opened"
            ));
        }
        Ok(Pending {
            file,
            path,
            bytes,
            level,
        })
    }
}
