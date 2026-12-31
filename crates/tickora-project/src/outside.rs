use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::SystemTime;

use tickora_core::path::AssetPath;

use crate::both::{Clash, Joining, Keep};
use crate::command::{Command, Edit};
use crate::difference::whole_difference;
use crate::folder::{
    PROJECT_FILE, ProjectFile, ProjectFolder, Saved, SavedScript, contents, files_in, place, plain,
    whole_text, write_whole,
};
use crate::graph::{GRAPH_ENDING, GRAPH_FOLDER};
use crate::item_file::{ITEM_ENDING, ITEM_FOLDER};
use crate::kind::Kinds;
use crate::kind_file::{KIND_ENDING, KIND_FOLDER};
use crate::language_file::{LANGUAGE_ENDING, LANGUAGE_FOLDER};
use crate::level::Level;
use crate::member_text::members;
use crate::meter_file::{METER_ENDING, METER_FOLDER};
use crate::origin::Origin;
use crate::project::{self, Author, LEVEL_ENDING, LEVEL_FOLDER, Project, check_not_taken};
use crate::script::{self, SCRIPT_ENDING, SCRIPT_FOLDER};
use crate::table_file::{TABLE_ENDING, TABLE_FOLDER};
use crate::text_file::{MATERIAL_ENDING, MATERIAL_FOLDER, all_texts, is_text_file, text_of};

const MOST_NAMED: usize = 3;
const OTHERS: [(&str, &str); 2] = [
    (LANGUAGE_FOLDER, LANGUAGE_ENDING),
    (KIND_FOLDER, KIND_ENDING),
];
const IN_STEPS: [(&str, &[&str]); 7] = [
    (LEVEL_FOLDER, &[LEVEL_ENDING, SCRIPT_ENDING, GRAPH_ENDING]),
    (SCRIPT_FOLDER, &[SCRIPT_ENDING]),
    (GRAPH_FOLDER, &[GRAPH_ENDING]),
    (MATERIAL_FOLDER, &[MATERIAL_ENDING]),
    (ITEM_FOLDER, &[ITEM_ENDING]),
    (METER_FOLDER, &[METER_ENDING]),
    (TABLE_FOLDER, &[TABLE_ENDING]),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Stamp {
    changed: SystemTime,
    length: u64,
}

pub(crate) fn stamp(path: &Path) -> Option<Stamp> {
    let known = fs::metadata(path).ok()?;
    Some(Stamp {
        changed: known.modified().ok()?,
        length: known.len(),
    })
}

#[derive(Clone, Debug)]
enum Version {
    Level {
        base: Option<Level>,
        theirs: Option<Level>,
    },
    Text {
        base: Option<String>,
        theirs: Option<String>,
    },
    Other,
}

#[derive(Clone, Debug)]
struct Seen {
    file: AssetPath,
    bytes: Option<Vec<u8>>,
    stamp: Option<Stamp>,
    version: Version,
}

#[derive(Clone, Debug, Default)]
pub struct Outside {
    seen: Vec<Seen>,
    clashes: Vec<Clash>,
    unreadable: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copied {
    pub file: AssetPath,
    pub now: Vec<u8>,
    pub before: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    fine: Vec<Command>,
    whole: Vec<Command>,
    levels: Vec<(AssetPath, Level)>,
    scripts: Vec<(AssetPath, String)>,
    texts: Vec<(AssetPath, String)>,
    others: Vec<(AssetPath, Vec<u8>)>,
    clashes: Vec<Clash>,
}

impl Outside {
    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }

    pub fn files(&self) -> impl Iterator<Item = &AssetPath> {
        self.seen.iter().map(|seen| &seen.file)
    }

    pub fn clashes(&self) -> &[Clash] {
        &self.clashes
    }

    pub fn unreadable(&self) -> &[String] {
        &self.unreadable
    }

    pub fn only(mut self, wanted: impl Fn(&AssetPath) -> bool) -> Outside {
        self.seen.retain(|seen| wanted(&seen.file));
        self.clashes.retain(|clash| wanted(&clash.file));
        self
    }

    pub fn deleted(&self) -> impl Iterator<Item = &AssetPath> {
        let deleted = self.seen.iter().filter(|seen| seen.bytes.is_none());
        deleted.map(|seen| &seen.file)
    }

    pub fn without_clashes(mut self) -> Outside {
        let clashes = std::mem::take(&mut self.clashes);
        self.seen
            .retain(|seen| clashes.iter().all(|clash| clash.file != seen.file));
        self
    }
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.fine.is_empty() && self.others.is_empty()
    }

    pub fn makes_a_step(&self) -> bool {
        !self.fine.is_empty()
    }

    pub fn clashes(&self) -> &[Clash] {
        &self.clashes
    }

    pub fn files(&self) -> BTreeSet<&AssetPath> {
        self.fine.iter().map(|command| &command.file).collect()
    }

    pub fn after(&self, project: &Project) -> Result<Project, String> {
        let mut after = project.clone();
        self.clone().run(&mut after, Author::Person, "After")?;
        Ok(after)
    }

    pub fn written_at_once(&self) -> impl Iterator<Item = &AssetPath> {
        self.others.iter().map(|(file, _)| file)
    }

    pub fn bytes_at_once(&self, wanted: &str) -> Option<&[u8]> {
        let mut others = self.others.iter();
        let (_, bytes) = others.find(|(file, _)| file.as_str() == wanted)?;
        Some(bytes)
    }

    fn change(&mut self, file: &AssetPath, fine: Vec<Edit>, whole: Vec<Edit>) {
        let command = |edit| Command::new(file, edit);
        self.fine.extend(fine.into_iter().map(command));
        self.whole.extend(whole.into_iter().map(command));
    }

    fn run(self, project: &mut Project, by: Author, name: &str) -> Result<bool, String> {
        let ran = project.run(by, name, self.fine).map(|step| step.is_some());
        ran.or_else(|_| project.run(by, name, self.whole).map(|step| step.is_some()))
            .map_err(|refusal| refusal.to_string())
    }
}

