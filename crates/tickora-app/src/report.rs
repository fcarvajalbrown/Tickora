use std::collections::VecDeque;
use std::fmt::Display;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};

pub const LOG: &str = "log.txt";

static LOG_FILE: Mutex<Option<File>> = Mutex::new(None);
static RECENT: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
const MOST_RECENT: usize = 200;

pub fn open(folder: &Path) -> Option<PathBuf> {
    let path = folder.join(LOG);
    match fs::create_dir_all(folder).and_then(|()| File::create(&path)) {
        Ok(file) => {
            *LOG_FILE.lock().unwrap_or_else(PoisonError::into_inner) = Some(file);
            Some(path)
        }
        Err(error) => {
            tell(format!("no log: cannot write {}: {error}", path.display()));
            None
        }
    }
}

#[cfg(test)]
pub(crate) fn close() {
    *LOG_FILE.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

pub fn recent(rows: usize) -> Vec<String> {
    let recent = RECENT.lock().unwrap_or_else(PoisonError::into_inner);
    let before = recent.len().saturating_sub(rows);
    recent.iter().skip(before).cloned().collect()
}

pub fn note(message: impl Display) {
    if tickora_core::console::IS_BUILT_IN {
        let mut recent = RECENT.lock().unwrap_or_else(PoisonError::into_inner);
        if recent.len() == MOST_RECENT {
            recent.pop_front();
        }
        recent.push_back(message.to_string());
    }
    let mut log = LOG_FILE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(file) = log.as_mut() {
        let _ = writeln!(file, "{message}");
    }
}

pub fn tell(message: impl Display) {
    let _ = writeln!(io::stderr(), "{message}");
    note(message);
}

pub fn no_graphics(error: impl Display) -> String {
    format!(
        "The game cannot start its graphics.\n\
         It needs a graphics card with a driver for {}. Installing the newest driver of the card \
         usually helps.\n\
         Details: {error}",
        if cfg!(windows) {
            "DirectX 12"
        } else {
            "Vulkan"
        }
    )
}

pub fn graphics_stopped(kept: &str, error: impl Display) -> String {
    format!(
        "The graphics stopped working, so the game has to close. This can happen when the graphics \
         driver restarts or is updated.\n\
         {kept}\n\
         Details: {error}"
    )
}

pub fn no_desktop(error: impl Display) -> String {
    format!(
        "The game cannot open a window. Start it from a desktop, not from a remote or text-only \
         session.\nDetails: {error}"
    )
}

pub fn answer(title: &str, text: &str) {
    let _ = writeln!(io::stdout(), "{}", text.trim_end());
    if cfg!(windows) && unread(io::stdout()) {
        show(title, text, false);
    }
}

pub fn failed(title: &str, error: &str, log: Option<&Path>) {
    tell(error);
    if !unread(io::stderr()) {
        return;
    }
    let details = log.map_or(String::new(), |path| {
        format!("\n\nThe log is in {}", path.display())
    });
    show(title, &format!("{error}{details}"), true);
}

#[cfg(windows)]
fn unread(stream: impl std::os::windows::io::AsRawHandle) -> bool {
    stream.as_raw_handle().is_null()
}

#[cfg(target_os = "linux")]
fn unread(stream: impl std::os::fd::AsRawFd) -> bool {
    let link = fs::read_link(format!("/proc/self/fd/{}", stream.as_raw_fd()));
    link.is_ok_and(|target| {
        let target = target.to_string_lossy();
        target == "/dev/null" || target.starts_with("socket:")
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
fn unread<T>(_stream: T) -> bool {
    false
}

#[cfg(windows)]
fn powershell(script: &str) -> Command {
    use std::os::windows::process::CommandExt;

    const WITHOUT_A_CONSOLE: u32 = 0x0800_0000;
    let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let shell = Path::new(&system).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut command = Command::new(shell);
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(WITHOUT_A_CONSOLE);
    command
}

#[cfg(windows)]
pub(crate) fn asked_of_the_system(script: &str) -> Option<String> {
    use std::sync::mpsc;
    use std::time::Duration;

    const PATIENCE: Duration = Duration::from_secs(20);
    let mut asked = powershell(script);
    let (answers, answered) = mpsc::channel();
    std::thread::spawn(move || answers.send(asked.output()));
    let said = answered.recv_timeout(PATIENCE).ok()?.ok()?;
    Some(String::from_utf8_lossy(&said.stdout).into_owned())
}

#[cfg(windows)]
fn show(title: &str, message: &str, wrong: bool) {
    const SCRIPT: &str = "Add-Type -AssemblyName System.Windows.Forms; \
        [void][System.Windows.Forms.MessageBox]::Show(\
        $env:TICKORA_MESSAGE, $env:TICKORA_TITLE, 'OK', $env:TICKORA_KIND)";
    let shown = powershell(SCRIPT)
        .env("TICKORA_TITLE", title)
        .env("TICKORA_KIND", if wrong { "Error" } else { "Information" })
        .env("TICKORA_MESSAGE", message)
        .status();
    if !shown.is_ok_and(|status| status.success()) {
        note("the message could not be shown on screen");
    }
}

#[cfg(not(windows))]
fn show(title: &str, message: &str, wrong: bool) {
    let ways: [(&str, &[&str]); 3] = [
        (
            "zenity",
            &[
                if wrong { "--error" } else { "--info" },
                "--no-markup",
                "--title",
                title,
                "--text",
                message,
            ],
        ),
        (
            "kdialog",
            &[
                "--title",
                title,
                if wrong { "--error" } else { "--msgbox" },
                message,
            ],
        ),
        ("xmessage", &[message]),
    ];
    let shown = ways
        .iter()
        .any(|(program, arguments)| Command::new(program).args(*arguments).status().is_ok());
    if !shown {
        note("the message could not be shown on screen");
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::MutexGuard;

    use super::*;

    static ONE_LOG_AT_A_TIME: Mutex<()> = Mutex::new(());

    pub(crate) fn alone_with_the_log() -> MutexGuard<'static, ()> {
        ONE_LOG_AT_A_TIME
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    #[test]
    fn what_is_told_is_in_the_log_and_a_new_run_starts_it_again() {
        let _alone = alone_with_the_log();
        let folder = std::env::temp_dir().join(format!("tickora-app-log-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let path = open(&folder).unwrap();
        tell("the first run");
        open(&folder).unwrap();
        tell("the second run");
        note(no_graphics("no adapter"));
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("the first run"));
        let (_, after) = text.split_once("the second run\n").unwrap();
        assert!(after.contains("The game cannot start its graphics."));
        assert!(after.contains("Details: no adapter\n"));
        close();
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_game_that_loses_its_graphics_says_what_happened_and_what_was_kept() {
        let said = graphics_stopped("Your game was saved.", "the surface is gone");
        assert!(said.starts_with("The graphics stopped working"), "{said}");
        assert!(said.contains("\nYour game was saved.\n"), "{said}");
        assert!(said.ends_with("Details: the surface is gone"), "{said}");
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn only_a_stream_that_goes_nowhere_is_unread() {
        assert!(unread(File::open("/dev/null").unwrap()));
        assert!(!unread(File::open("/proc/self/exe").unwrap()));
    }
}
