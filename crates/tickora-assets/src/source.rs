use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::error::{AssetError, Problem};
use crate::path::AssetPath;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub files: Vec<AssetPath>,
    pub unusable: Vec<AssetError>,
}

pub(crate) fn is_below(file: &AssetPath, folder: &str) -> bool {
    let rest = file.as_str().strip_prefix(folder);
    rest.is_some_and(|rest| rest.starts_with('/'))
}

pub trait AssetSource {
    fn label(&self) -> String;

    fn read(&self, file: &AssetPath) -> Result<Cow<'_, [u8]>, AssetError>;

    fn list(&self, folder: &str) -> Result<Vec<AssetPath>, AssetError>;

    fn find(&self, folder: &str) -> Found;
}

#[derive(Clone, Copy, Debug)]
pub struct Embedded {
    pub label: &'static str,
    pub files: &'static [(&'static str, &'static [u8])],
}

impl AssetSource for Embedded {
    fn label(&self) -> String {
        self.label.to_string()
    }

    fn read(&self, file: &AssetPath) -> Result<Cow<'_, [u8]>, AssetError> {
        self.files
            .iter()
            .find(|(path, _)| *path == file.as_str())
            .map(|(_, bytes)| Cow::Borrowed(*bytes))
            .ok_or_else(|| AssetError::new(file, Problem::Missing, "does not exist"))
    }

    fn list(&self, folder: &str) -> Result<Vec<AssetPath>, AssetError> {
        let mut files = Vec::new();
        for (path, _) in self.files {
            let path =
                AssetPath::new(path).map_err(|e| AssetError::new(path, Problem::BadPath, e))?;
            if path.folder() == folder {
                files.push(path);
            }
        }
        files.sort();
        Ok(files)
    }

    fn find(&self, folder: &str) -> Found {
        let paths = self.files.iter().map(|(path, _)| path);
        let mut files: Vec<AssetPath> =
            paths.filter_map(|path| AssetPath::new(path).ok()).collect();
        files.retain(|file| is_below(file, folder));
        files.sort();
        Found {
            files,
            unusable: Vec::new(),
        }
    }
}

pub struct KeptWhenDeleted<'a> {
    pub on_disk: &'a dyn AssetSource,
    pub deleted: &'a BTreeSet<AssetPath>,
}

impl KeptWhenDeleted<'_> {
    fn with_deleted(
        &self,
        mut files: Vec<AssetPath>,
        wanted: impl Fn(&AssetPath) -> bool,
    ) -> Vec<AssetPath> {
        let deleted = self.deleted.iter().filter(|file| wanted(file));
        files.extend(deleted.cloned());
        files.sort();
        files.dedup();
        files
    }
}

impl AssetSource for KeptWhenDeleted<'_> {
    fn label(&self) -> String {
        self.on_disk.label()
    }

    fn read(&self, file: &AssetPath) -> Result<Cow<'_, [u8]>, AssetError> {
        if self.deleted.contains(file) {
            return Err(AssetError::new(file, Problem::Unreadable, "was deleted"));
        }
        self.on_disk.read(file)
    }

    fn list(&self, folder: &str) -> Result<Vec<AssetPath>, AssetError> {
        let files = self.on_disk.list(folder)?;
        Ok(self.with_deleted(files, |file| file.folder() == folder))
    }

    fn find(&self, folder: &str) -> Found {
        let Found { files, unusable } = self.on_disk.find(folder);
        Found {
            files: self.with_deleted(files, |file| is_below(file, folder)),
            unusable,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Folder {
    label: String,
    root: PathBuf,
}

impl Folder {
    pub fn open(path: impl AsRef<Path>) -> Result<Folder, AssetError> {
        let path = path.as_ref();
        let label = path.display().to_string();
        let root = fs::canonicalize(path).map_err(|e| io_error(&label, &e))?;
        if !root.is_dir() {
            return Err(AssetError::malformed(&label, "is not a folder"));
        }
        Ok(Folder { label, root })
    }

    fn resolve(&self, file: &AssetPath) -> Result<PathBuf, AssetError> {
        let real =
            fs::canonicalize(self.root.join(file.as_str())).map_err(|e| io_error(file, &e))?;
        let inside = real.strip_prefix(&self.root).ok();
        if inside.is_some_and(|inside| spelled(inside, file)) {
            return Ok(real);
        }
        let reason = match inside {
            Some(inside) => format!("is really {}", inside.display()),
            None => "is a link that leaves the asset folder".to_string(),
        };
        Err(AssetError::new(file, Problem::BadPath, reason))
    }
}

fn spelled(inside: &Path, file: &AssetPath) -> bool {
    inside
        .iter()
        .map(|part| part.to_str())
        .eq(file.as_str().split('/').map(Some))
}

fn io_error(file: impl std::fmt::Display, error: &std::io::Error) -> AssetError {
    match error.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory => {
            AssetError::new(file, Problem::Missing, "does not exist")
        }
        _ => AssetError::new(
            file,
            Problem::Unreadable,
            format!("cannot be read: {error}"),
        ),
    }
}

impl AssetSource for Folder {
    fn label(&self) -> String {
        self.label.clone()
    }

    fn read(&self, file: &AssetPath) -> Result<Cow<'_, [u8]>, AssetError> {
        let real = self.resolve(file)?;
        if !real.is_file() {
            return Err(AssetError::malformed(file, "is not a file"));
        }
        fs::read(real)
            .map(Cow::Owned)
            .map_err(|e| io_error(file, &e))
    }

    fn list(&self, folder: &str) -> Result<Vec<AssetPath>, AssetError> {
        let entries = match fs::read_dir(self.root.join(folder)) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io_error(folder, &e)),
        };
        let mut files = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| io_error(folder, &e))?;
            if !entry.path().is_file() {
                continue;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let text = match folder {
                "" => name.into_owned(),
                _ => format!("{folder}/{name}"),
            };
            files.push(
                AssetPath::new(&text).map_err(|e| AssetError::new(&text, Problem::BadPath, e))?,
            );
        }
        files.sort();
        Ok(files)
    }

    fn find(&self, folder: &str) -> Found {
        let mut found = Found::default();
        let mut folders = vec![folder.to_string()];
        while let Some(folder) = folders.pop() {
            let entries = match fs::read_dir(self.root.join(&folder)) {
                Ok(entries) => entries,
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => {
                    found.unusable.push(io_error(&folder, &e));
                    continue;
                }
            };
            for entry in entries.flatten() {
                let text = format!("{folder}/{}", entry.file_name().to_string_lossy());
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    folders.push(text);
                    continue;
                }
                match AssetPath::new(&text) {
                    Ok(path) => found.files.push(path),
                    Err(e) => found
                        .unusable
                        .push(AssetError::new(&text, Problem::BadPath, e)),
                }
            }
        }
        found.files.sort();
        found.unusable.sort_by(|a, b| a.file.cmp(&b.file));
        found
    }
}