fn is_level(file: &AssetPath) -> bool {
    file.as_str().ends_with(LEVEL_ENDING)
}

fn is_other(file: &AssetPath) -> bool {
    let file = file.as_str();
    file == PROJECT_FILE || OTHERS.iter().any(|(folder, _)| file.starts_with(folder))
}

fn check_name(file: &AssetPath) -> bool {
    if is_other(file) || is_text_file(file) {
        true
    } else if is_level(file) {
        project::check_name(file).is_ok()
    } else {
        script::check_name(file).is_ok()
    }
}

fn read_level(kinds: &Kinds, bytes: &[u8]) -> Result<Level, String> {
    Level::read(kinds, bytes).map_err(|error| error.to_string())
}

fn read_text(bytes: &[u8]) -> Result<String, String> {
    let text = std::str::from_utf8(bytes).map(str::to_string);
    text.map_err(|_| "it is not UTF-8 text".to_string())
}

fn is_a_broken_material(file: &AssetPath, bytes: Option<&[u8]>) -> bool {
    let text = bytes.and_then(|bytes| std::str::from_utf8(bytes).ok());
    file.as_str().ends_with(MATERIAL_ENDING) && text.is_some_and(|text| members(text).is_err())
}

fn listed_names(files: &[AssetPath]) -> String {
    if files.len() > MOST_NAMED {
        return format!("{} files", files.len());
    }
    let names: Vec<&str> = files.iter().map(AssetPath::as_str).collect();
    names.join(" and ")
}

pub(crate) fn other_files(root: &Path) -> Result<Vec<AssetPath>, String> {
    let mut files = vec![plain(PROJECT_FILE)];
    for (folder, ending) in OTHERS {
        files.extend(files_in(root, folder, &[ending], &mut Vec::new())?);
    }
    Ok(files)
}

pub(crate) fn watched_files(root: &Path) -> Result<Vec<AssetPath>, String> {
    let mut files = other_files(root)?;
    for (folder, endings) in IN_STEPS {
        files.extend(files_in(root, folder, endings, &mut Vec::new())?);
    }
    files.retain(check_name);
    Ok(files)
}

impl ProjectFolder {
    pub(crate) fn remember_the_others(&mut self) {
        for file in other_files(&self.root).unwrap_or_default() {
            let bytes = place(&self.root, &file).and_then(|path| contents(&path, &file));
            if let Ok(Some(bytes)) = bytes {
                self.others.insert(file, bytes);
            }
        }
    }

    fn known(&self, file: &AssetPath) -> Option<&[u8]> {
        let level = self.saved.get(file).map(|saved| saved.bytes.as_slice());
        let script = || self.scripts.get(file).map(|saved| saved.text.as_bytes());
        let other = || self.others.get(file).map(Vec::as_slice);
        level.or_else(script).or_else(other)
    }

    fn known_files(&self) -> impl Iterator<Item = &AssetPath> {
        let saved = self.saved.keys().chain(self.scripts.keys());
        saved.chain(self.others.keys())
    }

