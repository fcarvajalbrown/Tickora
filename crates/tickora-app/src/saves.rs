use std::path::{Path, PathBuf};

use tickora_core::save::{ENDING, Save, file};

pub const FOLDER: &str = "saves";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub name: String,
    pub ticks: Result<u64, String>,
}

#[derive(Clone, Debug)]
pub struct Saves {
    folder: PathBuf,
    game: &'static str,
}

impl Saves {
    pub fn new(data: &Path, game: &'static str) -> Saves {
        Saves {
            folder: data.join(FOLDER),
            game,
        }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}.{ENDING}"))
    }

    pub fn write(&self, name: &str, save: &Save) -> Result<(), String> {
        let bytes = save.to_bytes().map_err(|error| error.to_string())?;
        file::write_beside(&self.path(name), &bytes)
    }

    pub fn read(&self, name: &str) -> Result<Save, String> {
        let path = self.path(name);
        let refused = |reason: String| format!("{name}.{ENDING}: {reason}");
        let bytes = std::fs::read(&path).map_err(|error| refused(error.to_string()))?;
        let save = Save::from_bytes(&bytes).map_err(|error| refused(error.to_string()))?;
        if save.game == self.game {
            Ok(save)
        } else {
            Err(refused(format!("this save is from {}", save.game)))
        }
    }

    pub fn kept(&self, names: &[&str]) -> Vec<Kept> {
        let there = names.iter().filter(|name| self.path(name).exists());
        there
            .map(|name| Kept {
                name: name.to_string(),
                ticks: self.read(name).map(|save| save.tick),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage::Stage;
    use crate::toy::Steps;

    #[test]
    fn saves_are_listed_and_a_bad_one_says_why_and_stays_on_disk() {
        let data = std::env::temp_dir().join(format!("tickora-saves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let saves = Saves::new(&data, "toy");
        let names = ["hand", "checkpoint"];
        assert_eq!(saves.kept(&names), []);
        let mut stage = Stage::new(Steps(0), 1);
        stage.step([]);
        saves.write("hand", &stage.to_save("toy").unwrap()).unwrap();
        assert_eq!(saves.kept(&names)[0].ticks, Ok(1));
        std::fs::write(saves.path("checkpoint"), b"TKSV and noise").unwrap();
        let kept = saves.kept(&names);
        let reason = kept[1].ticks.clone().unwrap_err();
        assert!(reason.contains("checkpoint.tksave") && reason.contains("damaged"));
        assert!(saves.path("checkpoint").exists());
        let other = stage.to_save("another").unwrap();
        saves.write("checkpoint", &other).unwrap();
        assert!(saves.read("checkpoint").unwrap_err().contains("another"));
        std::fs::remove_dir_all(&data).unwrap();
    }
}
