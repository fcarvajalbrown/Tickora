use std::fs;
use std::path::{Path, PathBuf};

const PARTS: [&str; 3] = [
    "Cargo.lock",
    "templates/starter/Cargo.toml",
    "tools/package/package.py",
];
const NOT_FOUND: &str = "the folder of the engine is not near this server: it is looked for above the server's program, above its working directory and in the game's Cargo.toml. A copy of Tickora's repository is needed for this";

fn is_engine(folder: &Path) -> bool {
    PARTS.iter().all(|part| folder.join(part).is_file())
}

fn above(place: &Path) -> Option<PathBuf> {
    let found = place.ancestors().find(|folder| is_engine(folder));
    found.map(Path::to_path_buf)
}

fn named_by(game: &Path) -> Option<PathBuf> {
    let manifest = fs::read_to_string(game.join("Cargo.toml")).ok()?;
    let folders = manifest.lines().filter_map(|line| {
        let (_, path) = line.split_once("path = \"")?;
        let (engine, _) = path.split_once("/crates/tickora-")?;
        Some(game.join(engine))
    });
    folders.into_iter().find(|folder| is_engine(folder))
}

pub fn of(game: &Path) -> Result<PathBuf, String> {
    let program = std::env::current_exe().ok();
    let here = std::path::absolute(".").ok();
    let game = std::path::absolute(game).ok();
    let named = || named_by(game.as_deref()?).or_else(|| named_by(here.as_deref()?));
    named()
        .or_else(|| above(program.as_deref()?))
        .or_else(|| above(here.as_deref()?))
        .ok_or_else(|| NOT_FOUND.to_string())
}
