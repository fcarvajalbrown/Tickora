use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt::Display;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use tickora_core::path::AssetPath;

use crate::command::{Command, Edit};
use crate::deletion::agreed_deletions;
use crate::described::plain as plain_name;
use crate::error::{LevelError, Warning};
use crate::graph::{GRAPH_ENDING, GRAPH_FOLDER};
use crate::item_file::{item_file, items_of};
use crate::json::Json;
use crate::kind::Kinds;
use crate::kind_file::{self, KIND_ENDING, KIND_FOLDER};
use crate::language_file::{missing_words, project_languages, texts_of_the_game};
use crate::level::Level;
use crate::light_file::{LIGHT_ENDING, LightBytes, SavedLights, level_of_light, light_of};
use crate::member_text::{members, with_member, without_member};
use crate::meter_file::{meter_file, meters_of};
use crate::origin::{Origin, a_step_made_it, another_worked_in_it};
use crate::outside::{Stamp, stamp};
use crate::project::{Author, LEVEL_ENDING, LEVEL_FOLDER, Project, Step, check_not_taken};
use crate::read;
use crate::script::{self, SCRIPT_ENDING, SCRIPT_FOLDER, graph_of, level_of, script_of};
use crate::text_file::{TEXT_FILES, all_texts, is_text_file, text_of};
use crate::write;

pub const PROJECT_FILE: &str = "tickora.json";
pub const ASSET_FOLDER: &str = "assets";
pub const PROJECT_SETTINGS: [(&str, &str); 7] = [
    ("name", "the name of the game"),
    (
        "first_level",
        "the level file the game starts in, such as \"levels/cellar.level.json\"",
    ),
    ("saving", "places, menu or automatic; usually places"),
    (
        "reading",
        "whether the game stops or goes_on while a note is read; usually stops",
    ),
    (
        "language",
        "the language the texts of the levels are written in, such as \"en\"",
    ),
    (
        "font",
        "the font of the words on screen, such as \"fonts/House.ttf\"",
    ),
    (
        "console",
        "true keeps the developer console in the finished game; usually it is left out",
    ),
];
pub const FONT_FOLDER: &str = "fonts/";
const FONT_ENDINGS: [&str; 2] = [".ttf", ".otf"];
pub(crate) const FORMAT: &str = "tickora-project";
pub(crate) const VERSION: u32 = 0;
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
    pub language: Option<String>,
    pub font: Option<AssetPath>,
    pub console: bool,
    extra: BTreeMap<String, Json>,
}

#[derive(Clone, Debug)]
pub(crate) struct Saved {
    pub bytes: Vec<u8>,
    pub level: Level,
    pub origin: Origin,
}

const SHARED: [(&str, &str); 2] = [(SCRIPT_FOLDER, SCRIPT_ENDING), (GRAPH_FOLDER, GRAPH_ENDING)];

#[derive(Clone, Debug)]
pub(crate) struct SavedScript {
    pub text: String,
    pub origin: Origin,
}

#[derive(Clone, Debug)]
pub struct ProjectFolder {
    pub(crate) root: PathBuf,
    pub(crate) about: ProjectFile,
    about_is_new: bool,
    pub(crate) saved: BTreeMap<AssetPath, Saved>,
    pub(crate) scripts: BTreeMap<AssetPath, SavedScript>,
    lights: SavedLights,
    light_stamps: BTreeMap<AssetPath, Stamp>,
    kind_files: KindFiles,
    pub(crate) others: BTreeMap<AssetPath, Vec<u8>>,
    pub(crate) stamps: BTreeMap<AssetPath, Stamp>,
    pub(crate) doubts: BTreeMap<AssetPath, Option<Vec<u8>>>,
    may_go: BTreeSet<AssetPath>,
    has_left: BTreeSet<AssetPath>,
    taken_back: BTreeSet<AssetPath>,
    from_before: BTreeSet<AssetPath>,
    warnings: Vec<Warning>,
    lasting_warnings: usize,
}

type KindFiles = BTreeMap<AssetPath, Vec<u8>>;

