#[path = "shared/cellar.rs"]
mod cellar;

use std::path::PathBuf;

fn main() -> Result<(), String> {
    let folder = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("give the folder for the new project")?;
    if folder.exists() {
        return Err(format!("{} is already there", folder.display()));
    }
    cellar::write(&folder).map_err(|error| error.to_string())?;
    println!("{} holds the level {}", folder.display(), cellar::LEVEL);
    Ok(())
}
