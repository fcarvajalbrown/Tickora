use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use tickora_assets::set::BLENDER_ENDING;
use tickora_assets::{AssetSource, Folder, made_by_blender, read_model};
use tickora_core::path::AssetPath;
use tickora_level::AssetFile;

pub const NAMED_BY: &str = "TICKORA_BLENDER";
pub const HOW_TO_GET_IT: &str = "Blender is not found on this computer. Install it from blender.org, which is free, or export the model from Blender as GLB";
const TIME_LIMIT: Duration = Duration::from_secs(300);
const LOOKS_EVERY: Duration = Duration::from_millis(50);
const LARGEST_MADE: u64 = 512 * 1024 * 1024;
const SCRIPT_FILE: &str = "export.py";
const LOG_FILE: &str = "blender.txt";
const MADE_FILE: &str = "made.glb";
const LONGEST_REASON: usize = 300;
const EXPORT: &str = "import os
import sys
import threading
import time

import bpy


def leave_with(parent):
    while os.getppid() == parent:
        time.sleep(1)
    os._exit(3)


threading.Thread(target=leave_with, args=(os.getppid(),), daemon=True).start()
made = sys.argv[sys.argv.index('--') + 1]
bpy.ops.export_scene.gltf(filepath=made, export_format='GLB', export_yup=True, export_apply=True)
";

static MADE: AtomicU32 = AtomicU32::new(0);

type Stamp = (u64, Option<SystemTime>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Working,
    Failed(String),
}

struct Work {
    source: AssetPath,
    stamp: Stamp,
    stops: Arc<AtomicBool>,
    answer: Receiver<Result<(), String>>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    Made(AssetPath),
    Failed(String),
}

#[derive(Default)]
pub struct Blender {
    program: Option<PathBuf>,
    is_told_where: bool,
    time_limit: Option<Duration>,
    work: Option<Work>,
    failed: BTreeMap<AssetPath, (Stamp, String)>,
    made: BTreeMap<AssetPath, Stamp>,
}

fn version(folder: &Path) -> Vec<u32> {
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let parts = name.split(|letter: char| !letter.is_ascii_digit());
    parts.filter_map(|part| part.parse().ok()).collect()
}

fn newest_in(folder: &Path, program: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(folder).ok()?.flatten();
    let folders = entries.map(|entry| entry.path());
    let found = folders.filter(|path| path.join(program).is_file());
    found
        .max_by_key(|path| version(path))
        .map(|path| path.join(program))
}

pub fn find() -> Option<PathBuf> {
    if let Some(told) = std::env::var_os(NAMED_BY) {
        return Some(PathBuf::from(told)).filter(|path| path.is_file());
    }
    let program = format!("blender{}", std::env::consts::EXE_SUFFIX);
    let on_the_path = std::env::var_os("PATH").unwrap_or_default();
    let mut on_the_path = std::env::split_paths(&on_the_path).map(|folder| folder.join(&program));
    if let Some(found) = on_the_path.find(|path| path.is_file()) {
        return Some(found);
    }
    if cfg!(windows) {
        let roots = ["ProgramFiles", "ProgramFiles(x86)"];
        let roots = roots.into_iter().filter_map(std::env::var_os);
        let roots: Vec<PathBuf> = roots.map(PathBuf::from).collect();
        let installed = roots
            .iter()
            .find_map(|root| newest_in(&root.join("Blender Foundation"), &program));
        return installed.or_else(|| {
            let from_steam = |root: &PathBuf| root.join("Steam/steamapps/common/Blender");
            let mut found = roots.iter().map(|root| from_steam(root).join(&program));
            found.find(|path| path.is_file())
        });
    }
    let known = ["/usr/bin", "/usr/local/bin", "/snap/bin"];
    let mut known = known.into_iter().map(|it| Path::new(it).join(&program));
    known.find(|path| path.is_file()).or_else(|| {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        newest_in(Path::new("/opt"), &program).or_else(|| newest_in(&home, &program))
    })
}

pub fn arguments(source: &Path, script: &Path, made: &Path) -> Vec<OsString> {
    let before = ["--background", "--factory-startup", "--disable-autoexec"];
    let mut all: Vec<OsString> = before.map(OsString::from).into();
    all.push("-noaudio".into());
    all.push(source.into());
    all.extend(["--python-exit-code", "1", "--python"].map(OsString::from));
    all.push(script.into());
    all.push("--".into());
    all.push(made.into());
    all
}

#[cfg(windows)]
fn out_of_the_way(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    const WITHOUT_A_CONSOLE: u32 = 0x0800_0000;
    const BELOW_NORMAL: u32 = 0x0000_4000;
    command.creation_flags(WITHOUT_A_CONSOLE | BELOW_NORMAL);
}

#[cfg(not(windows))]
fn out_of_the_way(_: &mut Command) {}

