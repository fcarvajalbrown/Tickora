use std::io;
use std::path::{Path, PathBuf};

use tickora_core::save::{ENDING, Save, file};

use crate::behind::Behind;
use crate::report::tell;

pub const FOLDER: &str = "saves";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub name: String,
    pub ticks: Result<u64, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub name: String,
    pub tick: u64,
    pub result: Result<(), String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Older {
    #[default]
    Replaced,
    KeptAs(&'static str),
    ReplacedAndAlsoGone(&'static str),
}

#[derive(Debug)]
pub struct Saves {
    folder: PathBuf,
    game: &'static str,
    writer: Behind<Job, Written>,
    written: Vec<Written>,
}

#[derive(Debug)]
struct Job {
    name: String,
    folder: PathBuf,
    save: Save,
    older: Older,
}

fn path_in(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{name}.{ENDING}"))
}

fn write(path: &Path, save: &Save) -> Result<(), String> {
    let bytes = save.to_bytes().map_err(|error| error.to_string())?;
    file::write_beside(path, &bytes)
}

type Renames = fn(&Path, &Path) -> io::Result<()>;

fn rename(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::rename(from, to)
}

fn write_and_keep_the_older(
    path: &Path,
    save: &Save,
    older: &Path,
    rename: Renames,
) -> Result<(), String> {
    if !path.exists() {
        return write(path, save);
    }
    let refused = |error: io::Error| format!("cannot write {}: {error}", path.display());
    let before = match std::fs::read(older) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(refused(error)),
    };
    let fresh = path.with_extension(format!("{ENDING}.new"));
    let put_back = |_: &io::Error| {
        let _ = match &before {
            Some(bytes) => file::write_beside(older, bytes),
            None => std::fs::remove_file(older).map_err(refused),
        };
    };
    let written = write(&fresh, save)
        .and_then(|()| std::fs::read(path).map_err(refused))
        .and_then(|bytes| file::write_beside(older, &bytes))
        .and_then(|()| rename(&fresh, path).inspect_err(put_back).map_err(refused));
    if written.is_err() {
        let _ = std::fs::remove_file(&fresh);
    }
    written
}

fn write_job(job: &Job) -> Result<(), String> {
    let path = path_in(&job.folder, &job.name);
    match job.older {
        Older::Replaced => write(&path, &job.save),
        Older::KeptAs(name) => {
            let older = path_in(&job.folder, name);
            write_and_keep_the_older(&path, &job.save, &older, rename)
        }
        Older::ReplacedAndAlsoGone(name) => {
            write(&path, &job.save)?;
            let _ = std::fs::remove_file(path_in(&job.folder, name));
            Ok(())
        }
    }
}

fn write_the_last_of_each_name(jobs: Vec<Job>) -> Vec<Written> {
    let mut last: Vec<Job> = Vec::new();
    for job in jobs {
        last.retain(|other| other.name != job.name);
        last.push(job);
    }
    let write = |job: Job| Written {
        result: write_job(&job),
        tick: job.save.tick,
        name: job.name,
    };
    last.into_iter().map(write).collect()
}

impl Saves {
    pub fn new(data: &Path, game: &'static str) -> Saves {
        Saves {
            folder: data.join(FOLDER),
            game,
            writer: Behind::new(write_the_last_of_each_name),
            written: Vec::new(),
        }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        path_in(&self.folder, name)
    }

    pub fn write(&self, name: &str, save: &Save) -> Result<(), String> {
        write(&self.path(name), save)
    }

    pub fn write_behind(&mut self, name: &str, save: Save) {
        self.write_behind_over(name, save, Older::Replaced);
    }

    pub fn write_behind_over(&mut self, name: &str, save: Save, older: Older) {
        self.writer.give(Job {
            name: name.to_string(),
            folder: self.folder.clone(),
            save,
            older,
        });
    }

    pub fn written(&mut self) -> Vec<Written> {
        self.written.extend(self.writer.said());
        std::mem::take(&mut self.written)
    }

    pub fn wait(&mut self) -> Vec<Written> {
        self.written.extend(self.writer.wait());
        std::mem::take(&mut self.written)
    }

    pub fn read_the_newest(&mut self, name: &str) -> Result<Save, String> {
        self.written.extend(self.writer.wait());
        self.read(name)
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

    pub fn newest(&self, names: &[&str]) -> Option<String> {
        let readable = names.iter().filter(|name| self.read(name).is_ok());
        let written = readable.filter_map(|name| {
            let about = std::fs::metadata(self.path(name)).ok()?;
            Some((about.modified().ok()?, name.to_string()))
        });
        written.max().map(|(_, name)| name)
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

impl Drop for Saves {
    fn drop(&mut self) {
        self.written.extend(self.writer.wait());
        for Written { name, result, .. } in &self.written {
            if let Err(error) = result {
                tell(format!("{name} not saved: {error}"));
            }
        }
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

    #[test]
    fn a_save_written_behind_is_whole_when_it_is_read_or_the_game_ends() {
        let data = std::env::temp_dir().join(format!("tickora-behind-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let mut saves = Saves::new(&data, "toy");
        let mut stage = Stage::new(Steps(0), 1);
        for _ in 0..20 {
            stage.step([]);
            saves.write_behind("hand", stage.to_save("toy").unwrap());
        }
        assert_eq!(saves.read_the_newest("hand").unwrap().tick, 20);
        let written = saves.written();
        assert!(!written.is_empty() && written.iter().all(|one| one.result.is_ok()));
        std::fs::create_dir_all(file::beside(&saves.path("checkpoint"))).unwrap();
        saves.write_behind("checkpoint", stage.to_save("toy").unwrap());
        assert!(saves.read_the_newest("checkpoint").is_err());
        let refused = saves.written().pop().unwrap();
        assert_eq!((refused.name.as_str(), refused.tick), ("checkpoint", 20));
        assert!(refused.result.unwrap_err().contains("checkpoint.tksave"));
        stage.step([]);
        saves.write_behind("hand", stage.to_save("toy").unwrap());
        drop(saves);
        assert_eq!(Saves::new(&data, "toy").read("hand").unwrap().tick, 21);
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn the_older_save_is_kept_and_no_failure_costs_one_of_the_two() {
        let data = std::env::temp_dir().join(format!("tickora-older-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let mut saves = Saves::new(&data, "toy");
        let mut stage = Stage::new(Steps(0), 1);
        let mut write = |saves: &mut Saves, older: Older| {
            stage.step([]);
            saves.write_behind_over("checkpoint", stage.to_save("toy").unwrap(), older);
            let newest = saves.read_the_newest("checkpoint").unwrap().tick;
            let before = saves.read("before").map(|save| save.tick).ok();
            (newest, before, saves.written().pop().unwrap().result)
        };
        let kept = Older::KeptAs("before");
        assert_eq!(write(&mut saves, kept), (1, None, Ok(())));
        assert_eq!(write(&mut saves, kept), (2, Some(1), Ok(())));
        assert_eq!(write(&mut saves, kept), (3, Some(2), Ok(())));
        assert_eq!(write(&mut saves, Older::Replaced), (4, Some(2), Ok(())));

        for blocked in ["checkpoint.tksave.new", "before.tksave"] {
            let blocked = file::beside(&data.join(FOLDER).join(blocked));
            std::fs::create_dir(&blocked).unwrap();
            let (newest, before, result) = write(&mut saves, kept);
            assert_eq!((newest, before), (4, Some(2)), "{}", blocked.display());
            assert!(result.is_err());
            std::fs::remove_dir(&blocked).unwrap();
            assert!(!data.join(FOLDER).join("checkpoint.tksave.new").exists());
        }

        let gone = Older::ReplacedAndAlsoGone("before");
        assert_eq!(write(&mut saves, gone), (7, None, Ok(())));
        assert_eq!(write(&mut saves, gone), (8, None, Ok(())));

        let [newest, older] = ["checkpoint", "before"].map(|name| saves.path(name));
        let ticks = |saves: &Saves| {
            let tick = |name| saves.read(name).map(|save| save.tick).ok();
            [tick("checkpoint"), tick("before")]
        };
        let held: Renames = |_, _| Err(io::Error::other("another program holds it"));
        let free: Renames = rename;
        for (renames, is_kept, wanted) in [
            (held, false, [Some(8), None]),
            (free, true, [Some(9), Some(8)]),
            (held, false, [Some(9), Some(8)]),
        ] {
            let mut stage = Stage::new(Steps(0), 1);
            for _ in 0..9 {
                stage.step([]);
            }
            let save = stage.to_save("toy").unwrap();
            let written = write_and_keep_the_older(&newest, &save, &older, renames);
            assert_eq!(written.is_ok(), is_kept);
            assert_eq!(ticks(&saves), wanted);
            assert!(!data.join(FOLDER).join("checkpoint.tksave.new").exists());
        }
        std::fs::remove_dir_all(&data).unwrap();
    }
}
