use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub fn beside(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".tmp");
    PathBuf::from(name)
}

pub fn write_beside(path: &Path, bytes: &[u8]) -> Result<(), String> {
    replace(path, bytes, File::sync_all)
}

pub fn write_beside_without_waiting(path: &Path, bytes: &[u8]) -> Result<(), String> {
    replace(path, bytes, |_| Ok(()))
}

fn replace(path: &Path, bytes: &[u8], settle: fn(&File) -> io::Result<()>) -> Result<(), String> {
    let error = |error: io::Error| format!("cannot write {}: {error}", path.display());
    let folder = path.parent().filter(|it| !it.as_os_str().is_empty());
    folder.map_or(Ok(()), fs::create_dir_all).map_err(error)?;
    let beside = beside(path);
    let written = File::create(&beside)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            settle(&file)
        })
        .and_then(|()| fs::rename(&beside, path));
    written.map_err(error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("tickora-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn a_second_save_replaces_the_first_and_leaves_nothing_beside_it() {
        let folder = folder("two-saves");
        let path = folder.join("deep").join("one.tksave");
        write_beside(&path, b"old").unwrap();
        write_beside(&path, b"new").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert!(!beside(&path).exists());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_save_that_cannot_be_written_leaves_the_old_one_whole() {
        let folder = folder("no-room");
        let path = folder.join("one.tksave");
        write_beside(&path, b"old").unwrap();
        fs::create_dir(beside(&path)).unwrap();
        let error = write_beside(&path, b"new").unwrap_err();
        assert!(error.contains("one.tksave"), "{error}");
        assert_eq!(fs::read(&path).unwrap(), b"old");
        fs::remove_dir_all(&folder).unwrap();
    }
}