enum Content<'a> {
    About(String),
    Level(&'a Level),
    Script(&'a str),
    Gone,
    Light(&'a LightBytes),
    NoLight,
}

struct Pending<'a> {
    file: AssetPath,
    path: PathBuf,
    bytes: Vec<u8>,
    was_there: bool,
    content: Content<'a>,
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
        let language = match members.text("language")? {
            "" => None,
            code => Some(plain_name("language", code)?),
        };
        let font = match members.text("font")? {
            "" => None,
            text => Some(font_file(text).map_err(|reason| format!("\"font\": {reason}"))?),
        };
        let console = members.flag("console")?;
        Ok(ProjectFile {
            name,
            first_level,
            saving,
            reading,
            language,
            font,
            console,
            extra: members.rest(),
        })
    }

    pub fn with(&self, set: &Json) -> Result<ProjectFile, String> {
        let Json::Object(set) = set else {
            return Err("the settings of a project are an object".to_string());
        };
        let known = PROJECT_SETTINGS.map(|(name, _)| name);
        let mut text = self.write();
        for (name, value) in set {
            if !known.contains(&name.as_str()) {
                return Err(format!(
                    "a project has no setting {name:?}; it has {}",
                    known.join(", ")
                ));
            }
            let changed = match value {
                Json::Null => without_member(&text, name),
                value => with_member(&text, name, value),
            };
            text = changed.map_err(|mistake| mistake.reason)?;
        }
        let about = ProjectFile::read(text.as_bytes()).map_err(|error| error.to_string())?;
        if about.name.is_empty() {
            return Err("a project needs a name".to_string());
        }
        Ok(about)
    }

    pub fn settings(&self) -> Vec<(&'static str, Option<Json>)> {
        let written = members(&self.write()).unwrap_or_default();
        let value = |name: &str| {
            let held = written.iter().find(|held| held.name == name);
            held.map(|held| held.value.clone())
        };
        let known = PROJECT_SETTINGS.iter();
        known.map(|(name, _)| (*name, value(name))).collect()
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
        if let Some(language) = &self.language {
            members.add_text("language", language);
        }
        if let Some(font) = &self.font {
            members.add_text("font", font.as_str());
        }
        if self.console {
            members.add("console", Json::Flag(true));
        }
        members.finish(&self.extra).print()
    }
}

fn font_file(text: &str) -> Result<AssetPath, String> {
    let file = AssetPath::new(text).map_err(|reason| reason.to_string())?;
    let is_a_font = FONT_ENDINGS.iter().any(|ending| text.ends_with(ending));
    if !text.starts_with(FONT_FOLDER) || !is_a_font {
        return Err(format!(
            "{text} is not a .ttf or .otf file in {FONT_FOLDER}"
        ));
    }
    Ok(file)
}

pub(crate) fn plain(text: &str) -> AssetPath {
    AssetPath::new(text).expect("the engine's own file names are valid")
}

pub(crate) fn place(root: &Path, file: &AssetPath) -> Result<PathBuf, String> {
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

pub(crate) fn contents(path: &Path, file: &AssetPath) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{file} cannot be read: {error}")),
    }
}

pub(crate) fn find_files(
    folder: &Path,
    shown: &str,
    endings: &[&str],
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
            find_files(&entry.path(), &inside, endings, files, warnings)?;
        } else if is.is_symlink() {
            skip("it is a link".to_string());
        } else if endings.iter().any(|ending| name.ends_with(ending)) {
            match AssetPath::new(&inside) {
                Ok(file) => files.push(file),
                Err(reason) => skip(reason),
            }
        }
    }
    Ok(())
}

pub(crate) fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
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

