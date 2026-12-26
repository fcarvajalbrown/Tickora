use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use tickora_assets::set::Kept;
use tickora_assets::{
    AssetPath, AssetSet, AssetSource, Embedded, Folder, Texts, Worn, material_name,
};
use tickora_project::folder::ASSET_FOLDER;
use tickora_project::{Project, ProjectFolder};
use tickora_render::MaterialFile;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AssetFile {
    pub path: PathBuf,
    pub bytes: u64,
    pub changed: Option<SystemTime>,
}

#[derive(Default)]
pub struct ProjectAssets {
    files: Vec<AssetFile>,
    set: AssetSet,
    problem: Option<String>,
    texts: Texts,
    materials: BTreeMap<String, MaterialFile>,
    kept: Kept,
    has_looked: bool,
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

impl ProjectAssets {
    pub fn refresh(&mut self, root: &Path) -> bool {
        let folder = root.join(ASSET_FOLDER);
        let mut files = Vec::new();
        list_files(&folder, &mut files);
        files.sort();
        self.has_looked = true;
        if files == self.files {
            return false;
        }
        let before = std::mem::replace(&mut self.files, files);
        let changed = |one: &[AssetFile], other: &[AssetFile]| -> Vec<PathBuf> {
            one.iter()
                .filter(|file| other.binary_search(file).is_err())
                .map(|file| file.path.clone())
                .collect()
        };
        let mut paths = changed(&self.files, &before);
        paths.extend(changed(&before, &self.files));
        let is_material = |path: &PathBuf| {
            in_assets(&folder, path).is_some_and(|file| material_name(&file).is_some())
        };
        if !before.is_empty() && paths.iter().all(is_material) {
            let is_worn = |path: &PathBuf| {
                let worn = in_assets(&folder, path).and_then(|file| self.texts.get(&file));
                worn.and_then(Option::as_ref) == fs::read_to_string(path).ok().as_ref()
            };
            if paths.iter().all(is_worn) {
                return false;
            }
        } else {
            self.kept = Kept::default();
        }
        self.read(root);
        true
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
        if !changed.iter().all(|file| self.wear_numbers(file)) {
            self.read(root);
        }
        true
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
        if !self
            .set
            .change_numbers(name, before, &after, &self.materials)
        {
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

    fn read(&mut self, root: &Path) {
        self.read_materials();
        let folder = root.join(ASSET_FOLDER);
        let has_texts = self.texts.values().any(Option::is_some);
        let read = match (folder.exists(), self.files.is_empty()) {
            (false, _) if has_texts => {
                let nothing = Embedded {
                    label: ASSET_FOLDER,
                    files: &[],
                };
                Ok(read_with(&nothing, &self.texts, &mut self.kept))
            }
            (true, false) => read_inside(root, &folder, &self.texts, &mut self.kept),
            (true, true) if has_texts => {
                read_inside(root, &folder, &self.texts, &mut self.kept)
            }
            _ => Ok(AssetSet::default()),
        };
        (self.set, self.problem) = match read {
            Ok(set) => (set, None),
            Err(problem) => (AssetSet::default(), Some(problem)),
        };
    }

    pub fn files(&self) -> &[AssetFile] {
        &self.files
    }

    pub fn set(&self) -> &AssetSet {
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
