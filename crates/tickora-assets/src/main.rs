use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use tickora_assets::{AssetSet, Folder, Pack, pack};

const USAGE: &str = "usage: tickora-pack <asset folder> <pack file> | --check <pack file>";
const MALFORMED: u8 = 2;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["--check", file] => check(Path::new(file)),
        [folder, file] if !folder.starts_with("--") => write(Path::new(folder), Path::new(file)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(MALFORMED);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tickora-pack: {e}");
            ExitCode::FAILURE
        }
    }
}

fn write(folder: &Path, file: &Path) -> Result<(), String> {
    let source = Folder::open(folder).map_err(|e| e.to_string())?;
    let built = pack::build(&source).map_err(|e| e.to_string())?;
    for path in &built.unlisted {
        eprintln!("tickora-pack: warning: {path} is not used and was left out");
    }
    for warning in built.set.warnings() {
        eprintln!("tickora-pack: warning: {warning}");
    }
    let pack = Pack::parse(built.bytes.clone()).map_err(|e| e.to_string())?;
    if AssetSet::load(&pack).map_err(|e| e.to_string())? != built.set {
        return Err("the pack does not load the same as its folder".to_string());
    }
    save(file, &built.bytes).map_err(|e| format!("cannot write {}: {e}", file.display()))?;
    report(file, &pack, &built.set);
    Ok(())
}

fn save(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut partial = file.as_os_str().to_owned();
    partial.push(".partial");
    fs::write(&partial, bytes)?;
    fs::rename(&partial, file)
}

fn check(file: &Path) -> Result<(), String> {
    let bytes = fs::read(file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    let name = |e| format!("{}: {e}", file.display());
    let pack = Pack::parse(bytes).map_err(name)?;
    let set = AssetSet::load(&pack).map_err(name)?;
    report(file, &pack, &set);
    Ok(())
}

fn report(file: &Path, pack: &Pack, set: &AssetSet) {
    let bytes: usize = pack.files().map(|(_, bytes)| bytes.len()).sum();
    println!(
        "{}: {} files, {bytes} bytes, checksum {:016x}, {} meshes, {} textures, {} normal maps, {} gobos, {} sounds",
        file.display(),
        pack.files().count(),
        pack.checksum(),
        set.meshes.len(),
        set.textures.len(),
        set.normal_maps.len(),
        set.gobos.len(),
        set.sounds.len(),
    );
}
