use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, SystemTime};

use tickora_assets::set::Kept;
use tickora_assets::{
    AssetPath, AssetSet, AssetSource, Embedded, Folder, Texts, Worn, material_name,
};
use tickora_project::folder::ASSET_FOLDER;
use tickora_project::{Project, ProjectFolder};
use tickora_render::texture::Content;
use tickora_render::{Image, MaterialFile};

const MOST_RESTLESS_LOOKS: u32 = 8;
const BETWEEN_LOOKS: Duration = Duration::from_millis(500);
const WHILE_RESTLESS: Duration = Duration::from_millis(100);
const ANSWERS_WITHIN: Duration = Duration::from_millis(20);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AssetFile {
    pub path: PathBuf,
    pub bytes: u64,
    pub changed: Option<SystemTime>,
}

pub type MakesReady = Arc<dyn Fn(&[(Arc<Image>, Content)]) + Send + Sync>;

pub type Wakes = Box<dyn FnOnce() + Send>;

struct AtWork {
    answer: Receiver<Looked>,
    is_wanted: Arc<AtomicBool>,
    is_awaited: Arc<AtomicBool>,
}

impl AtWork {
    fn hurry(&self) {
        self.is_wanted.store(true, Ordering::Relaxed);
    }

    fn await_it(&self) {
        self.is_awaited.store(true, Ordering::Relaxed);
        self.hurry();
    }
}

impl Drop for AtWork {
    fn drop(&mut self) {
        self.await_it();
    }
}

fn may_go_on_after(time: Duration, is_wanted: &AtomicBool) -> bool {
    let mut left = time;
    while !left.is_zero() && !is_wanted.load(Ordering::Relaxed) {
        let nap = left.min(ANSWERS_WITHIN);
        thread::sleep(nap);
        left -= nap;
    }
    !is_wanted.load(Ordering::Relaxed)
}

#[derive(Default)]
pub struct ProjectAssets {
    files: Vec<AssetFile>,
    set: Arc<AssetSet>,
    problem: Option<String>,
    texts: Texts,
    materials: BTreeMap<String, MaterialFile>,
    kept: Kept,
    has_looked: bool,
    makes_ready: Option<MakesReady>,
    at_work: Option<AtWork>,
    restless: Option<Restless>,
    waits_for_a_read: bool,
    has_a_background: bool,
    others_changed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News {
    pub files: Vec<AssetPath>,
    pub broken: Vec<String>,
}

struct Restless {
    files: Vec<AssetFile>,
    looks: u32,
}

struct Job {
    root: PathBuf,
    before: Vec<AssetFile>,
    settles: Settles,
    must_read: bool,
    texts: Texts,
    kept: Kept,
    set: Arc<AssetSet>,
    makes_ready: Option<MakesReady>,
}

enum Settles {
    AtOnce,
    Since(Option<Restless>),
}

struct Looked {
    must_read: bool,
    texts: Texts,
    kept: Kept,
    found: Found,
}

enum Found {
    Nothing(Vec<AssetFile>),
    Restless(Restless),
    New(Box<Read>),
}

struct Read {
    files: Vec<AssetFile>,
    changed: Vec<AssetPath>,
    set: AssetSet,
    problem: Option<String>,
}

fn list_files(folder: &Path, files: &mut Vec<AssetFile>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(about) = entry.metadata() else {
            continue;
        };
        if about.is_dir() {
            list_files(&entry.path(), files);
        } else {
            files.push(AssetFile {
                path: entry.path(),
                bytes: about.len(),
                changed: about.modified().ok(),
            });
        }
    }
}

fn read_inside(
    root: &Path,
    folder: &Path,
    texts: &Texts,
    kept: &mut Kept,
) -> Result<AssetSet, String> {
    let real = |path: &Path| path.canonicalize().map_err(|error| error.to_string());
    if !real(folder)?.starts_with(real(root)?) {
        return Err(format!(
            "{ASSET_FOLDER} is a link that leaves the project folder"
        ));
    }
    let on_disk = Folder::open(folder).map_err(|error| error.to_string())?;
    Ok(read_with(&on_disk, texts, kept))
}

fn read_with(on_disk: &dyn AssetSource, texts: &Texts, kept: &mut Kept) -> AssetSet {
    let source = Worn { on_disk, texts };
    AssetSet::load_again(&source, kept).with_normal_maps()
}

fn in_assets(folder: &Path, file: &Path) -> Option<AssetPath> {
    let parts: Option<Vec<&str>> = file
        .strip_prefix(folder)
        .ok()?
        .iter()
        .map(|part| part.to_str())
        .collect();
    AssetPath::new(&parts?.join("/")).ok()
}

