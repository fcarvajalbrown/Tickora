use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

pub const WORK: &str = "work";
const ENGINE: &str = if cfg!(windows) { "Tickora" } else { "tickora" };
const NOT_IN_A_FOLDER_NAME: &str = "<>:\"/\\|?*";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home {
    pub folder: PathBuf,
    pub news: Option<String>,
}

pub fn folder(app: &str) -> PathBuf {
    if cfg!(debug_assertions) {
        return PathBuf::from(WORK);
    }
    user_folder(app, |name| std::env::var_os(name)).unwrap_or_else(|| PathBuf::from(WORK))
}

pub fn home(game: &str, shown: &str) -> Home {
    let roof = if cfg!(debug_assertions) {
        None
    } else {
        user_root(|name| std::env::var_os(name))
    };
    roof.map_or_else(
        || Home {
            folder: PathBuf::from(WORK),
            news: None,
        },
        |root| home_below(&root, game, shown),
    )
}

fn home_below(root: &Path, game: &str, shown: &str) -> Home {
    let old = root.join(ENGINE).join(game);
    moved_in(root.join(folder_name(game, shown)), old)
}

fn folder_name(game: &str, shown: &str) -> String {
    let allowed = |c: &char| !c.is_control() && !NOT_IN_A_FOLDER_NAME.contains(*c);
    let kept: String = shown.chars().filter(allowed).collect();
    let kept = kept.trim_end_matches(['.', ' ']).trim_start();
    let named = if kept.is_empty() { game } else { kept };
    named.to_string()
}

fn moved_in(new: PathBuf, old: PathBuf) -> Home {
    if new.exists() || !old.is_dir() {
        return Home {
            folder: new,
            news: None,
        };
    }
    let mut half = new.clone().into_os_string();
    half.push(format!(".{}.part", std::process::id()));
    let half = PathBuf::from(half);
    let _ = fs::remove_dir_all(&half);
    let copied = copy_all(&old, &half).and_then(|()| fs::rename(&half, &new));
    let Err(error) = copied else {
        let news = format!(
            "settings and saves were copied from {} to {}; the old folder stays as it was",
            old.display(),
            new.display()
        );
        return Home {
            folder: new,
            news: Some(news),
        };
    };
    let _ = fs::remove_dir_all(&half);
    if new.exists() {
        return Home {
            folder: new,
            news: None,
        };
    }
    let news = format!(
        "settings and saves stay in {}: they cannot be copied to {}: {error}",
        old.display(),
        new.display()
    );
    Home {
        folder: old,
        news: Some(news),
    }
}

fn copy_all(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let source = entry?.path();
        let copy = to.join(source.file_name().unwrap_or_default());
        if source.is_dir() {
            copy_all(&source, &copy)?;
        } else {
            copy_with_its_time(&source, &copy)?;
        }
    }
    Ok(())
}

fn copy_with_its_time(source: &Path, copy: &Path) -> io::Result<()> {
    let written = fs::metadata(source)?.modified()?;
    io::copy(&mut File::open(source)?, &mut File::create(copy)?)?;
    File::options()
        .write(true)
        .open(copy)?
        .set_modified(written)
}

fn user_folder(app: &str, variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    Some(user_root(variable)?.join(ENGINE).join(app))
}

fn user_root(variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let absolute = |name: &str| {
        variable(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    if cfg!(windows) {
        absolute("LOCALAPPDATA")
    } else {
        absolute("XDG_DATA_HOME").or_else(|| Some(absolute("HOME")?.join(".local/share")))
    }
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

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("tickora-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn every_file(folder: &Path) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
        let mut found = Vec::new();
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                let below = every_file(&path).into_iter();
                let inside = PathBuf::from(path.file_name().unwrap());
                found.extend(below.map(|(name, data, time)| (inside.join(name), data, time)));
            } else {
                let time = fs::metadata(&path).unwrap().modified().unwrap();
                let name = PathBuf::from(path.file_name().unwrap());
                found.push((name, fs::read(&path).unwrap(), time));
            }
        }
        found.sort();
        found
    }

    fn write_long_ago(path: &Path, text: &str, seconds: u64) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
        let file = File::options().write(true).open(path).unwrap();
        file.set_modified(time).unwrap();
    }

    #[test]
    fn a_folder_has_the_name_a_player_knows() {
        for (shown, wanted) in [
            ("El Chifl\u{f3}n del Diablo", "El Chifl\u{f3}n del Diablo"),
            ("Well: The Return?", "Well The Return"),
            (" The Well... ", "The Well"),
            ("../..", "well"),
            ("..", "well"),
            ("", "well"),
        ] {
            assert_eq!(folder_name("well", shown), wanted, "{shown:?}");
        }
    }

    #[test]
    fn a_new_player_gets_the_new_folder_and_nothing_is_written() {
        let root = scratch("home-new");
        let home = home_below(&root, "well", "The Well");
        assert_eq!((home.folder, home.news), (root.join("The Well"), None));
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn who_played_before_finds_everything_and_the_old_folder_stays() {
        let root = scratch("home-old");
        let old = root.join(ENGINE).join("well");
        write_long_ago(&old.join("settings.txt"), "volume=3", 1_000);
        write_long_ago(&old.join("saves/hand.tksv"), "older", 2_000);
        write_long_ago(&old.join("saves/checkpoint.tksv"), "newer", 3_000);
        write_long_ago(&old.join("sessions/5.tkil"), "keys", 4_000);
        let before = every_file(&old);
        let home = home_below(&root, "well", "The Well");
        assert_eq!(home.folder, root.join("The Well"));
        assert!(home.news.unwrap().contains("copied"));
        assert_eq!(every_file(&home.folder), before);
        assert_eq!(every_file(&old), before);

        fs::write(home.folder.join("settings.txt"), "volume=9").unwrap();
        fs::remove_file(home.folder.join("sessions/5.tkil")).unwrap();
        let again = home_below(&root, "well", "The Well");
        assert_eq!((&again.folder, again.news), (&home.folder, None));
        assert!(!again.folder.join("sessions/5.tkil").exists());
        let kept = fs::read_to_string(again.folder.join("settings.txt")).unwrap();
        assert_eq!(kept, "volume=9");
        assert_eq!(every_file(&old), before);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_copy_that_fails_leaves_the_player_in_the_old_folder() {
        let root = scratch("home-refused");
        let old = root.join("old");
        write_long_ago(&old.join("settings.txt"), "volume=3", 1_000);
        fs::write(root.join("a file"), "").unwrap();
        let home = moved_in(root.join("a file").join("The Well"), old.clone());
        assert_eq!(home.folder, old);
        assert!(home.news.unwrap().contains("cannot be copied"));
        assert_eq!(every_file(&old).len(), 1);
        fs::remove_dir_all(&root).unwrap();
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