    pub fn on_disk<'a>(
        &self,
        files: impl IntoIterator<Item = &'a AssetPath>,
    ) -> Vec<(AssetPath, Vec<u8>)> {
        let files = files.into_iter();
        files
            .filter_map(|file| Some((file.clone(), self.known(file)?.to_vec())))
            .collect()
    }

    pub fn all_on_disk(&self) -> Vec<(AssetPath, Vec<u8>)> {
        self.on_disk(self.known_files())
    }

    pub fn as_they_are(&self, project: &Project) -> Vec<(AssetPath, Vec<u8>)> {
        let levels = project.levels();
        let levels = levels.map(|(file, level)| match self.saved.get(file) {
            Some(saved) if saved.level == *level => (file.clone(), saved.bytes.clone()),
            _ => (file.clone(), level.write().into_bytes()),
        });
        let texts = all_texts(project);
        let texts = texts.map(|(file, text)| (file.clone(), text.as_bytes().to_vec()));
        let others = self.others.iter();
        let others = others.map(|(file, bytes)| (file.clone(), bytes.clone()));
        levels.chain(texts).chain(others).collect()
    }

    pub fn unsaved_work(&self, project: &Project) -> Vec<Copied> {
        let files = self.unsaved(project).into_iter();
        files
            .filter_map(|file| {
                let level = project.level(&file).map(Level::write);
                let now = level.or_else(|| text_of(project, &file).map(str::to_string))?;
                Some(Copied {
                    now: now.into_bytes(),
                    before: self.known(&file).map(<[u8]>::to_vec),
                    file,
                })
            })
            .collect()
    }

    fn candidates(&self, project: &Project) -> Result<Vec<AssetPath>, String> {
        let known: BTreeSet<&AssetPath> = self.known_files().collect();
        let mut files: Vec<AssetPath> = known.iter().map(|file| (*file).clone()).collect();
        let held = project.levels().map(|(file, _)| file);
        let held: BTreeSet<&AssetPath> = held
            .chain(all_texts(project).map(|(file, _)| file))
            .collect();
        let found = watched_files(&self.root)?;
        for file in found.into_iter().filter(|file| !known.contains(file)) {
            let others = files.iter().chain(held.iter().copied());
            let others = others.filter(|other| **other != file);
            if check_not_taken(&file, others).is_ok() {
                files.push(file);
            }
        }
        Ok(files)
    }

    fn version(
        &self,
        kinds: &Kinds,
        file: &AssetPath,
        bytes: Option<&[u8]>,
    ) -> Result<Version, String> {
        if file.as_str() == PROJECT_FILE {
            let bytes = bytes.ok_or("it is gone")?;
            ProjectFile::read(bytes).map_err(|error| error.to_string())?;
        }
        Ok(if is_other(file) {
            Version::Other
        } else if is_level(file) {
            Version::Level {
                base: self.saved.get(file).map(|saved| saved.level.clone()),
                theirs: bytes.map(|bytes| read_level(kinds, bytes)).transpose()?,
            }
        } else {
            Version::Text {
                base: self.scripts.get(file).map(|saved| saved.text.clone()),
                theirs: bytes.map(read_text).transpose()?,
            }
        })
    }

    pub fn look_outside(&mut self, project: &Project) -> Outside {
        let mut outside = Outside::default();
        let Ok(files) = self.candidates(project) else {
            return outside;
        };
        for file in files {
            let at = stamp(&self.root.join(file.as_str()));
            let is_doubted = self.doubts.contains_key(&file);
            if at.is_some() && !is_doubted && self.stamps.get(&file) == at.as_ref() {
                continue;
            }
            let bytes = place(&self.root, &file).and_then(|path| contents(&path, &file));
            let Ok(bytes) = bytes else {
                continue;
            };
            if bytes.as_deref() == self.known(&file) {
                self.doubts.remove(&file);
                if let Some(at) = at {
                    self.stamps.insert(file, at);
                }
                continue;
            }
            let version = self.version(project.kinds(), &file, bytes.as_deref());
            let may_be_half_written = version.is_err()
                || bytes.as_ref().is_none_or(Vec::is_empty)
                || is_a_broken_material(&file, bytes.as_deref());
            if may_be_half_written && self.doubts.get(&file) != Some(&bytes) {
                self.doubts.insert(file, bytes);
                continue;
            }
            match version {
                Ok(version) => outside.seen.push(Seen {
                    file,
                    bytes,
                    stamp: at,
                    version,
                }),
                Err(reason) => outside.unreadable.push(format!(
                    "{file} was changed in another program and is not read: {reason}. The editor keeps what it had"
                )),
            }
        }
        let versions = outside.seen.iter().map(|seen| (&seen.file, &seen.version));
        outside.clashes = self.plan(project, versions, Keep::Mine, true).clashes;
        outside
    }

    fn plan<'a>(
        &self,
        project: &Project,
        versions: impl Iterator<Item = (&'a AssetPath, &'a Version)>,
        keep: Keep,
        new_ones_are_no_step: bool,
    ) -> Plan {
        let mut plan = Plan::default();
        for (file, version) in versions {
            let mut joining = Joining {
                file,
                kinds: project.kinds(),
                keep,
                clashes: Vec::new(),
            };
            match version {
                Version::Other => {}
                Version::Level { base, theirs } => {
                    let mine = project.level(file);
                    let joined = joining.level([base.as_ref(), mine, theirs.as_ref()]);
                    let is_new = base.is_none() && mine.is_none();
                    match (mine, joined) {
                        (None, Some(level)) if is_new && new_ones_are_no_step => {
                            plan.levels.push((file.clone(), level));
                        }
                        (None, Some(level)) => {
                            let edits = vec![Edit::CreateFile(level)];
                            plan.change(file, edits.clone(), edits);
                        }
                        (Some(_), None) => {
                            let edits = vec![Edit::DeleteFile];
                            plan.change(file, edits.clone(), edits);
                        }
                        (Some(mine), Some(level)) if *mine != level => {
                            let fine = whole_difference(mine, &level);
                            let whole = vec![Edit::DeleteFile, Edit::CreateFile(level)];
                            plan.change(file, fine, whole);
                        }
                        _ => {}
                    }
                }
                Version::Text { base, theirs } => {
                    let mine = text_of(project, file);
                    let joined = joining.text([base.as_deref(), mine, theirs.as_deref()]);
                    let is_new = base.is_none() && mine.is_none();
                    match joined {
                        Some(text) if is_new && new_ones_are_no_step => {
                            let new = if is_text_file(file) {
                                &mut plan.texts
                            } else {
                                &mut plan.scripts
                            };
                            new.push((file.clone(), text));
                        }
                        joined if joined.as_deref() != mine => {
                            let edits = vec![whole_text(file, joined)];
                            plan.change(file, edits.clone(), edits);
                        }
                        _ => {}
                    }
                }
            }
            plan.clashes.extend(joining.clashes);
        }
        plan
    }

    pub fn makes_a_step(&self, project: &Project, outside: &Outside, keep: Keep) -> bool {
        let versions = outside.seen.iter().map(|seen| (&seen.file, &seen.version));
        self.plan(project, versions, keep, true).makes_a_step()
    }

    pub fn take_outside(
        &mut self,
        project: &mut Project,
        outside: Outside,
        keep: Keep,
    ) -> Result<Vec<AssetPath>, String> {
        if outside.is_empty() {
            return Ok(Vec::new());
        }
        let versions = outside.seen.iter().map(|seen| (&seen.file, &seen.version));
        let mut plan = self.plan(project, versions, keep, true);
        let levels = std::mem::take(&mut plan.levels);
        let scripts = std::mem::take(&mut plan.scripts);
        let texts = std::mem::take(&mut plan.texts);
        let changed: BTreeSet<&AssetPath> = plan.fine.iter().map(|it| &it.file).collect();
        let changed: Vec<AssetPath> = changed.into_iter().cloned().collect();
        if !(levels.is_empty() && scripts.is_empty() && texts.is_empty()) {
            let with_new = project.clone().with_levels(levels);
            let with_new = with_new.and_then(|project| project.with_scripts(scripts));
            let with_new = with_new.and_then(|project| project.with_texts(texts));
            *project = with_new.map_err(|refusal| refusal.to_string())?;
        }
        let name = format!("Read {} again", listed_names(&changed));
        plan.run(project, Author::Outside, &name)?;
        let files: Vec<AssetPath> = outside.files().cloned().collect();
        for seen in outside.seen {
            let file = seen.file.clone();
            self.is_known_now(seen);
            let is_here = project.level(&file).is_some() || text_of(project, &file).is_some();
            if !is_here && self.known(&file).is_none() {
                self.was_taken_away_by_another(&file);
            }
        }
        self.look_at_the_words_again(project);
        Ok(files)
    }

    fn is_known_now(&mut self, seen: Seen) {
        let Seen {
            file,
            bytes,
            stamp,
            version,
        } = seen;
        self.doubts.remove(&file);
        match stamp {
            Some(stamp) => self.stamps.insert(file.clone(), stamp),
            None => self.stamps.remove(&file),
        };
        match (version, bytes) {
            (
                Version::Level {
                    theirs: Some(level),
                    ..
                },
                Some(bytes),
            ) => {
                let origin = Origin::default();
                let saved = Saved {
                    bytes,
                    level,
                    origin,
                };
                self.saved.insert(file, saved);
            }
            (
                Version::Text {
                    theirs: Some(text), ..
                },
                _,
            ) => {
                let origin = Origin::default();
                self.scripts.insert(file, SavedScript { text, origin });
            }
            (Version::Other, bytes) => self.other_is_now(file, bytes),
            (Version::Level { .. } | Version::Text { .. }, _) => {
                self.forget(&file);
            }
        }
    }

    fn other_is_now(&mut self, file: AssetPath, bytes: Option<Vec<u8>>) {
        if file.as_str().starts_with(KIND_FOLDER) {
            self.warn_from_now_on(format!(
                "{file} was changed: open the project again to use it"
            ));
        }
        let about = bytes
            .as_deref()
            .filter(|_| file.as_str() == PROJECT_FILE)
            .and_then(|bytes| ProjectFile::read(bytes).ok());
        if let Some(about) = about {
            self.about = about;
        }
        match bytes {
            Some(bytes) => self.others.insert(file, bytes),
            None => self.others.remove(&file),
        };
    }

    pub fn plan_to_bring_back(
        &self,
        project: &Project,
        copies: &[Copied],
        keep: Keep,
    ) -> Result<Plan, String> {
        let mut versions = Vec::new();
        let mut others = Vec::new();
        for copy in copies {
            let file = &copy.file;
            let failed = |reason: String| format!("the backup of {file} cannot be read: {reason}");
            let version = self.version(project.kinds(), file, Some(&copy.now));
            let version = match version.map_err(failed)? {
                Version::Level { theirs, .. } => {
                    let base = copy.before.as_deref();
                    let base = base.map(|bytes| read_level(project.kinds(), bytes));
                    let base = base.transpose().map_err(failed)?;
                    Version::Level { base, theirs }
                }
                Version::Text { theirs, .. } => {
                    let base = copy.before.as_deref().map(read_text);
                    let base = base.transpose().map_err(failed)?;
                    Version::Text { base, theirs }
                }
                Version::Other => {
                    if self.others.get(file) != Some(&copy.now) {
                        others.push((file.clone(), copy.now.clone()));
                    }
                    continue;
                }
            };
            versions.push((file, version));
        }
        let versions = versions.iter().map(|(file, version)| (*file, version));
        let mut plan = self.plan(project, versions, keep, false);
        plan.others = others;
        Ok(plan)
    }

    pub fn bring_back(
        &mut self,
        project: &mut Project,
        plan: Plan,
        name: &str,
    ) -> Result<bool, String> {
        self.bring_back_by(project, plan, (Author::Person, name))
    }

    pub fn bring_back_by(
        &mut self,
        project: &mut Project,
        mut plan: Plan,
        (by, name): (Author, &str),
    ) -> Result<bool, String> {
        let others = std::mem::take(&mut plan.others);
        let mut paths = Vec::with_capacity(others.len());
        for (file, _) in &others {
            let path = place(&self.root, file)?;
            if contents(&path, file)?.as_deref() != self.known(file) {
                return Err(format!(
                    "nothing is brought back: another program just changed {file}"
                ));
            }
            paths.push(path);
        }
        let ran = plan.run(project, by, name)?;
        let mut done = Vec::new();
        if ran {
            done.push(format!("the step {name:?}, which Undo takes back"));
        }
        for ((file, bytes), path) in others.into_iter().zip(paths) {
            if let Err(error) = write_whole(&path, &bytes) {
                self.look_at_the_words_again(project);
                let mut why = format!("{file} cannot be written: {error}");
                if !done.is_empty() {
                    why = format!("{why}; already done: {}", done.join(", "));
                }
                return Err(why);
            }
            done.push(file.to_string());
            if let Some(stamp) = stamp(&path) {
                self.stamps.insert(file.clone(), stamp);
            }
            self.other_is_now(file, Some(bytes));
        }
        self.look_at_the_words_again(project);
        Ok(!done.is_empty())
    }
}
