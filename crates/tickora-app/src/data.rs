use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub const WORK: &str = "work";
const ENGINE: &str = if cfg!(windows) { "Tickora" } else { "tickora" };

pub fn folder(game: &str) -> PathBuf {
    if cfg!(debug_assertions) {
        return PathBuf::from(WORK);
    }
    user_folder(game, |name| std::env::var_os(name)).unwrap_or_else(|| PathBuf::from(WORK))
}

fn user_folder(game: &str, variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let absolute = |name: &str| {
        variable(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let root = if cfg!(windows) {
        absolute("LOCALAPPDATA")
    } else {
        absolute("XDG_DATA_HOME").or_else(|| Some(absolute("HOME")?.join(".local/share")))
    };
    Some(root?.join(ENGINE).join(game))
}

pub fn existing(folder: &Path, file: impl AsRef<Path>) -> PathBuf {
    newer_or_older(folder, Path::new(WORK), file.as_ref())
}

fn newer_or_older(folder: &Path, old: &Path, file: &Path) -> PathBuf {
    let (wanted, old) = (folder.join(file), old.join(file));
    if !wanted.exists() && old.exists() {
        old
    } else {
        wanted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set<'a>(pairs: &'a [(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        |name| {
            pairs
                .iter()
                .find(|(known, _)| *known == name)
                .map(|(_, value)| value.into())
        }
    }

    #[test]
    #[cfg(windows)]
    fn windows_keeps_a_game_in_the_local_application_data() {
        let folder = user_folder("well", set(&[("LOCALAPPDATA", r"C:\Users\ana\AppData")]));
        let wanted = Path::new(r"C:\Users\ana\AppData\Tickora\well");
        assert_eq!(folder.as_deref(), Some(wanted));
        assert_eq!(user_folder("well", set(&[("LOCALAPPDATA", "")])), None);
    }

    #[test]
    #[cfg(not(windows))]
    fn linux_follows_the_data_home_and_ignores_a_relative_one() {
        let home = ("HOME", "/home/ana");
        for (data, wanted) in [
            ("/data", "/data/tickora/well"),
            ("data", "/home/ana/.local/share/tickora/well"),
            ("", "/home/ana/.local/share/tickora/well"),
        ] {
            let folder = user_folder("well", set(&[home, ("XDG_DATA_HOME", data)]));
            assert_eq!(folder.as_deref(), Some(Path::new(wanted)));
        }
        assert_eq!(user_folder("well", set(&[])), None);
    }

    #[test]
    fn an_old_file_is_found_until_there_is_a_new_one() {
        let scratch = std::env::temp_dir().join(format!("tickora-app-data-{}", std::process::id()));
        let (new, old) = (scratch.join("new"), scratch.join("old"));
        let file = Path::new("settings.txt");
        let found = || newer_or_older(&new, &old, file);
        assert_eq!(found(), new.join(file));
        for (folder, wanted) in [(&old, &old), (&new, &new)] {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join(file), "").unwrap();
            assert_eq!(found(), wanted.join(file));
        }
        std::fs::remove_dir_all(&scratch).unwrap();
    }
}