pub fn material_texts(folder: &ProjectFolder, project: &Project) -> Texts {
    let inside = |file: &AssetPath| {
        let inside = file.as_str().strip_prefix(ASSET_FOLDER)?;
        AssetPath::new(inside.strip_prefix('/')?).ok()
    };
    let gone = folder.texts_gone(project);
    let gone = gone.iter().filter_map(|file| Some((inside(file)?, None)));
    let there = project
        .texts()
        .filter_map(|(file, text)| Some((inside(file)?, Some(text.to_string()))));
    gone.chain(there).collect()
}

fn between(before: &[AssetFile], now: &[AssetFile]) -> BTreeSet<PathBuf> {
    let missing = |one: &[AssetFile], other: &[AssetFile]| -> Vec<PathBuf> {
        one.iter()
            .filter(|file| other.binary_search(file).is_err())
            .map(|file| file.path.clone())
            .collect()
    };
    let changed = missing(now, before).into_iter();
    changed.chain(missing(before, now)).collect()
}

impl Job {
    fn work_until(mut self, is_wanted: &AtomicBool) -> Looked {
        loop {
            let (root, set) = (self.root.clone(), self.set.clone());
            let (before, makes_ready) = (self.before.clone(), self.makes_ready.clone());
            let looked = self.work();
            let (nap, seen) = match looked.found {
                Found::Nothing(ref files) if *files == before => (BETWEEN_LOOKS, None),
                Found::Restless(restless) => (WHILE_RESTLESS, Some(restless)),
                _ => return looked,
            };
            if !may_go_on_after(nap, is_wanted) {
                return Looked {
                    found: seen.map_or(Found::Nothing(before), Found::Restless),
                    must_read: looked.must_read,
                    texts: looked.texts,
                    kept: looked.kept,
                };
            }
            self = Job {
                root,
                before,
                settles: Settles::Since(seen),
                must_read: looked.must_read,
                texts: looked.texts,
                kept: looked.kept,
                set,
                makes_ready,
            };
        }
    }

    fn work(mut self) -> Looked {
        let folder = self.root.join(ASSET_FOLDER);
        let mut files = Vec::new();
        list_files(&folder, &mut files);
        files.sort();
        let changed = between(&self.before, &files);
        let changed: Vec<AssetPath> = changed
            .iter()
            .filter_map(|path| in_assets(&folder, path))
            .filter(|file| !self.texts.contains_key(file))
            .collect();
        if changed.is_empty() && !self.must_read {
            return self.found(Found::Nothing(files));
        }
        if let Settles::Since(seen) = &self.settles
            && !changed.is_empty()
        {
            let looks = seen.as_ref().map_or(0, |seen| seen.looks);
            let is_still = seen.as_ref().is_some_and(|seen| seen.files == files);
            if !is_still && looks < MOST_RESTLESS_LOOKS {
                let looks = looks + 1;
                return self.found(Found::Restless(Restless { files, looks }));
            }
        }
        for file in &changed {
            if folder.join(file.as_str()).is_file() {
                self.kept.has_changed(file);
            } else {
                self.kept.is_gone(file);
            }
        }
        let (set, problem) = self.read(&folder, files.is_empty());
        let set = set.sharing_with(&self.set);
        if let Some(makes_ready) = &self.makes_ready {
            makes_ready(&set.pictures_not_in(&self.set));
        }
        self.found(Found::New(Box::new(Read {
            files,
            changed,
            set,
            problem,
        })))
    }

    fn found(self, found: Found) -> Looked {
        Looked {
            must_read: self.must_read,
            texts: self.texts,
            kept: self.kept,
            found,
        }
    }

    fn read(&mut self, folder: &Path, is_empty: bool) -> (AssetSet, Option<String>) {
        let has_texts = self.texts.values().any(Option::is_some);
        let read = match folder.exists() {
            false if has_texts => {
                let nothing = Embedded {
                    label: ASSET_FOLDER,
                    files: &[],
                };
                Ok(read_with(&nothing, &self.texts, &mut self.kept))
            }
            true if has_texts || !is_empty => {
                read_inside(&self.root, folder, &self.texts, &mut self.kept)
            }
            _ => Ok(AssetSet::default()),
        };
        match read {
            Ok(set) => (set, None),
            Err(problem) => (AssetSet::default(), Some(problem)),
        }
    }
}

impl ProjectAssets {
    pub fn read_in_the_background(&mut self, makes_ready: Option<MakesReady>) {
        self.makes_ready = makes_ready;
        self.has_a_background = true;
    }

    fn job(&mut self, root: &Path, settles: Settles) -> Job {
        Job {
            root: root.to_path_buf(),
            before: self.files.clone(),
            settles,
            must_read: std::mem::take(&mut self.waits_for_a_read) || !self.has_looked,
            texts: self.texts.clone(),
            kept: std::mem::take(&mut self.kept),
            set: self.set.clone(),
            makes_ready: self.makes_ready.clone(),
        }
    }

    pub fn refresh(&mut self, root: &Path) -> bool {
        let came = self.finish(root).is_some();
        let looked = self.job(root, Settles::AtOnce).work();
        self.take(root, looked).is_some() || came
    }

