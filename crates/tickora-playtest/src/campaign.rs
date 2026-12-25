use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

use crate::record::Record;

pub const CRASHED: &str = "crashed";
const RUNS: &str = "runs.jsonl";
const RULES: &str = "rules.txt";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Job {
    pub variant: String,
    pub bot: String,
    pub seed: u64,
}

pub struct Campaign {
    folder: PathBuf,
}

impl Campaign {
    pub fn open(folder: &Path, rules: &str) -> Result<Campaign, String> {
        let fail = |error: std::io::Error| format!("{}: {error}", folder.display());
        fs::create_dir_all(folder).map_err(fail)?;
        let stamp = folder.join(RULES);
        match fs::read_to_string(&stamp) {
            Ok(before) if before.trim() == rules => {}
            Ok(before) => {
                return Err(format!(
                    "{} holds runs of other rules or bots ({}, now {rules}); use another folder",
                    folder.display(),
                    before.trim()
                ));
            }
            Err(_) if folder.join(RUNS).exists() => {
                return Err(format!("{} has runs but no {RULES}", folder.display()));
            }
            Err(_) => fs::write(&stamp, format!("{rules}\n")).map_err(fail)?,
        }
        Ok(Campaign {
            folder: folder.to_path_buf(),
        })
    }

    pub fn records(&self) -> Result<Vec<Record>, String> {
        read(&self.folder)
    }

    pub fn run(
        &self,
        jobs: &[Job],
        threads: usize,
        play: impl Fn(&Job) -> Record + Sync,
    ) -> Result<Vec<Record>, String> {
        let done = self.records()?;
        self.store(&done)?;
        let known: BTreeSet<Job> = done.iter().map(job_of).collect();
        let left: Vec<&Job> = jobs.iter().filter(|job| !known.contains(job)).collect();
        let path = self.folder.join(RUNS);
        let fail = |error: std::io::Error| format!("{}: {error}", path.display());
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(fail)?;
        let file = Mutex::new(file);
        let next = AtomicUsize::new(0);
        let broken = AtomicBool::new(false);
        thread::scope(|scope| {
            for _ in 0..threads.max(1).min(left.len()) {
                scope.spawn(|| {
                    while !broken.load(Ordering::Relaxed) {
                        let Some(job) = left.get(next.fetch_add(1, Ordering::Relaxed)) else {
                            return;
                        };
                        let record = catch_unwind(AssertUnwindSafe(|| play(job)))
                            .unwrap_or_else(|_| crash(job));
                        if append(&file, &record).is_err() {
                            broken.store(true, Ordering::Relaxed);
                        }
                    }
                });
            }
        });
        if broken.into_inner() {
            return Err(format!("{} could not be written", path.display()));
        }
        drop(file);
        let records = self.records()?;
        self.store(&records)?;
        let known: BTreeSet<Job> = records.iter().map(job_of).collect();
        let missing = jobs.iter().filter(|job| !known.contains(job)).count();
        if missing > 0 {
            return Err(format!(
                "{} lacks {missing} of {} runs; the same command plays them",
                path.display(),
                jobs.len()
            ));
        }
        Ok(records)
    }

    fn store(&self, records: &[Record]) -> Result<(), String> {
        let text: String = records.iter().map(|r| r.to_line() + "\n").collect();
        let (new, path) = (self.folder.join("runs.new"), self.folder.join(RUNS));
        fs::write(&new, text)
            .and_then(|()| fs::rename(&new, &path))
            .map_err(|error| format!("{}: {error}", path.display()))
    }
}

pub fn read(folder: &Path) -> Result<Vec<Record>, String> {
    let path = folder.join(RUNS);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let text = String::from_utf8_lossy(&text);
    let whole = text.rfind('\n').map_or("", |end| &text[..end]);
    let mut records = whole
        .lines()
        .map(|line| {
            Record::from_line(line)
                .ok_or_else(|| format!("{} has a line that is not a run: {line}", path.display()))
        })
        .collect::<Result<Vec<Record>, String>>()?;
    records.sort_by_key(Record::key);
    records.dedup_by_key(|record| record.key());
    Ok(records)
}

fn append(file: &Mutex<File>, record: &Record) -> std::io::Result<()> {
    let mut file = file.lock().unwrap_or_else(|held| held.into_inner());
    file.write_all((record.to_line() + "\n").as_bytes())?;
    file.flush()
}

fn job_of(record: &Record) -> Job {
    Job {
        variant: record.variant.clone(),
        bot: record.bot.clone(),
        seed: record.seed,
    }
}

fn crash(job: &Job) -> Record {
    Record {
        bot: job.bot.clone(),
        variant: job.variant.clone(),
        seed: job.seed,
        result: CRASHED.to_string(),
        ..Record::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("tickora-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn jobs(seeds: u64) -> Vec<Job> {
        (0..seeds)
            .map(|seed| Job {
                variant: "all".to_string(),
                bot: "coin".to_string(),
                seed,
            })
            .collect()
    }

    fn toss(job: &Job) -> Record {
        assert!(job.seed != 13, "seed 13 breaks the rules");
        Record {
            won: job.seed.is_multiple_of(3),
            result: "tossed".to_string(),
            ticks: job.seed * 7,
            hash: job.seed.wrapping_mul(0x9e37_79b9_7f4a_7c15),
            ..crash(job)
        }
    }

    #[test]
    fn one_thread_and_six_write_the_same_file() {
        let bytes = [1, 6].map(|threads| {
            let folder = folder(&format!("threads-{threads}"));
            let campaign = Campaign::open(&folder, "a").unwrap();
            campaign.run(&jobs(60), threads, toss).unwrap();
            let bytes = fs::read(folder.join(RUNS)).unwrap();
            fs::remove_dir_all(folder).unwrap();
            bytes
        });
        assert_eq!(bytes[0], bytes[1]);
    }

    #[test]
    fn a_stopped_campaign_plays_only_what_is_missing() {
        let folder = folder("resume");
        let campaign = Campaign::open(&folder, "a").unwrap();
        campaign.run(&jobs(20), 2, toss).unwrap();
        let path = folder.join(RUNS);
        let mut text = fs::read_to_string(&path).unwrap();
        text.truncate(text.len() - 9);
        fs::write(&path, text).unwrap();
        let played = AtomicUsize::new(0);
        let records = campaign
            .run(&jobs(30), 3, |job| {
                played.fetch_add(1, Ordering::Relaxed);
                toss(job)
            })
            .unwrap();
        assert_eq!(played.into_inner(), 11);
        assert_eq!(records.len(), 30);
        assert_eq!(records[13].result, CRASHED);
        assert!(Campaign::open(&folder, "b").is_err());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_campaign_that_lost_runs_reports_nothing_until_they_are_played() {
        let folder = folder("lost");
        let campaign = Campaign::open(&folder, "a").unwrap();
        let path = folder.join(RUNS);
        let error = campaign
            .run(&jobs(10), 1, |job| {
                if job.seed == 6 {
                    fs::write(&path, "").unwrap();
                }
                toss(job)
            })
            .unwrap_err();
        assert!(error.contains("lacks 6 of 10 runs"), "{error}");
        assert_eq!(campaign.run(&jobs(10), 1, toss).unwrap().len(), 10);
        fs::remove_dir_all(folder).unwrap();
    }
}
