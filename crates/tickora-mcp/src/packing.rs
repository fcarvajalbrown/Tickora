use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const PYTHON: &str = if cfg!(windows) { "python" } else { "python3" };
const LOG_FOLDER: &str = "work/package";
const LOOKS_EVERY: Duration = Duration::from_millis(200);
const LAST_LINES: usize = 20;

pub struct Packing {
    root: PathBuf,
    program: Child,
}

fn log(root: &Path, name: &str) -> PathBuf {
    root.join(LOG_FOLDER).join(name)
}

fn last_lines(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(LAST_LINES)..].join("\n")
}

impl Packing {
    pub fn start(engine: &Path, root: &Path, jobs: Option<u32>) -> Result<Packing, String> {
        let failed = |error: std::io::Error| format!("{LOG_FOLDER} cannot be written: {error}");
        fs::create_dir_all(root.join(LOG_FOLDER)).map_err(failed)?;
        let out = File::create(log(root, "out.txt")).map_err(failed)?;
        let errors = File::create(log(root, "errors.txt")).map_err(failed)?;
        let mut command = Command::new(PYTHON);
        command
            .args(["-I", "-X", "utf8"])
            .arg(engine.join("tools/package/package.py"))
            .arg(root)
            .current_dir(root)
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(errors);
        if let Some(jobs) = jobs {
            command.args(["--jobs", &jobs.to_string()]);
        }
        let program = command
            .spawn()
            .map_err(|error| format!("Python is needed to pack a game: {PYTHON}: {error}"))?;
        Ok(Packing {
            root: root.to_path_buf(),
            program,
        })
    }

    pub fn is_of(&self, root: &Path) -> bool {
        self.root == root
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.program.try_wait(), Ok(None))
    }

    pub fn wait(&mut self, wait: Duration) -> Result<Option<(String, String)>, String> {
        let until = Instant::now() + wait;
        let ended = loop {
            let ended = self.program.try_wait();
            if let Some(ended) = ended.map_err(|error| error.to_string())? {
                break ended;
            }
            if Instant::now() >= until {
                return Ok(None);
            }
            thread::sleep(LOOKS_EVERY);
        };
        let read = |name| fs::read(log(&self.root, name)).unwrap_or_default();
        let read = |name| String::from_utf8_lossy(&read(name)).into_owned();
        if !ended.success() {
            let why = last_lines(&read("errors.txt"));
            return Err(format!(
                "the game was not packed; {LOG_FOLDER}/errors.txt ends with:\n{why}"
            ));
        }
        let told = read("out.txt");
        let archive = told.lines().next().unwrap_or_default().replace('\\', "/");
        Ok(Some((archive, told)))
    }
}
