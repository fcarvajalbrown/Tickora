use std::fs;
use std::path::{Path, PathBuf};

const TEMPLATE: &str = "templates/starter";
const NAME: &str = "starter-game";
const SKIPPED: [&str; 3] = ["Cargo.lock", "target", "work"];
const ONLY_FOR_THE_ENGINE: [&str; 4] = [
    "tests/letters/lose.json",
    "tests/letters/win.json",
    "tests/old_and_new.rs",
    "tests/wider_room.rs",
];
const ENGINE_CRATES: &str = "path = \"../../crates/";
const TITLE_IN_SPANISH: &str = "Juego de Inicio";
const LONGEST_NAME: usize = 40;
const BEFORE_THE_FOLDER: [&str; 4] = [
    "FOLDER: &'static str = \"",
    "folder = \"",
    "%LOCALAPPDATA%\\",
    "~/.local/share/",
];
const OWNED_BY_OTHERS: [&str; 5] = ["microsoft", "packages", "programs", "temp", "tickora"];
const TAKEN: [&str; 60] = [
    "abstract",
    "alloc",
    "as",
    "async",
    "await",
    "become",
    "box",
    "break",
    "build",
    "con",
    "const",
    "continue",
    "core",
    "crate",
    "deps",
    "do",
    "dyn",
    "else",
    "enum",
    "examples",
    "extern",
    "false",
    "final",
    "fn",
    "for",
    "gen",
    "if",
    "impl",
    "in",
    "incremental",
    "let",
    "loop",
    "macro",
    "match",
    "mod",
    "move",
    "mut",
    "nul",
    "override",
    "prn",
    "proc-macro",
    "pub",
    "ref",
    "return",
    "self",
    "static",
    "std",
    "struct",
    "super",
    "test",
    "trait",
    "true",
    "try",
    "type",
    "typeof",
    "unsafe",
    "use",
    "virtual",
    "where",
    "while",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Engine {
    Here,
    Git { url: String, rev: Option<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub name: String,
    pub path: Option<PathBuf>,
    pub engine: Engine,
}

impl Order {
    pub fn read(arguments: impl IntoIterator<Item = String>) -> Result<Order, String> {
        let mut arguments = arguments.into_iter();
        let (mut name, mut path, mut url, mut rev) = (None, None, None, None);
        while let Some(argument) = arguments.next() {
            let slot = match argument.as_str() {
                "--path" => &mut path,
                "--git" => &mut url,
                "--rev" => &mut rev,
                option if option.starts_with('-') => {
                    return Err(format!("unknown option {option}"));
                }
                _ if name.is_some() => {
                    return Err(format!("one name is enough, found {argument:?} too"));
                }
                _ => {
                    name = Some(argument);
                    continue;
                }
            };
            let value = arguments
                .next()
                .filter(|value| !value.is_empty() && !value.contains(['"', '\n']))
                .ok_or_else(|| format!("{argument} needs a value"))?;
            *slot = Some(value);
        }
        let engine = match (url, rev) {
            (Some(url), rev) => Engine::Git { url, rev },
            (None, None) => Engine::Here,
            (None, Some(_)) => return Err("--rev needs --git".to_string()),
        };
        Ok(Order {
            name: name.ok_or("the game needs a name")?,
            path: path.map(PathBuf::from),
            engine,
        })
    }
}

pub fn engine_folder(built_in: &str) -> PathBuf {
    let started_by_cargo = std::env::var_os("CARGO_MANIFEST_DIR");
    let here = started_by_cargo.map_or_else(|| PathBuf::from(built_in), PathBuf::from);
    here.ancestors().nth(2).unwrap_or(&here).to_path_buf()
}

pub fn check_name(name: &str) -> Result<(), String> {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    let words = name.split('-').all(|word| {
        word.chars().all(plain) && word.starts_with(|c: char| c.is_ascii_alphanumeric())
    });
    if !words || !name.starts_with(|c: char| c.is_ascii_lowercase()) {
        return Err(format!(
            "{name:?} is not a name for a game: use lower case letters and digits, starting \
             with a letter, with single hyphens between words, such as drowned-chapel"
        ));
    }
    if name.len() > LONGEST_NAME {
        return Err(format!("{name:?} is longer than {LONGEST_NAME} characters"));
    }
    let port = name.len() == 4 && (name.starts_with("com") || name.starts_with("lpt"));
    if TAKEN.contains(&name) || (port && name.ends_with(|c: char| c.is_ascii_digit())) {
        return Err(format!(
            "{name:?} already means something to Rust, Cargo or Windows; pick another name"
        ));
    }
    Ok(())
}

pub fn title(name: &str) -> String {
    let capital = |word: &str| word[..1].to_uppercase() + &word[1..];
    name.split('-').map(capital).collect::<Vec<_>>().join(" ")
}

pub fn players_folder(name: &str) -> String {
    if OWNED_BY_OTHERS.contains(&name) {
        title(name) + " Game"
    } else {
        title(name)
    }
}

pub fn create(engine: &Path, order: &Order) -> Result<PathBuf, String> {
    check_name(&order.name)?;
    let lock = engine.join("Cargo.lock");
    let lock = fs::read_to_string(&lock).map_err(|e| cannot("read", &lock, &e))?;
    let entry = format!("name = \"{}\"", order.name);
    if order.name != NAME && lock.lines().any(|line| line == entry) {
        return Err(format!(
            "{:?} is a crate the engine already uses; pick another name",
            order.name
        ));
    }
    let folder = match &order.path {
        Some(path) => std::path::absolute(path).map_err(|e| cannot("use", path, &e))?,
        None => engine.parent().unwrap_or(engine).join(&order.name),
    };
    if fs::symlink_metadata(&folder).is_ok() {
        return Err(format!(
            "{} already exists; nothing was written",
            shown(&folder)
        ));
    }
    let mut files = Vec::new();
    gather(&engine.join(TEMPLATE), Path::new(""), &mut files)?;
    let mut files: Vec<(PathBuf, Vec<u8>)> = files
        .into_iter()
        .map(|(path, bytes)| rewrite(engine, order, &path, bytes))
        .collect::<Result<_, _>>()?;
    files.push((PathBuf::from("Cargo.lock"), lock.into_bytes()));
    write(&folder, &files).inspect_err(|_| {
        let _ = fs::remove_dir_all(&folder);
    })?;
    Ok(folder)
}

pub fn next_steps(name: &str, folder: &Path) -> String {
    format!(
        "{} is in {folder}\n\n  \
         cd \"{folder}\"\n  \
         cargo run --release                    play it\n  \
         cargo test --release                   check its rules and play its scenarios\n  \
         cargo editor                           change its levels and play them\n\n\
         Change levels/cellar.level.json and src/tuning.rs first. README.md and AGENTS.md say what \
         comes next.",
        title(name),
        folder = shown(folder),
    )
}

fn gather(root: &Path, inside: &Path, files: &mut Vec<(PathBuf, Vec<u8>)>) -> Result<(), String> {
    let folder = root.join(inside);
    let entries = fs::read_dir(&folder).map_err(|e| cannot("read", &folder, &e))?;
    for entry in entries {
        let entry = entry.map_err(|e| cannot("read", &folder, &e))?;
        let name = entry.file_name();
        if inside.as_os_str().is_empty() && SKIPPED.iter().any(|skipped| name == *skipped) {
            continue;
        }
        let (path, inside) = (entry.path(), inside.join(&name));
        let kind = entry.file_type().map_err(|e| cannot("read", &path, &e))?;
        if ONLY_FOR_THE_ENGINE
            .iter()
            .any(|only| inside == Path::new(only))
        {
            continue;
        }
        if kind.is_dir() {
            gather(root, &inside, files)?;
        } else {
            let bytes = fs::read(&path).map_err(|e| cannot("read", &path, &e))?;
            files.push((inside, bytes));
        }
    }
    Ok(())
}

fn rewrite(
    engine: &Path,
    order: &Order,
    path: &Path,
    bytes: Vec<u8>,
) -> Result<(PathBuf, Vec<u8>), String> {
    let path = path
        .to_str()
        .ok_or_else(|| format!("{} is not a plain file name", path.display()))?;
    let renamed = PathBuf::from(rename(path, &order.name));
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(binary) => return Ok((renamed, binary.into_bytes())),
    };
    let mut text = rename(&text, &order.name);
    if path == "Cargo.toml" {
        text = depend(&text, engine, &order.engine) + "\n[workspace]\n";
    }
    Ok((renamed, text.into_bytes()))
}

fn rename(text: &str, name: &str) -> String {
    let with_folder = BEFORE_THE_FOLDER
        .iter()
        .fold(text.to_string(), |text, before| {
            let named = |folder: String| format!("{before}{folder}");
            text.replace(&named(title(NAME)), &named(players_folder(name)))
        });
    with_folder
        .replace(&title(NAME), &title(name))
        .replace(TITLE_IN_SPANISH, &title(name))
        .replace(&NAME.replace('-', "_"), &name.replace('-', "_"))
        .replace(NAME, name)
}

fn depend(manifest: &str, folder: &Path, engine: &Engine) -> String {
    let line = |line: &str| match (line.split_once(ENGINE_CRATES), engine) {
        (None, _) => line.to_string(),
        (Some((before, after)), Engine::Here) => {
            format!("{before}path = \"{}/crates/{after}", shown(folder))
        }
        (Some((before, after)), Engine::Git { url, rev }) => {
            let after = after.split_once('"').map_or("", |(_, after)| after);
            let rev = rev.as_ref().map(|rev| format!(", rev = \"{rev}\""));
            format!("{before}git = \"{url}\"{}{after}", rev.unwrap_or_default())
        }
    };
    manifest.lines().map(|text| line(text) + "\n").collect()
}

fn write(folder: &Path, files: &[(PathBuf, Vec<u8>)]) -> Result<(), String> {
    for (path, bytes) in files {
        let path = folder.join(path);
        let parent = path.parent().unwrap_or(folder);
        fs::create_dir_all(parent).map_err(|e| cannot("create", parent, &e))?;
        fs::write(&path, bytes).map_err(|e| cannot("write", &path, &e))?;
    }
    Ok(())
}

fn shown(path: &Path) -> String {
    let text = path.display().to_string();
    if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text
    }
}

fn cannot(verb: &str, path: &Path, error: &std::io::Error) -> String {
    format!("cannot {verb} {}: {error}", shown(path))
}
