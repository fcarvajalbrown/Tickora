use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use tickora_core::path::AssetPath;

use crate::folder::{ProjectFolder, contents, place, plain};
use crate::outside::{Copied, watched_files};

pub const BACKUP_FOLDER: &str = "work/editor/backups";
pub const NEWEST_KEPT: usize = 20;
pub const DAYS_KEPT: u64 = 30;
pub const MOST_BYTES: u64 = 500 * 1024 * 1024;
const BEFORE: &str = "before";
const HALF_WRITTEN: &str = ".saving";
const HALF_WRITTEN_IS_LEFT_AFTER: u64 = 3600;
const IGNORE_FILE: &str = ".gitignore";
const IGNORE_ALL: &str = "*\n";
const DAY: u64 = 86_400;
const DAYS_IN_400_YEARS: u64 = 146_097;
const DAYS_FROM_MARCH_OF_YEAR_0: u64 = 719_468;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Opened,
    Play,
    Save,
    Outside,
    BringBack,
    Left,
    Unsaved,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    folder: PathBuf,
    seconds: u64,
    why: Why,
}

#[derive(Debug)]
pub struct Backups {
    root: PathBuf,
    newest: BTreeMap<AssetPath, (PathBuf, Vec<u8>)>,
    unsaved: Option<Backup>,
    unsaved_work: Vec<Copied>,
}

impl Why {
    pub const ALL: [Why; 7] = [
        Why::Opened,
        Why::Play,
        Why::Save,
        Why::Outside,
        Why::BringBack,
        Why::Left,
        Why::Unsaved,
    ];

    fn word(self) -> &'static str {
        match self {
            Why::Opened => "opened",
            Why::Play => "before-play",
            Why::Save => "before-saving",
            Why::Outside => "before-outside-change",
            Why::BringBack => "before-bringing-back",
            Why::Left => "left-unsaved",
            Why::Unsaved => "unsaved",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Why::Opened => "When the project was opened",
            Why::Play => "Before Play",
            Why::Save => "Before saving",
            Why::Outside => "Before another program's change",
            Why::BringBack => "Before a backup was brought back",
            Why::Left => "Not saved when the editor closed",
            Why::Unsaved => "Not saved yet",
        }
    }

    fn is_of_saved_work(self) -> bool {
        !matches!(self, Why::Left | Why::Unsaved)
    }
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.unwrap_or_default().as_secs()
}

fn date(seconds: u64) -> String {
    let days = seconds / DAY + DAYS_FROM_MARCH_OF_YEAR_0;
    let (cycle, day) = (days / DAYS_IN_400_YEARS, days % DAYS_IN_400_YEARS);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let from_march = (5 * day + 2) / 153;
    let day = day - (153 * from_march + 2) / 5 + 1;
    let month = if from_march < 10 {
        from_march + 3
    } else {
        from_march - 9
    };
    let year = cycle * 400 + year + u64::from(month <= 2);
    let [hour, minute, second] = [seconds / 3600 % 24, seconds / 60 % 60, seconds % 60];
    format!("{year:04}-{month:02}-{day:02}_{hour:02}-{minute:02}-{second:02}")
}

fn seconds_of(text: &str) -> Option<u64> {
    let numbers: Option<Vec<u64>> = text.split(['-', '_']).map(|it| it.parse().ok()).collect();
    let [year, month, day, hour, minute, second] = numbers?[..] else {
        return None;
    };
    let from_march = (month + 9) % 12;
    let year = year.checked_sub(u64::from(month <= 2))?;
    let day_of_the_year = (153 * from_march + 2) / 5 + day.checked_sub(1)?;
    let days = 365 * year + year / 4 - year / 100 + year / 400 + day_of_the_year;
    let days = days.checked_sub(DAYS_FROM_MARCH_OF_YEAR_0)?;
    let seconds = days * DAY + hour * 3600 + minute * 60 + second;
    (date(seconds) == text).then_some(seconds)
}

