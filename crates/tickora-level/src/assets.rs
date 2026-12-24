use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use tickora_assets::AssetSet;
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
    AssetSet::from_folder(folder)
        .map(AssetSet::with_normal_maps)
        .map_err(|error| error.to_string())
}

impl ProjectAssets {
    pub fn refresh(&mut self, root: &Path) {
        let folder = root.join(ASSET_FOLDER);
        let mut files = Vec::new();
        list_files(&folder, &mut files);
        files.sort();
        if files == self.files {
            return;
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
}
