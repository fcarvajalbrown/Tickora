use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use tickora_assets::{AssetSet, Folder};
use tickora_project::folder::ASSET_FOLDER;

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

fn read_inside(root: &Path, folder: &Path) -> Result<AssetSet, String> {
    let real = |path: &Path| path.canonicalize().map_err(|error| error.to_string());
    if !real(folder)?.starts_with(real(root)?) {
        return Err(format!(
            "{ASSET_FOLDER} is a link that leaves the project folder"
        ));
    }
    let source = Folder::open(folder).map_err(|error| error.to_string())?;
    Ok(AssetSet::load_what_works(&source).with_normal_maps())
}

impl ProjectAssets {
    pub fn refresh(&mut self, root: &Path) -> bool {
        let folder = root.join(ASSET_FOLDER);
        let mut files = Vec::new();
        list_files(&folder, &mut files);
        files.sort();
        if files == self.files {
            return false;
        }
        let read = if files.is_empty() {
            Ok(AssetSet::default())
        } else {
            read_inside(root, &folder)
        };
        let (set, problem) = match read {
            Ok(set) => (set, None),
            Err(problem) => (AssetSet::default(), Some(problem)),
        };
        *self = ProjectAssets {
            files,
            set,
            problem,
        };
        true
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