#[cfg(windows)]
fn leash(child: &Child) -> Option<win32job::Job> {
    use std::os::windows::io::AsRawHandle;

    let mut limits = win32job::ExtendedLimitInfo::new();
    limits.limit_kill_on_job_close();
    let job = win32job::Job::create_with_limit_info(&limits).ok()?;
    job.assign_process(child.as_raw_handle() as isize).ok()?;
    Some(job)
}

#[cfg(not(windows))]
fn leash(_: &Child) -> Option<()> {
    None
}

struct Bench(PathBuf);

impl Bench {
    fn new() -> std::io::Result<Bench> {
        let number = MADE.fetch_add(1, Ordering::Relaxed);
        let name = format!("tickora-blender-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder)?;
        Ok(Bench(folder))
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn last_words(&self) -> String {
        let log = fs::read(self.file(LOG_FILE)).unwrap_or_default();
        let log = String::from_utf8_lossy(&log);
        let lines = log.lines().map(str::trim);
        let mut lines = lines.filter(|line| !line.is_empty() && *line != "Blender quit");
        let words = lines.next_back().unwrap_or("it gave no reason");
        words.chars().take(LONGEST_REASON).collect()
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Order {
    program: PathBuf,
    root: PathBuf,
    source: AssetPath,
    made: AssetPath,
    time_limit: Duration,
    stops: Arc<AtomicBool>,
}

impl Order {
    fn carry_out(&self) -> Result<(), String> {
        let began = SystemTime::now();
        let failed = |error: std::io::Error| format!("a folder for it cannot be made: {error}");
        let bench = Bench::new().map_err(failed)?;
        fs::write(bench.file(SCRIPT_FILE), EXPORT).map_err(failed)?;
        self.run(&bench)?;
        let made = bench.file(MADE_FILE);
        let length = fs::metadata(&made).map(|about| about.len());
        match length {
            Err(_) => return Err(format!("no model came out: {}", bench.last_words())),
            Ok(length) if length > LARGEST_MADE => {
                return Err(format!("the model has {} MB, too many", length >> 20));
            }
            Ok(_) => {}
        }
        self.check(&bench)?;
        let to = self.root.join(self.made.as_str());
        let failed = |error: std::io::Error| format!("{} cannot be written: {error}", self.made);
        let fresh = to.with_extension(format!("glb-{}", std::process::id()));
        let written = fs::copy(&made, &fresh)
            .and_then(|_| {
                File::options()
                    .write(true)
                    .open(&fresh)?
                    .set_modified(began)
            })
            .and_then(|()| fs::rename(&fresh, &to));
        if written.is_err() {
            let _ = fs::remove_file(&fresh);
        }
        written.map_err(failed)
    }

    fn check(&self, bench: &Bench) -> Result<(), String> {
        let folder = Folder::open(&bench.0).map_err(|error| error.to_string())?;
        let file = AssetPath::new(MADE_FILE)?;
        let bytes = folder.read(&file).map_err(|error| error.to_string())?;
        let read = read_model(&folder, MADE_FILE, &file, &bytes);
        let read = read.map_err(|error| format!("what came out cannot be read: {error}"))?;
        if read.mesh.primitives.is_empty() && read.moving.is_none() {
            return Err("it holds nothing to draw".to_string());
        }
        Ok(())
    }

    fn run(&self, bench: &Bench) -> Result<(), String> {
        let failed = |error: std::io::Error| {
            format!("{} cannot be started: {error}", self.program.display())
        };
        let log = File::create(bench.file(LOG_FILE)).map_err(failed)?;
        let source = self.root.join(self.source.as_str());
        let mut command = Command::new(&self.program);
        command
            .args(arguments(
                &source,
                &bench.file(SCRIPT_FILE),
                &bench.file(MADE_FILE),
            ))
            .current_dir(&bench.0)
            .stdin(Stdio::null())
            .stdout(log.try_clone().map_err(failed)?)
            .stderr(log);
        out_of_the_way(&mut command);
        let mut child = Running(command.spawn().map_err(failed)?);
        let _held = leash(&child.0);
        let until = Instant::now() + self.time_limit;
        loop {
            if let Some(ended) = child.0.try_wait().map_err(failed)? {
                if ended.success() {
                    return Ok(());
                }
                return Err(format!("Blender stopped: {}", bench.last_words()));
            }
            if self.stops.load(Ordering::Relaxed) {
                return Err("it was stopped".to_string());
            }
            if Instant::now() >= until {
                let seconds = self.time_limit.as_secs();
                return Err(format!("Blender was stopped after {seconds} s"));
            }
            thread::sleep(LOOKS_EVERY);
        }
    }
}

impl Work {
    fn begin(order: Order, stamp: Stamp, wakes: impl FnOnce() + Send + 'static) -> Work {
        let (tells, answer) = mpsc::channel();
        let (source, stops) = (order.source.clone(), order.stops.clone());
        let thread = thread::spawn(move || {
            let done = order.carry_out();
            let _ = tells.send(done);
            wakes();
        });
        Work {
            source,
            stamp,
            stops,
            answer,
            thread: Some(thread),
        }
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        self.stops.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn is_newer(source: &AssetFile, made: Option<&AssetFile>) -> bool {
    made.is_none_or(|made| source.changed > made.changed)
}

fn blender_files(root: &Path, files: &[AssetFile]) -> Vec<(AssetPath, AssetPath, Stamp)> {
    let mut wanted = Vec::new();
    let found = |path: &Path| {
        let at = files.binary_search_by(|file| file.path.as_path().cmp(path));
        at.ok().map(|at| &files[at])
    };
    for file in files {
        let is_blender = file
            .path
            .extension()
            .is_some_and(|ending| ending.eq_ignore_ascii_case(BLENDER_ENDING));
        let inside = file.path.strip_prefix(root).ok().filter(|_| is_blender);
        let parts: Option<Vec<&str>> =
            inside.and_then(|inside| inside.iter().map(|part| part.to_str()).collect());
        let source = parts.and_then(|parts| AssetPath::new(&parts.join("/")).ok());
        let Some(source) = source.filter(|it| it.as_str().starts_with("assets/meshes/")) else {
            continue;
        };
        let Some(made) = made_by_blender(&source) else {
            continue;
        };
        let mut there = file.path.clone().into_os_string();
        there.push(".glb");
        if is_newer(file, found(Path::new(&there))) {
            wanted.push((source, made, (file.bytes, file.changed)));
        }
    }
    wanted
}

impl Blender {
    pub fn with_program(program: Option<PathBuf>) -> Blender {
        Blender {
            program,
            is_told_where: true,
            ..Blender::default()
        }
    }

    pub fn ending_after(mut self, limit: Duration) -> Blender {
        self.time_limit = Some(limit);
        self
    }

    pub fn state(&self, source: &AssetPath) -> Option<State> {
        if self
            .work
            .as_ref()
            .is_some_and(|work| work.source == *source)
        {
            return Some(State::Working);
        }
        let (_, reason) = self.failed.get(source)?;
        Some(State::Failed(reason.clone()))
    }

    pub fn is_working(&self) -> bool {
        self.work.is_some()
    }

    pub fn working_on(&self) -> Option<&AssetPath> {
        self.work.as_ref().map(|work| &work.source)
    }

    pub fn try_again(&mut self, source: &AssetPath) {
        self.failed.remove(source);
    }

    pub fn forget_project(&mut self) {
        self.work = None;
        self.failed.clear();
        self.made.clear();
    }

    fn finish(&mut self) -> Option<News> {
        let work = self.work.as_ref()?;
        let done = match work.answer.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("its helper stopped".to_string()),
            Ok(done) => done,
        };
        let work = self.work.take()?;
        let source = work.source.clone();
        Some(match done {
            Ok(()) => {
                self.failed.remove(&source);
                self.made.insert(source.clone(), work.stamp);
                News::Made(source)
            }
            Err(reason) => {
                let told = format!("{source} is not made into a model: {reason}");
                self.failed.insert(source, (work.stamp, reason));
                News::Failed(told)
            }
        })
    }

    pub fn tend(
        &mut self,
        root: &Path,
        files: &[AssetFile],
        wakes: impl FnOnce() + Send + 'static,
    ) -> Option<News> {
        if self.work.is_some() {
            return self.finish();
        }
        let wanted = blender_files(root, files);
        let is_wanted = |source: &AssetPath, stamp: &Stamp| {
            let mut wanted = wanted.iter();
            wanted.any(|(known, _, now)| known == source && now == stamp)
        };
        self.failed
            .retain(|source, (stamp, _)| is_wanted(source, stamp));
        self.made.retain(|source, stamp| is_wanted(source, stamp));
        let is_known = |it: &AssetPath| self.failed.contains_key(it) || self.made.contains_key(it);
        let (source, made, stamp) = wanted.iter().find(|(it, ..)| !is_known(it))?.clone();
        if self.program.is_none() && !self.is_told_where {
            self.program = find();
        }
        let Some(program) = self.program.clone().filter(|path| path.is_file()) else {
            self.program = self.program.take().filter(|_| self.is_told_where);
            self.failed
                .insert(source.clone(), (stamp, HOW_TO_GET_IT.to_string()));
            return Some(News::Failed(format!("{source}: {HOW_TO_GET_IT}")));
        };
        let order = Order {
            program,
            root: root.to_path_buf(),
            source,
            made,
            time_limit: self.time_limit.unwrap_or(TIME_LIMIT),
            stops: Arc::new(AtomicBool::new(false)),
        };
        self.work = Some(Work::begin(order, stamp, wakes));
        None
    }
}
