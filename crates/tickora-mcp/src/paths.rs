use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use tickora_link::is_settings_of_the_person;

const WINDOWS_DEVICES: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];
const WINDOWS_PORTS: [&str; 2] = ["COM", "LPT"];

pub fn file(path: &str) -> Result<PathBuf, String> {
    file_under(Path::new("."), path)
}

pub fn folder(path: &str) -> Result<PathBuf, String> {
    folder_under(Path::new("."), path)
}

fn folder_under(root: &Path, path: &str) -> Result<PathBuf, String> {
    if path == "." {
        return Ok(PathBuf::from(path));
    }
    let relative = plain(path)?;
    let resolved = resolve(root, &relative, path)?;
    if resolved.exists() && !resolved.is_dir() {
        return Err(format!("path {path:?} is not a folder"));
    }
    Ok(relative)
}

pub fn golden_folder(scenario_dir: &Path, golden: &str) -> Result<(), String> {
    let root = Path::new(".");
    let relative = plain(golden)?;
    let folder = scenario_dir.join(relative);
    resolve(root, &folder, golden)?;
    match fs::read_dir(root.join(&folder)) {
        Ok(entries) => entries.filter_map(Result::ok).try_for_each(|entry| {
            let target = folder.join(entry.file_name());
            resolve(root, &target, &target.to_string_lossy()).map(drop)
        }),
        Err(_) => Ok(()),
    }
}

fn file_under(root: &Path, path: &str) -> Result<PathBuf, String> {
    let relative = plain(path)?;
    let resolved = resolve(root, &relative, path)?;
    if resolved.exists() && !resolved.is_file() {
        return Err(format!("path {path:?} is not a regular file"));
    }
    Ok(relative)
}

fn outside(path: &str) -> String {
    format!("path {path:?} must be relative and stay inside the server's working directory")
}

fn plain(path: &str) -> Result<PathBuf, String> {
    let target = Path::new(path);
    let mut names = 0;
    for part in target.components() {
        match part {
            Component::CurDir => {}
            Component::Normal(name) => {
                names += 1;
                if is_settings_of_the_person(Path::new(name)) {
                    return Err(format!("path {path:?} is the person's own settings"));
                }
                if cfg!(windows) && windows_reinterprets(&name.to_string_lossy()) {
                    return Err(format!(
                        "path {path:?} holds a name that Windows reads as something else"
                    ));
                }
            }
            _ => return Err(outside(path)),
        }
    }
    if names == 0 || path.contains('\0') {
        return Err(outside(path));
    }
    Ok(target.to_path_buf())
}

fn windows_reinterprets(name: &str) -> bool {
    if name.contains(':') || name.ends_with(['.', ' ']) {
        return true;
    }
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let stem = stem.to_uppercase();
    WINDOWS_DEVICES.contains(&stem.as_str())
        || WINDOWS_PORTS.iter().any(|port| {
            stem.strip_prefix(port)
                .is_some_and(|number| number.chars().count() == 1 && number != "0")
        })
}

fn resolve(root: &Path, relative: &Path, shown: &str) -> Result<PathBuf, String> {
    let unreadable = |e: io::Error| format!("cannot resolve path {shown:?}: {e}");
    let root = root.canonicalize().map_err(unreadable)?;
    let mut resolved = root.clone();
    let mut parts = relative.components();
    for part in parts.by_ref() {
        let next = resolved.join(part);
        match fs::symlink_metadata(&next) {
            Ok(_) => resolved = next.canonicalize().map_err(unreadable)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                resolved = next;
                break;
            }
            Err(e) => return Err(unreadable(e)),
        }
        if !resolved.starts_with(&root) {
            return Err(outside(shown));
        }
    }
    resolved.extend(parts);
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("tickora-paths-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            for part in ["inside/deep", "outside"] {
                fs::create_dir_all(dir.join(part)).unwrap();
            }
            fs::write(dir.join("outside/secret.json"), "{}").unwrap();
            fs::write(dir.join("inside/kept.json"), "{}").unwrap();
            Scratch(dir)
        }

        fn root(&self) -> PathBuf {
            self.0.join("inside")
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(windows)]
    fn link_folder(target: &Path, link: &Path) {
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([link, target])
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success());
    }

    #[cfg(unix)]
    fn link_folder(target: &Path, link: &Path) {
        std::os::unix::fs::symlink(target, link).unwrap();
    }

    #[test]
    fn plain_relative_paths_pass_whether_or_not_they_exist() {
        let scratch = Scratch::new("plain");
        for good in ["kept.json", "./kept.json", "deep/new.json", "a/b/c.json"] {
            assert_eq!(
                file_under(&scratch.root(), good),
                Ok(PathBuf::from(good)),
                "{good}"
            );
        }
    }

    #[test]
    fn absolute_climbing_and_empty_paths_are_refused() {
        let scratch = Scratch::new("text");
        for bad in [
            "",
            ".",
            "../outside/secret.json",
            "deep/../../outside/secret.json",
            "deep/../kept.json",
            "/etc/passwd",
            "a\0b",
        ] {
            assert!(file_under(&scratch.root(), bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_folder_is_not_a_file() {
        let scratch = Scratch::new("folder");
        let error = file_under(&scratch.root(), "deep").unwrap_err();
        assert!(error.contains("not a regular file"), "{error}");
    }

    #[test]
    fn a_folder_argument_stays_inside_and_is_no_file() {
        let scratch = Scratch::new("project");
        let root = scratch.root();
        link_folder(&scratch.0.join("outside"), &root.join("away"));
        for good in [".", "deep", "./deep", "deep/new"] {
            assert_eq!(folder_under(&root, good), Ok(PathBuf::from(good)), "{good}");
        }
        for bad in ["", "..", "../outside", "away", "away/new", "kept.json", "/"] {
            assert!(folder_under(&root, bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn links_are_followed_and_judged_by_where_they_lead() {
        let scratch = Scratch::new("links");
        let root = scratch.root();
        link_folder(&scratch.0.join("outside"), &root.join("away"));
        link_folder(&root.join("deep"), &root.join("near"));
        for bad in ["away/secret.json", "away/new.json", "near/../away/new.json"] {
            let error = file_under(&root, bad).unwrap_err();
            assert!(error.contains("working directory"), "{bad}: {error}");
        }
        assert!(file_under(&root, "near/new.json").is_ok());
    }

    #[test]
    fn a_link_to_a_missing_target_is_refused() {
        let scratch = Scratch::new("dangling");
        let root = scratch.root();
        let gone = scratch.0.join("gone");
        fs::create_dir_all(&gone).unwrap();
        link_folder(&gone, &root.join("lost"));
        fs::remove_dir_all(&gone).unwrap();
        assert!(file_under(&root, "lost/new.json").is_err());
        assert!(file_under(&root, "lost").is_err());
    }

    #[test]
    fn names_windows_reinterprets_are_recognised() {
        for bad in [
            "CON", "con.json", "nul", "NUL .txt", "COM1", "lpt9.wav", "a.txt:b", "C:", "a.", "a ",
            "...",
        ] {
            assert!(windows_reinterprets(bad), "{bad:?}");
        }
        for good in ["a.json", "console", "com", "com10", "COM0", "null", ".git"] {
            assert!(!windows_reinterprets(good), "{good:?}");
        }
        if cfg!(windows) {
            for bad in ["CON", "C:\\a.json", "C:a.json", "a.json:b", "\\\\host\\a"] {
                assert!(file(bad).is_err(), "{bad}");
            }
        }
    }
}
