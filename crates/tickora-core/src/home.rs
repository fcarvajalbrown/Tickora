use std::ffi::OsString;
use std::path::PathBuf;

const ENGINE: &str = if cfg!(windows) { "Tickora" } else { "tickora" };

pub fn root(variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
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

pub fn engine_root(root: &std::path::Path) -> PathBuf {
    root.join(ENGINE)
}

pub fn folder(app: &str, variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    Some(engine_root(&root(variable)?).join(app))
}