impl Backup {
    fn read(folder: PathBuf) -> Option<Backup> {
        let name = folder.file_name()?.to_str()?;
        let length = date(0).len();
        let (at, why) = (name.get(..length)?, name.get(length..)?);
        let why = why.strip_prefix('_')?;
        let why = Why::ALL.into_iter().find(|it| it.word() == why)?;
        let is_folder = fs::symlink_metadata(&folder).ok()?.is_dir();
        is_folder.then_some(Backup {
            seconds: seconds_of(at)?,
            why,
            folder,
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn why(&self) -> Why {
        self.why
    }

    pub fn seconds(&self) -> u64 {
        self.seconds
    }

    pub fn seconds_ago(&self) -> u64 {
        now().saturating_sub(self.seconds)
    }

    pub fn files(&self) -> Vec<AssetPath> {
        let files = watched_files(&self.folder).unwrap_or_default().into_iter();
        files
            .filter(|file| self.folder.join(file.as_str()).is_file())
            .collect()
    }

    pub fn read_files(&self) -> Result<Vec<(AssetPath, Vec<u8>)>, String> {
        let files = self.files().into_iter();
        files
            .map(|file| {
                let bytes = contents(&place(&self.folder, &file)?, &file)?;
                let bytes = bytes.ok_or_else(|| format!("the backup of {file} is gone"))?;
                Ok((file, bytes))
            })
            .collect()
    }

    pub fn unsaved_work(&self) -> Result<Vec<Copied>, String> {
        let before = self.folder.join(BEFORE);
        let files = self.read_files()?.into_iter();
        files
            .map(|(file, now)| {
                let before = contents(&place(&before, &file)?, &file)?;
                Ok(Copied { file, now, before })
            })
            .collect()
    }

    fn bytes(&self) -> u64 {
        let files = self.files().into_iter();
        let sizes = files.map(|file| fs::metadata(self.folder.join(file.as_str())));
        sizes.flatten().map(|known| known.len()).sum()
    }
}

fn write_through(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut file = fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn thinned(backups: &[(Backup, u64)], held: &BTreeSet<PathBuf>, now: u64) -> Vec<Backup> {
    let mut gone = Vec::new();
    let mut days = BTreeSet::new();
    let mut bytes = 0;
    let free = |backup: &Backup| backup.why != Why::Unsaved && !held.contains(&backup.folder);
    for (at, (backup, size)) in backups.iter().enumerate() {
        let day = backup.seconds / DAY;
        let is_last_of_its_day = days.insert((day, backup.why.is_of_saved_work()));
        let is_recent = (now / DAY).saturating_sub(day) < DAYS_KEPT;
        let fits = at < NEWEST_KEPT || (is_last_of_its_day && is_recent);
        if free(backup) && (!fits || bytes + size > MOST_BYTES) {
            gone.push(backup.clone());
        } else {
            bytes += size;
        }
    }
    gone
}

impl Backups {
    pub fn open(root: &Path) -> Result<Backups, String> {
        let mut backups = Backups {
            root: root.to_path_buf(),
            newest: BTreeMap::new(),
            unsaved: None,
            unsaved_work: Vec::new(),
        };
        for backup in backups.all()? {
            if !backup.why.is_of_saved_work() {
                continue;
            }
            for file in backup.files() {
                if backups.newest.contains_key(&file) {
                    continue;
                }
                if let Ok(bytes) = fs::read(backup.folder.join(file.as_str())) {
                    let place = backup.folder.clone();
                    backups.newest.insert(file, (place, bytes));
                }
            }
        }
        Ok(backups)
    }

    fn place(&self) -> Result<PathBuf, String> {
        place(&self.root, &plain(BACKUP_FOLDER))
    }

    fn names(&self) -> Result<Vec<PathBuf>, String> {
        let entries = match fs::read_dir(self.place()?) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(format!("{BACKUP_FOLDER} cannot be listed: {error}")),
        };
        Ok(entries.flatten().map(|entry| entry.path()).collect())
    }

    pub fn all(&self) -> Result<Vec<Backup>, String> {
        let names = self.names()?.into_iter();
        let mut all: Vec<Backup> = names.filter_map(Backup::read).collect();
        all.sort_by(|one, other| other.folder.cmp(&one.folder));
        Ok(all)
    }

    pub fn never_saved(&self) -> Result<Vec<Backup>, String> {
        let mut all = self.all()?;
        all.retain(|backup| backup.why == Why::Unsaved && Some(backup) != self.unsaved.as_ref());
        Ok(all)
    }

    fn write(&self, why: Why, files: &[(String, &[u8])]) -> Result<Backup, String> {
        let failed = |error: std::io::Error| format!("the backup is not written: {error}");
        let all = self.place()?;
        fs::create_dir_all(&all).map_err(failed)?;
        fs::write(all.join(IGNORE_FILE), IGNORE_ALL).map_err(failed)?;
        let last = self.all()?.first().map_or(0, |last| last.seconds + 1);
        let mut seconds = now().max(last);
        let (half, whole) = loop {
            let name = format!("{}_{}", date(seconds), why.word());
            let half = all.join(format!("{name}{HALF_WRITTEN}"));
            match fs::create_dir(&half) {
                Err(error) if error.kind() == ErrorKind::AlreadyExists => seconds += 1,
                made => {
                    made.map_err(failed)?;
                    break (half, all.join(name));
                }
            }
        };
        let written = files
            .iter()
            .try_for_each(|(file, bytes)| write_through(&half.join(file), bytes))
            .and_then(|()| fs::rename(&half, &whole));
        if let Err(error) = written {
            let _ = fs::remove_dir_all(&half);
            return Err(failed(error));
        }
        Ok(Backup {
            folder: whole,
            seconds,
            why,
        })
    }

    pub fn keep(
        &mut self,
        why: Why,
        files: Vec<(AssetPath, Vec<u8>)>,
    ) -> Result<Option<Backup>, String> {
        let is_kept = |file: &AssetPath, bytes: &Vec<u8>| {
            let newest = self.newest.get(file);
            newest
                .is_some_and(|(place, known)| known == bytes && place.join(file.as_str()).is_file())
        };
        let mut files = files;
        files.retain(|(file, bytes)| !is_kept(file, bytes));
        if files.is_empty() {
            return Ok(None);
        }
        let named = files.iter();
        let named: Vec<(String, &[u8])> = named
            .map(|(file, bytes)| (file.to_string(), bytes.as_slice()))
            .collect();
        let backup = self.write(why, &named)?;
        for (file, bytes) in files {
            self.newest.insert(file, (backup.folder.clone(), bytes));
        }
        self.thin()?;
        Ok(Some(backup))
    }

    pub fn keep_before_saving(
        &mut self,
        folder: &ProjectFolder,
        files: &[AssetPath],
    ) -> Result<Option<Backup>, String> {
        self.keep(Why::Save, folder.on_disk(files))
    }

    fn keep_work(&self, why: Why, work: &[Copied]) -> Result<Backup, String> {
        let now = work.iter();
        let now = now.map(|copy| (copy.file.to_string(), copy.now.as_slice()));
        let before = work.iter().filter_map(|copy| {
            let bytes = copy.before.as_deref()?;
            Some((format!("{BEFORE}/{}", copy.file), bytes))
        });
        let files: Vec<(String, &[u8])> = now.chain(before).collect();
        self.write(why, &files)
    }

    pub fn keep_unsaved(&mut self, work: &[Copied]) -> Result<(), String> {
        if work.is_empty() {
            return self.forget_unsaved();
        }
        let is_there = self.unsaved.as_ref().is_some_and(|it| it.folder.is_dir());
        if is_there && self.unsaved_work == work {
            return Ok(());
        }
        let newer = self.keep_work(Why::Unsaved, work)?;
        let older = self.unsaved.replace(newer);
        self.unsaved_work = work.to_vec();
        older.map_or(Ok(()), |older| self.remove(&older))
    }

    pub fn forget_unsaved(&mut self) -> Result<(), String> {
        let unsaved = self.unsaved.take();
        unsaved.map_or(Ok(()), |backup| self.remove(&backup))
    }

    pub fn leave_unsaved(&mut self, work: &[Copied]) -> Result<(), String> {
        if !work.is_empty() {
            self.keep_work(Why::Left, work)?;
        }
        self.forget_unsaved()?;
        self.thin()
    }

    pub fn leave(&self, backup: &Backup) -> Result<(), String> {
        let name = format!("{}_{}", date(backup.seconds), Why::Left.word());
        let left = backup.folder.with_file_name(name);
        fs::rename(&backup.folder, left)
            .map_err(|error| format!("the backup cannot be renamed: {error}"))
    }

    pub fn remove(&self, backup: &Backup) -> Result<(), String> {
        let is_ours = backup.folder.parent() == Some(self.place()?.as_path())
            && Backup::read(backup.folder.clone()).as_ref() == Some(backup);
        if !is_ours {
            return Ok(());
        }
        fs::remove_dir_all(&backup.folder)
            .map_err(|error| format!("an old backup cannot be removed: {error}"))
    }

    fn thin(&self) -> Result<(), String> {
        let held = self.newest.values().map(|(place, _)| place.clone());
        let held: BTreeSet<PathBuf> = held.collect();
        let all = self.all()?.into_iter();
        let all: Vec<(Backup, u64)> = all
            .map(|backup| {
                let bytes = backup.bytes();
                (backup, bytes)
            })
            .collect();
        for backup in thinned(&all, &held, now()) {
            let _ = self.remove(&backup);
        }
        for half in self.names()? {
            let name = half.file_name().and_then(|name| name.to_str());
            let whole = name.and_then(|name| name.strip_suffix(HALF_WRITTEN));
            let at = whole.and_then(|name| seconds_of(name.get(..date(0).len())?));
            let is_folder = fs::symlink_metadata(&half).is_ok_and(|known| known.is_dir());
            if is_folder && at.is_some_and(|at| at + HALF_WRITTEN_IS_LEFT_AFTER < now()) {
                let _ = fs::remove_dir_all(&half);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_is_written_and_read_back() {
        assert_eq!(date(0), "1970-01-01_00-00-00");
        assert_eq!(date(951_782_400), "2000-02-29_00-00-00");
        assert_eq!(date(1_709_251_199), "2024-02-29_23-59-59");
        assert_eq!(date(4_107_542_400), "2100-03-01_00-00-00");
        for at in (0..5_000_000_000).step_by(7_654_321) {
            assert_eq!(seconds_of(&date(at)), Some(at));
        }
        for bad in ["2024-02-30_00-00-00", "2024-01-01", "mine", ""] {
            assert_eq!(seconds_of(bad), None, "{bad}");
        }
    }

    fn at(seconds: u64, why: Why) -> (Backup, u64) {
        let folder = PathBuf::from(format!("{}_{}", date(seconds), why.word()));
        let backup = Backup {
            folder,
            seconds,
            why,
        };
        (backup, 1000)
    }

    #[test]
    fn the_newest_stay_then_one_a_day_and_never_the_only_copy_of_a_file() {
        let today = 20_000 * DAY;
        let hourly = (0..24 * 60).map(|hour| at(today - hour * 3600, Why::Save));
        let mut all: Vec<(Backup, u64)> = hourly.collect();
        let unsaved = at(today - 100 * DAY, Why::Unsaved);
        let only_copy = at(today - 200 * DAY, Why::Opened);
        all.extend([unsaved.clone(), only_copy.clone()]);
        let held = BTreeSet::from([only_copy.0.folder.clone()]);
        let gone = thinned(&all, &held, today);
        let kept: Vec<&Backup> = all
            .iter()
            .map(|(backup, _)| backup)
            .filter(|backup| !gone.contains(backup))
            .collect();
        assert_eq!(kept.len(), NEWEST_KEPT + DAYS_KEPT as usize - 2 + 2);
        assert!(kept.contains(&&unsaved.0) && kept.contains(&&only_copy.0));
        assert_eq!(kept[0], &all[0].0);
    }

    #[test]
    fn work_left_unsaved_takes_no_day_from_what_was_saved() {
        let today = 20_000 * DAY;
        let newest = (0..NEWEST_KEPT as u64).map(|ago| at(today + 100 - ago, Why::Save));
        let mut all: Vec<(Backup, u64)> = newest.collect();
        let earlier = [
            at(today - 10, Why::Left),
            at(today - 20, Why::Save),
            at(today - 30, Why::Left),
            at(today - 40, Why::Save),
        ];
        all.extend(earlier.clone());
        let gone = thinned(&all, &BTreeSet::new(), today);
        let [_, _, left, saved] = earlier;
        assert_eq!(gone, [left.0, saved.0]);
    }

    #[test]
    fn too_much_on_the_disk_takes_the_oldest_first() {
        let today = 20_000 * DAY;
        let all: Vec<(Backup, u64)> = (0..5)
            .map(|ago| (at(today - ago, Why::Save).0, MOST_BYTES / 2))
            .collect();
        let gone = thinned(&all, &BTreeSet::new(), today);
        let oldest: Vec<Backup> = all[2..].iter().map(|(backup, _)| backup.clone()).collect();
        assert_eq!(gone, oldest);
    }
}