fn remove(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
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

pub(crate) fn files_in(
    root: &Path,
    folder: &str,
    endings: &[&str],
    warnings: &mut Vec<Warning>,
) -> Result<Vec<AssetPath>, String> {
    let shown = folder.trim_end_matches('/');
    let folder = place(root, &plain(shown))?;
    let mut files = Vec::new();
    find_files(&folder, shown, endings, &mut files, warnings)?;
    files.sort();
    Ok(files)
}

fn kinds_in(root: &Path, engine: Kinds) -> (Kinds, KindFiles, Vec<Warning>) {
    let mut warnings = Vec::new();
    let mut files = KindFiles::new();
    let mut kinds = engine.clone();
    let warning = |reason: String| Warning {
        object: None,
        reason,
    };
    let found = files_in(root, KIND_FOLDER, &[KIND_ENDING], &mut warnings);
    let found = found.unwrap_or_else(|reason| {
        warnings.push(warning(reason));
        Vec::new()
    });
    for file in found {
        let bytes = place(root, &file).and_then(|path| contents(&path, &file));
        let bytes = match bytes {
            Ok(bytes) => bytes.unwrap_or_default(),
            Err(reason) => {
                warnings.push(warning(reason));
                continue;
            }
        };
        let added = kind_file::read(&engine, &file, &bytes).and_then(|(kind, told)| {
            kinds.add(kind)?;
            Ok(told)
        });
        match added {
            Ok(told) => warnings.extend(told),
            Err(reason) => warnings.push(warning(format!("{file} is not read: {reason}"))),
        }
        files.insert(file, bytes);
    }
    (kinds, files, warnings)
}

pub(crate) fn files_described(
    root: &Path,
    folder: &str,
    ending: &str,
    mut read: impl FnMut(&str, &[u8]) -> Result<Vec<String>, String>,
) -> Vec<Warning> {
    let mut warnings = Vec::new();
    let found = files_in(root, folder, &[ending], &mut warnings);
    let mut told = Vec::new();
    let found = found.unwrap_or_else(|reason| {
        told.push(reason);
        Vec::new()
    });
    for file in found {
        let name = file.as_str();
        let name = name.strip_prefix(folder).unwrap_or(name);
        let name = name.strip_suffix(ending).unwrap_or(name);
        let bytes = place(root, &file).and_then(|path| contents(&path, &file));
        match bytes.and_then(|bytes| read(name, &bytes.unwrap_or_default())) {
            Ok(reasons) => told.extend(reasons.iter().map(|it| format!("{file}: {it}"))),
            Err(reason) => told.push(format!("{file} is not read: {reason}")),
        }
    }
    warnings.extend(told.into_iter().map(|reason| Warning {
        object: None,
        reason,
    }));
    warnings
}

pub fn project_kinds(root: &Path, engine: Kinds) -> (Kinds, Vec<Warning>) {
    let (kinds, _, warnings) = kinds_in(root, engine);
    (kinds, warnings)
}

fn read_fitting(
    kinds: &mut Kinds,
    engine: &Kinds,
    files: &[(impl Display, impl AsRef<[u8]>)],
) -> (Vec<Result<Level, LevelError>>, Vec<Warning>) {
    let mut warnings = Vec::new();
    loop {
        let bytes = files.iter().map(|(_, bytes)| bytes.as_ref());
        let read: Vec<_> = bytes.map(|bytes| Level::read(kinds, bytes)).collect();
        let misfit = files.iter().zip(&read).find_map(|((file, bytes), read)| {
            let error = read.as_ref().err()?;
            let kind = read::kind_of(bytes.as_ref(), error.object.as_ref()?)?;
            let is_of_the_project = kinds.get(&kind).is_some() && engine.get(&kind).is_none();
            is_of_the_project.then(|| (kind, format!("{file} does not fit it: {error}")))
        });
        let Some((kind, why)) = misfit else {
            return (read, warnings);
        };
        kinds.forget(&kind);
        let file = kind_file::kind_file(&kind);
        warnings.push(Warning {
            object: None,
            reason: format!(
                "{file} is not used, because {why}. Mend one of them; until then its objects are kept as they are"
            ),
        });
    }
}

pub fn level_kinds(root: &Path, engine: Kinds, file: &str, level: &[u8]) -> (Kinds, Vec<Warning>) {
    let (mut kinds, mut warnings) = project_kinds(root, engine.clone());
    let (_, told) = read_fitting(&mut kinds, &engine, &[(file, level)]);
    warnings.extend(told);
    (kinds, warnings)
}

fn script_text(root: &Path, file: &AssetPath) -> Result<Option<String>, String> {
    let bytes = contents(&place(root, file)?, file)?;
    let text = bytes.map(String::from_utf8).transpose();
    text.map_err(|_| format!("{file} is not UTF-8 text, so it is not read"))
}

pub(crate) fn whole_text(file: &AssetPath, text: Option<String>) -> Edit {
    if is_text_file(file) {
        Edit::Text(text)
    } else {
        Edit::Script(text)
    }
}

fn text_files(root: &Path) -> Vec<AssetPath> {
    let mut kept: Vec<AssetPath> = Vec::new();
    for (folder, ending) in TEXT_FILES {
        let found = files_in(root, folder, &[ending], &mut Vec::new());
        for file in found.unwrap_or_default() {
            if is_text_file(&file) && check_not_taken(&file, kept.iter()).is_ok() {
                kept.push(file);
            }
        }
    }
    kept
}

pub fn scripts_for(root: &Path, level: &AssetPath) -> (Vec<(AssetPath, String)>, Vec<Warning>) {
    let mut warnings = Vec::new();
    let mut faults = Vec::new();
    let mut shared = Vec::new();
    for (folder, ending) in SHARED {
        match files_in(root, folder, &[ending], &mut warnings) {
            Ok(found) => shared.extend(found),
            Err(reason) => faults.push(reason),
        }
    }
    let own = script_of(level).into_iter().chain(graph_of(level));
    let mut scripts = Vec::new();
    for file in own.chain(shared) {
        match script_text(root, &file) {
            Ok(Some(text)) => scripts.push((file, text)),
            Ok(None) => {}
            Err(reason) => faults.push(reason),
        }
    }
    warnings.extend(faults.into_iter().map(|reason| Warning {
        object: None,
        reason,
    }));
    (scripts, warnings)
}

pub fn level_names(root: &Path) -> Result<Vec<String>, String> {
    let files = files_in(root, LEVEL_FOLDER, &[LEVEL_ENDING], &mut Vec::new())?;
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
        folder.remember_the_others();
        folder.lasting_warnings = folder.warnings.len();
        folder.look_at_the_words_again(&project);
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
            scripts: BTreeMap::new(),
            lights: SavedLights::default(),
            light_stamps: BTreeMap::new(),
            kind_files: KindFiles::new(),
            others: BTreeMap::new(),
            stamps: BTreeMap::new(),
            doubts: BTreeMap::new(),
            may_go: BTreeSet::new(),
            has_left: BTreeSet::new(),
            taken_back: BTreeSet::new(),
            from_before: BTreeSet::new(),
            warnings: Vec::new(),
            lasting_warnings: 0,
        }
    }

    fn read_levels(&mut self, engine: Kinds) -> Result<Project, String> {
        let mut kinds = self.read_kinds(engine.clone());
        let endings = [LEVEL_ENDING, SCRIPT_ENDING, GRAPH_ENDING];
        let files = files_in(&self.root, LEVEL_FOLDER, &endings, &mut self.warnings)?;
        let (files, mut scripts): (Vec<AssetPath>, Vec<AssetPath>) = files
            .into_iter()
            .partition(|file| file.as_str().ends_with(LEVEL_ENDING));
        let mut faults = Vec::new();
        let mut found = Vec::new();
        for file in files {
            match contents(&place(&self.root, &file)?, &file)? {
                Some(bytes) => found.push((file, bytes)),
                None => faults.push(format!("{file} went away while it was read")),
            }
        }
        let (levels, told) = read_fitting(&mut kinds, &engine, &found);
        self.warnings.extend(told);
        for ((file, bytes), level) in found.into_iter().zip(levels) {
            match level {
                Ok(level) => {
                    let origin = Origin::default();
                    let saved = Saved {
                        bytes,
                        level,
                        origin,
                    };
                    self.saved.insert(file, saved);
                }
                Err(error) => faults.push(format!("{file}: {error}")),
            }
        }
        if !faults.is_empty() {
            return Err(faults.join("\n"));
        }
        let levels = self
            .saved
            .iter()
            .map(|(file, saved)| (file.clone(), saved.level.clone()));
        let project = Project::new(kinds, levels).map_err(|refusal| refusal.to_string())?;
        for (folder, ending) in SHARED {
            match files_in(&self.root, folder, &[ending], &mut self.warnings) {
                Ok(shared) => scripts.extend(shared),
                Err(reason) => self.warn(reason),
            }
        }
        let has_a_level = |script: &AssetPath| {
            level_of(script).is_some_and(|level| project.level(&level).is_some())
        };
        let (scripts, refused) = script::readable(scripts, has_a_level);
        for reason in refused {
            self.warn(reason);
        }
        for script in &scripts {
            if script.as_str().starts_with(LEVEL_FOLDER) && !has_a_level(script) {
                let shared = if script::is_graph(script.as_str()) {
                    GRAPH_FOLDER
                } else {
                    SCRIPT_FOLDER
                };
                self.warn(format!(
                    "{script} belongs to no level; functions for every level go in {shared}"
                ));
            }
        }
        self.read_scripts(scripts);
        let texts = self.saved_texts();
        let project = project
            .with_scripts(texts)
            .map_err(|refusal| refusal.to_string())?;
        let project = self.read_text_files(project)?;
        self.light_stamps = self.stamps_of_lights(&project)?;
        self.lights = self.lights_on_disk(&project)?;
        let lights = self.lights.0.clone();
        project
            .with_lights(lights)
            .map_err(|refusal| refusal.to_string())
    }

    fn lights_on_disk(&self, project: &Project) -> Result<SavedLights, String> {
        let files = files_in(&self.root, LEVEL_FOLDER, &[LIGHT_ENDING], &mut Vec::new())?;
        let mut found = SavedLights::default();
        for file in files {
            let has_a_level = level_of_light(&file).is_some_and(|it| project.level(&it).is_some());
            if has_a_level && let Some(bytes) = contents(&place(&self.root, &file)?, &file)? {
                found.0.insert(file, bytes.into());
            }
        }
        Ok(found)
    }

    fn stamps_of_lights(&self, project: &Project) -> Result<BTreeMap<AssetPath, Stamp>, String> {
        let files = files_in(&self.root, LEVEL_FOLDER, &[LIGHT_ENDING], &mut Vec::new())?;
        let stamps = files.into_iter().filter_map(|file| {
            project.level(&level_of_light(&file)?)?;
            let stamp = stamp(&self.root.join(file.as_str()))?;
            Some((file, stamp))
        });
        Ok(stamps.collect())
    }

    pub fn has_other_lights(&mut self, project: &Project) -> Result<bool, String> {
        let stamps = self.stamps_of_lights(project)?;
        if stamps == self.light_stamps {
            return Ok(false);
        }
        let found = self.lights_on_disk(project)?;
        let is_other = found.0 != self.lights.0;
        if !is_other {
            self.light_stamps = stamps;
        }
        Ok(is_other)
    }

    pub fn read_lights_again(&mut self, project: &mut Project) -> Result<Vec<AssetPath>, String> {
        let stamps = self.stamps_of_lights(project)?;
        let found = self.lights_on_disk(project)?;
        let known = self.lights.0.keys();
        let gone = known.filter(|file| !found.0.contains_key(*file));
        let gone = gone.map(|file| Command::new(file, Edit::Light(None)));
        let changed = found
            .0
            .iter()
            .filter(|(file, bytes)| self.lights.differs(file, bytes))
            .map(|(file, bytes)| Command::new(file, Edit::Light(Some(bytes.clone()))));
        let commands: Vec<Command> = gone.chain(changed).collect();
        if commands.is_empty() {
            return Ok(Vec::new());
        }
        let files: Vec<AssetPath> = commands.iter().map(|it| it.file.clone()).collect();
        let names: Vec<&str> = files.iter().map(AssetPath::as_str).collect();
        let name = format!("Read {} again", names.join(" and "));
        project
            .run(Author::Outside, &name, commands)
            .map_err(|refusal| refusal.to_string())?;
        self.lights = found;
        self.light_stamps = stamps;
        Ok(files)
    }

    fn saved_texts(&self) -> Vec<(AssetPath, String)> {
        let texts = self.scripts.iter();
        texts
            .map(|(file, saved)| (file.clone(), saved.text.clone()))
            .collect()
    }

    fn read_text_files(&mut self, project: Project) -> Result<Project, String> {
        for file in text_files(&self.root) {
            if let Ok(Some(text)) = script_text(&self.root, &file) {
                let origin = Origin::default();
                self.scripts.insert(file, SavedScript { text, origin });
            }
        }
        let mut texts = self.saved_texts();
        texts.retain(|(file, _)| is_text_file(file));
        project
            .with_texts(texts)
            .map_err(|refusal| refusal.to_string())
    }

    pub(crate) fn warn_from_now_on(&mut self, reason: String) {
        self.warnings.truncate(self.lasting_warnings);
        if self.warnings.iter().all(|known| known.reason != reason) {
            self.warn(reason);
        }
        self.lasting_warnings = self.warnings.len();
    }

    pub(crate) fn look_at_the_words_again(&mut self, project: &Project) {
        self.warnings.truncate(self.lasting_warnings);
        self.look_for_missing_words(project);
        if let Some(first) = &self.about.first_level
            && project.level(first).is_none()
        {
            self.warn(format!(
                "{PROJECT_FILE} starts with {first}, which is not there"
            ));
        }
    }

    fn look_for_missing_words(&mut self, project: &Project) {
        let (languages, told) = project_languages(&self.root, &self.about);
        self.warnings.extend(told);
        if languages.is_empty() {
            return;
        }
        let (items, _) = items_of(project);
        let texts = texts_of_the_game(&self.about, project, &items);
        for reason in missing_words(&languages, &texts, &BTreeSet::new()) {
            self.warn(reason);
        }
    }

    fn read_kinds(&mut self, kinds: Kinds) -> Kinds {
        let (kinds, files, warnings) = kinds_in(&self.root, kinds);
        self.kind_files = files;
        self.warnings.extend(warnings);
        kinds
    }

    fn warn(&mut self, reason: String) {
        self.warnings.push(Warning {
            object: None,
            reason,
        });
    }

    fn read_scripts(&mut self, files: Vec<AssetPath>) {
        for file in files {
            match script_text(&self.root, &file) {
                Ok(text) => {
                    let text = text.unwrap_or_default();
                    let origin = Origin::default();
                    self.scripts.insert(file, SavedScript { text, origin });
                }
                Err(reason) => self.warn(reason),
            }
        }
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

    fn script_differs(&self, file: &AssetPath, text: &str) -> bool {
        self.scripts
            .get(file)
            .is_none_or(|saved| saved.text != text)
    }

    fn scripts_gone<'a>(
        &'a self,
        project: &'a Project,
    ) -> impl Iterator<Item = (&'a AssetPath, &'a SavedScript)> {
        self.scripts
            .iter()
            .filter(|(file, _)| text_of(project, file).is_none())
    }

    fn all_gone<'a>(
        &'a self,
        project: &'a Project,
    ) -> impl Iterator<Item = (&'a AssetPath, Origin)> {
        let levels = self.gone(project);
        let levels = levels.map(|file| (file, self.saved[file].origin));
        let scripts = self.scripts_gone(project);
        levels.chain(scripts.map(|(file, saved)| (file, saved.origin)))
    }

    pub fn start_without(&self, project: &Project, file: &AssetPath) -> Option<String> {
        if self.is_the_first_level(file) {
            return Some(format!(
                "The game starts in this level. Once it is gone from the disk, the game does not start until first_level in {PROJECT_FILE} names another one."
            ));
        }
        if self.first_level(project) != Some(file) {
            return None;
        }
        let mut levels = project.levels().map(|(file, _)| file);
        let next = levels.find(|other| *other != file)?;
        Some(format!(
            "The game starts in this level, the first by name. Once it is gone from the disk, the game starts in {next}."
        ))
    }

    fn is_the_first_level(&self, file: &AssetPath) -> bool {
        self.about.first_level.as_ref() == Some(file)
    }

    fn may_leave_the_disk(&self, file: &AssetPath, origin: Origin) -> bool {
        self.may_go.contains(file)
            || (origin.may_be_taken_back() && !self.is_the_first_level(file))
            || place(&self.root, file).is_ok_and(|path| contents(&path, file) == Ok(None))
    }

    fn why_it_stays(&self, file: &AssetPath, origin: Origin) -> String {
        let why = if origin.may_be_taken_back() {
            format!(
                "{PROJECT_FILE} names it as the level the game starts in. Name another first_level there"
            )
        } else {
            let whose = if origin.is_ours {
                "it holds saved work of somebody else than who made it"
            } else {
                "it was there before"
            };
            format!(
                "saving does not delete files: {whose}. To be rid of it, delete the file itself (an agent asks with tickora_delete_file)"
            )
        };
        format!(
            "nothing is saved: {file} is no longer in the project, but still on the disk, and {why}, then save again. To have it back, use Redo or open the project again"
        )
    }

    pub fn is_only_on_the_disk(&self, project: &Project, file: &AssetPath) -> bool {
        self.all_gone(project).any(|(gone, _)| gone == file)
    }

    pub fn texts_gone(&self, project: &Project) -> Vec<AssetPath> {
        self.scripts_gone(project)
            .map(|(file, _)| file.clone())
            .filter(is_text_file)
            .collect()
    }

    pub fn unsaved(&self, project: &Project) -> Vec<AssetPath> {
        let about = self.about_is_new.then(|| plain(PROJECT_FILE));
        let changed = project
            .levels()
            .filter(|(file, level)| self.differs(file, level))
            .map(|(file, _)| file);
        let scripts = all_texts(project)
            .filter(|(file, text)| self.script_differs(file, text))
            .map(|(file, _)| file);
        let no_scripts = self.scripts_gone(project).map(|(file, _)| file);
        let levels = self.gone(project).chain(changed);
        let lights = self.lights.changed(project).map(|(file, _)| file);
        let lights = self.lights.gone(project).chain(lights);
        let files = levels.chain(no_scripts).chain(scripts).chain(lights);
        about.into_iter().chain(files.cloned()).collect()
    }

    pub fn changes(&self, project: &Project) -> Vec<Command> {
        let mut commands = Vec::new();
        for file in self.gone(project) {
            commands.push(Command::new(file, Edit::DeleteFile));
        }
        for (file, level) in project.levels() {
            match self.saved.get(file) {
                None => commands.push(Command::new(file, Edit::CreateFile(level.clone()))),
                Some(saved) => {
                    let edits = saved.level.difference(level).into_iter();
                    commands.extend(edits.map(|edit| Command::new(file, edit)));
                }
            }
        }
        for (file, _) in self.scripts_gone(project) {
            commands.push(Command::new(file, whole_text(file, None)));
        }
        for (file, text) in all_texts(project) {
            if self.script_differs(file, text) {
                commands.push(Command::new(file, whole_text(file, Some(text.to_string()))));
            }
        }
        for file in self.lights.gone(project) {
            commands.push(Command::new(file, Edit::Light(None)));
        }
        for (file, bytes) in self.lights.changed(project) {
            commands.push(Command::new(file, Edit::Light(Some(bytes.clone()))));
        }
        commands
    }

    pub fn files_with_lost_work(&self, before: &Project, after: &Project) -> Vec<AssetPath> {
        let stays = self.changes(after);
        let lost = self.changes(before).into_iter();
        let lost = lost.filter(|change| !stays.contains(change));
        let lost: BTreeSet<AssetPath> = lost.map(|change| change.file).collect();
        lost.into_iter().collect()
    }

    pub fn let_go(&mut self, files: impl IntoIterator<Item = AssetPath>) {
        self.may_go.extend(files);
    }

    pub fn with_what_is_gone(
        &self,
        project: &Project,
    ) -> Result<(Project, Vec<AssetPath>), String> {
        let levels = self.gone(project);
        let levels = levels.filter(|file| !self.saved[*file].origin.may_be_taken_back());
        let levels = levels.map(|file| (file.clone(), self.saved[file].level.clone()));
        let levels: Vec<(AssetPath, Level)> = levels.collect();
        let texts = self.scripts_gone(project);
        let texts = texts.filter(|(_, saved)| !saved.origin.may_be_taken_back());
        let texts = texts.map(|(file, saved)| (file.clone(), saved.text.clone()));
        let (texts, scripts): (Vec<_>, Vec<_>) = texts.partition(|(file, _)| is_text_file(file));
        let files = levels.iter().map(|(file, _)| file);
        let files = files.chain(scripts.iter().chain(&texts).map(|(file, _)| file));
        let files = files.cloned().collect();
        let whole = project.clone().with_levels(levels);
        let whole = whole.and_then(|project| project.with_scripts(scripts));
        let whole = whole.and_then(|project| project.with_texts(texts));
        let whole = whole.map_err(|refusal| refusal.to_string())?;
        Ok((whole, files))
    }

    pub fn was_undone(&mut self, step: &Step) {
        for file in agreed_deletions(step) {
            let was_waiting = self.may_go.remove(&file);
            let had_left = self.has_left.remove(&file);
            if was_waiting || had_left {
                self.taken_back.insert(file);
            } else {
                self.taken_back.remove(&file);
            }
        }
    }

    pub fn was_redone(&mut self, step: &Step) {
        for file in agreed_deletions(step) {
            if self.taken_back.remove(&file) {
                self.may_go.insert(file);
            }
        }
    }

    pub fn change_about(&mut self, about: ProjectFile) -> Result<(), String> {
        if !self.about_is_new {
            let file = plain(PROJECT_FILE);
            let path = place(&self.root, &file)?;
            let found = contents(&path, &file)?.unwrap_or_default();
            if ProjectFile::read(&found).ok().as_ref() != Some(&self.about) {
                return Err(format!(
                    "nothing is changed: another program changed {file} since the project was opened"
                ));
            }
            let bytes = about.write().into_bytes();
            write_whole(&path, &bytes)
                .map_err(|error| format!("{file} cannot be written: {error}"))?;
            if let Some(stamp) = stamp(&path) {
                self.stamps.insert(file.clone(), stamp);
            }
            self.others.insert(file, bytes);
        }
        self.about = about;
        Ok(())
    }

    pub fn save(&mut self, project: &Project) -> Result<Vec<AssetPath>, String> {
        let mut gone = self.all_gone(project);
        let stays = gone.find(|(file, origin)| !self.may_leave_the_disk(file, *origin));
        if let Some((file, origin)) = stays {
            return Err(self.why_it_stays(file, origin));
        }
        drop(gone);
        let is_back =
            |file: &AssetPath| project.level(file).is_some() || text_of(project, file).is_some();
        self.may_go.retain(|file| !is_back(file));
        self.write_files(project, |_| true)
    }

    pub fn save_level(&mut self, project: &Project, file: &AssetPath) -> Result<(), String> {
        let beside = [script_of(file), graph_of(file), light_of(file)];
        self.write_files(project, |other| {
            other == file || beside.iter().flatten().any(|it| it == other)
        })
        .map(|_| ())
    }

    fn write_files(
        &mut self,
        project: &Project,
        is_wanted: impl Fn(&AssetPath) -> bool,
    ) -> Result<Vec<AssetPath>, String> {
        let mut pending = Vec::new();
        for (file, text) in all_texts(project) {
            if is_wanted(file) && self.script_differs(file, text) {
                pending.push(self.pending(file.clone(), Content::Script(text))?);
            }
        }
        for (file, level) in project.levels() {
            if is_wanted(file) && self.differs(file, level) {
                pending.push(self.pending(file.clone(), Content::Level(level))?);
            }
        }
        if self.about_is_new {
            pending.push(self.pending(plain(PROJECT_FILE), Content::About(self.about.write()))?);
        }
        for (file, origin) in self.all_gone(project) {
            if is_wanted(file) && self.may_leave_the_disk(file, origin) {
                pending.push(self.pending(file.clone(), Content::Gone)?);
            }
        }
        for (file, bytes) in self.lights.changed(project) {
            if is_wanted(file) {
                pending.push(self.pending(file.clone(), Content::Light(bytes))?);
            }
        }
        for file in self.lights.gone(project) {
            if is_wanted(file) {
                pending.push(self.pending(file.clone(), Content::NoLight)?);
            }
        }
        let mut written = Vec::with_capacity(pending.len());
        for Pending {
            file,
            path,
            bytes,
            was_there,
            content,
        } in pending
        {
            let done = match content {
                Content::Gone | Content::NoLight => remove(&path),
                _ => write_whole(&path, &bytes),
            };
            done.map_err(|error| half_saved(&file, &error, &written))?;
            match stamp(&path) {
                Some(stamp) => self.stamps.insert(file.clone(), stamp),
                None => self.stamps.remove(&file),
            };
            let made_now = Origin {
                is_ours: !was_there
                    && (!self.from_before.contains(&file) || a_step_made_it(project, &file)),
                ..Origin::default()
            };
            if !matches!(content, Content::Gone) {
                self.has_left.remove(&file);
            }
            match content {
                Content::About(_) => {
                    self.about_is_new = false;
                    self.others.insert(file.clone(), bytes);
                }
                Content::Level(level) => {
                    let known = self.saved.get(&file).map(|saved| saved.origin);
                    let saved = Saved {
                        bytes,
                        level: level.clone(),
                        origin: known.unwrap_or(made_now),
                    };
                    self.saved.insert(file.clone(), saved);
                }
                Content::Script(text) => {
                    let known = self.scripts.get(&file).map(|saved| saved.origin);
                    let saved = SavedScript {
                        text: text.to_string(),
                        origin: known.unwrap_or(made_now),
                    };
                    self.scripts.insert(file.clone(), saved);
                }
                Content::Gone => {
                    self.forget(&file);
                    if self.may_go.remove(&file) {
                        self.has_left.insert(file.clone());
                    }
                }
                Content::Light(light) => {
                    self.lights.0.insert(file.clone(), light.clone());
                }
                Content::NoLight => {
                    self.lights.0.remove(&file);
                }
            }
            written.push(file);
        }
        self.see_whose_work_is_saved(project, is_wanted);
        Ok(written)
    }

    pub(crate) fn forget(&mut self, file: &AssetPath) {
        let level = self.saved.remove(file).map(|saved| saved.origin);
        let script = self.scripts.remove(file).map(|saved| saved.origin);
        if level.or(script).is_some_and(|origin| !origin.is_ours) {
            self.from_before.insert(file.clone());
        }
    }

    pub(crate) fn was_taken_away_by_another(&mut self, file: &AssetPath) {
        self.from_before.remove(file);
    }

    fn see_whose_work_is_saved(
        &mut self,
        project: &Project,
        is_wanted: impl Fn(&AssetPath) -> bool,
    ) {
        let levels = self.saved.iter_mut();
        let levels = levels.map(|(file, saved)| (file, &mut saved.origin));
        let scripts = self.scripts.iter_mut();
        let scripts = scripts.map(|(file, saved)| (file, &mut saved.origin));
        for (file, origin) in levels.chain(scripts) {
            let is_saved = project.level(file).is_some() || text_of(project, file).is_some();
            if origin.is_ours && is_saved && is_wanted(file) {
                origin.holds_work_of_another = another_worked_in_it(project, file);
            }
        }
    }

    pub fn write_copy(&self, project: &Project, root: &Path) -> Result<(), String> {
        let about = (plain(PROJECT_FILE), self.about.write());
        let levels = project
            .levels()
            .map(|(file, level)| (file.clone(), level.write()));
        let scripts = project
            .functions()
            .map(|(file, text)| (file.clone(), text.to_string()));
        let texts = std::iter::once(about).chain(levels).chain(scripts);
        let texts = texts.map(|(file, text)| (file, text.into_bytes()));
        let kinds = self.kind_files.iter();
        let kinds = kinds.map(|(file, bytes)| (file.clone(), bytes.clone()));
        let (items, _) = items_of(project);
        let items = items.iter();
        let items = items.map(|(name, item)| (plain(&item_file(name)), item.write()));
        let (meters, _) = meters_of(project);
        let meters = meters.iter();
        let meters = meters.map(|(name, meter)| (plain(&meter_file(name)), meter.write()));
        let carried = items.chain(meters);
        let carried = carried.map(|(file, text)| (file, text.into_bytes()));
        let lights = project.lights();
        let lights = lights.map(|(file, bytes)| (file.clone(), bytes.to_vec()));
        for (file, bytes) in texts.chain(kinds).chain(carried).chain(lights) {
            let path = place(root, &file)?;
            write_whole(&path, &bytes)
                .map_err(|error| format!("{} cannot be written: {error}", path.display()))?;
        }
        Ok(())
    }

    fn pending<'a>(&self, file: AssetPath, content: Content<'a>) -> Result<Pending<'a>, String> {
        let path = place(&self.root, &file)?;
        let bytes = match &content {
            Content::About(text) => text.clone().into_bytes(),
            Content::Level(level) => level.write().into_bytes(),
            Content::Script(text) => text.as_bytes().to_vec(),
            Content::Light(bytes) => bytes.to_vec(),
            Content::Gone | Content::NoLight => Vec::new(),
        };
        let level = self.saved.get(&file).map(|saved| saved.bytes.as_slice());
        let script = self.scripts.get(&file).map(|saved| saved.text.as_bytes());
        let light = self.lights.0.get(&file).map(|saved| &**saved);
        let known = level.or(script).or(light);
        let found = contents(&path, &file)?;
        let is_done = match &content {
            Content::Gone | Content::NoLight => found.is_none(),
            _ => found.as_ref() == Some(&bytes),
        };
        if found.as_deref() != known && !is_done {
            return Err(format!(
                "nothing is saved: another program changed {file} since the project was opened"
            ));
        }
        Ok(Pending {
            file,
            path,
            bytes,
            was_there: found.is_some(),
            content,
        })
    }
}