    pub fn look(&mut self, root: &Path, wakes: Wakes) -> Option<News> {
        if self.at_work.is_some() {
            return self.news(root);
        }
        crate::decals::let_go();
        let settles = Settles::Since(self.restless.take());
        let job = self.job(root, settles);
        let (tells, answer) = mpsc::channel();
        let is_wanted = Arc::new(AtomicBool::new(false));
        let is_awaited = Arc::new(AtomicBool::new(false));
        self.at_work = Some(AtWork {
            answer,
            is_wanted: is_wanted.clone(),
            is_awaited: is_awaited.clone(),
        });
        thread::spawn(move || {
            let looked = job.work_until(&is_wanted);
            if tells.send(looked).is_ok() && !is_awaited.load(Ordering::Relaxed) {
                wakes();
            }
        });
        None
    }

    pub fn news(&mut self, root: &Path) -> Option<News> {
        match self.at_work.as_ref()?.answer.try_recv() {
            Ok(looked) => {
                self.at_work = None;
                self.take(root, looked)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.at_work = None;
                self.waits_for_a_read = true;
                None
            }
        }
    }

    pub fn finish(&mut self, root: &Path) -> Option<News> {
        let at_work = self.at_work.take()?;
        at_work.await_it();
        match at_work.answer.recv() {
            Ok(looked) => self.take(root, looked),
            Err(_) => {
                self.waits_for_a_read = true;
                None
            }
        }
    }

    pub fn has_a_background(&self) -> bool {
        self.has_a_background
    }

    pub fn others_changed(&mut self) -> bool {
        std::mem::take(&mut self.others_changed)
    }

    pub fn is_at_work(&self) -> bool {
        self.at_work.is_some()
    }

    pub fn is_unsettled(&self) -> bool {
        self.at_work.is_some() || self.restless.is_some() || self.waits_for_a_read
    }

    fn take(&mut self, root: &Path, looked: Looked) -> Option<News> {
        self.kept = looked.kept;
        let is_first = !std::mem::replace(&mut self.has_looked, true);
        let read = match looked.found {
            Found::Nothing(files) => {
                self.others_changed |= files != self.files;
                self.files = files;
                return None;
            }
            Found::Restless(restless) => {
                self.has_looked = !is_first;
                self.waits_for_a_read |= looked.must_read && !is_first;
                self.restless = Some(restless);
                return None;
            }
            Found::New(read) => read,
        };
        let told: BTreeSet<String> = self.warnings().collect();
        self.files = read.files;
        self.problem = read.problem;
        self.set = Arc::new(read.set);
        let wanted = std::mem::replace(&mut self.texts, looked.texts);
        self.read_materials();
        self.wear(root, wanted);
        let broken = self.warnings().filter(|it| !told.contains(it)).collect();
        let is_news = !is_first || !self.files.is_empty();
        is_news.then_some(News {
            files: read.changed,
            broken,
        })
    }

    pub fn wear(&mut self, root: &Path, texts: Texts) -> bool {
        if texts == self.texts {
            return false;
        }
        let before = std::mem::replace(&mut self.texts, texts);
        if !self.has_looked {
            self.read_materials();
            return false;
        }
        let changed = before.keys().chain(self.texts.keys());
        let changed = changed.filter(|file| before.get(*file) != self.texts.get(*file));
        let changed: Vec<AssetPath> = changed.cloned().collect();
        if changed.iter().all(|file| self.wear_numbers(file)) {
            return true;
        }
        self.waits_for_a_read = true;
        if let Some(at_work) = &self.at_work {
            at_work.hurry();
        }
        !self.has_a_background && self.refresh(root)
    }

    fn wear_numbers(&mut self, file: &AssetPath) -> bool {
        let text = self.texts.get(file).and_then(Option::as_ref);
        let (Some(name), Some(text)) = (material_name(file), text) else {
            return false;
        };
        let (Some(before), Ok(after)) = (self.materials.get(name), MaterialFile::parse(text))
        else {
            return false;
        };
        if !Arc::make_mut(&mut self.set).change_numbers(name, before, &after, &self.materials) {
            return false;
        }
        self.materials.insert(name.to_string(), after);
        true
    }

    fn read_materials(&mut self) {
        let read = self.texts.iter().filter_map(|(file, text)| {
            let read = MaterialFile::parse(text.as_ref()?).ok()?;
            Some((material_name(file)?.to_string(), read))
        });
        self.materials = read.collect();
    }

    pub fn files(&self) -> &[AssetFile] {
        &self.files
    }

    pub fn set(&self) -> &Arc<AssetSet> {
        &self.set
    }

    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub fn warnings(&self) -> impl Iterator<Item = String> {
        let problem = self.problem.iter().cloned();
        problem.chain(self.set.warnings())
    }
}
