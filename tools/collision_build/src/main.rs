use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use tickora_assets::Folder;
use tickora_collision::build;
use tickora_project::folder::{ASSET_FOLDER, ProjectFolder};
use tickora_project::{Kinds, Level};

const USAGE: &str = "usage: tickora-collision <project folder> [--check] [--strict]";
const LEVEL_ENDING: &str = ".level.json";
const ENDING: &str = ".tkc";

struct Wish {
    root: PathBuf,
    check: bool,
    strict: bool,
}

fn wish() -> Result<Wish, String> {
    let mut root = None;
    let (mut check, mut strict) = (false, false);
    for argument in std::env::args().skip(1) {
        match argument.as_str() {
            "--check" => check = true,
            "--strict" => strict = true,
            other if other.starts_with('-') || root.is_some() => return Err(USAGE.to_string()),
            other => root = Some(PathBuf::from(other)),
        }
    }
    Ok(Wish {
        root: root.ok_or(USAGE)?,
        check,
        strict,
    })
}

fn one(level: &Level, kinds: &Kinds, assets: &Folder, file: &Path, wish: &Wish) -> bool {
    let built = build(level, kinds, assets);
    for warning in &built.warnings {
        println!("  warning: {warning}");
    }
    for fault in &built.faults {
        println!("  fault: {fault}");
    }
    if !built.faults.is_empty() || (wish.strict && !built.warnings.is_empty()) {
        println!("  not written");
        return false;
    }
    let bytes = built.level.to_bytes();
    let size = format!(
        "{} triangles, {} shapes, {} bytes",
        built.level.triangle_count(),
        built.level.solid_count(),
        bytes.len()
    );
    if wish.check {
        let same = fs::read(file).is_ok_and(|kept| kept == bytes);
        let state = if same { "up to date" } else { "missing or old" };
        println!("  {state}: {size}");
        return same;
    }
    match fs::write(file, &bytes) {
        Ok(()) => {
            println!("  written: {size}");
            true
        }
        Err(error) => {
            println!("  cannot write {}: {error}", file.display());
            false
        }
    }
}

fn run() -> Result<bool, String> {
    let wish = wish()?;
    let (_, project) = ProjectFolder::open(&wish.root, Kinds::engine())?;
    let assets = Folder::open(wish.root.join(ASSET_FOLDER)).map_err(|error| error.to_string())?;
    let mut good = true;
    for (path, level) in project.levels() {
        println!("{path}");
        let name = path.as_str();
        let stem = name.strip_suffix(LEVEL_ENDING).unwrap_or(name);
        let file = wish.root.join(format!("{stem}{ENDING}"));
        good &= one(level, project.kinds(), &assets, &file, &wish);
    }
    Ok(good)
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::from(2)
        }
    }
}
