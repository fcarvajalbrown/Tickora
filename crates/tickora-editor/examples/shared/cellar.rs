use std::fs;
use std::io::Result;
use std::path::Path;

pub const LEVEL: &str = "levels/main.level.json";
const PROJECT: &str = r#"{
  "format": "tickora-project 0",
  "name": "Cellar",
  "first_level": "levels/main.level.json"
}
"#;

fn copy(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

pub fn write(folder: &Path) -> Result<()> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let assets = crates.join("../templates/starter/assets");
    copy(&assets, &folder.join("assets"))?;
    fs::create_dir_all(folder.join("levels"))?;
    fs::copy(
        crates.join("tickora-level/tests/sample.level.json"),
        folder.join(LEVEL),
    )?;
    fs::write(folder.join("tickora.json"), PROJECT)
}
