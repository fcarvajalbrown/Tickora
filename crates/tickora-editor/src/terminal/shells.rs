use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shell {
    pub name: String,
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub variables: Vec<(String, String)>,
    pub shows_its_programs: bool,
}

impl Shell {
    pub fn new(name: &str, program: impl Into<PathBuf>, arguments: &[&str]) -> Shell {
        Shell {
            name: name.to_string(),
            program: program.into(),
            arguments: arguments.iter().map(ToString::to_string).collect(),
            variables: Vec::new(),
            shows_its_programs: true,
        }
    }
}

#[derive(Clone, Default)]
pub struct Shells(Arc<Mutex<Vec<Shell>>>);

impl Shells {
    pub fn look_for(told: impl FnOnce() + Send + 'static) -> Shells {
        let shells = Shells::of(local());
        let found = shells.clone();
        let look = move || {
            let more = inside_linux();
            if !more.is_empty() {
                let mut all = found.0.lock().unwrap_or_else(PoisonError::into_inner);
                all.extend(more);
                drop(all);
                told();
            }
        };
        let thread = std::thread::Builder::new().name("shells".to_string());
        let _ = thread.spawn(look);
        shells
    }

    pub fn of(shells: Vec<Shell>) -> Shells {
        Shells(Arc::new(Mutex::new(shells)))
    }

    pub fn all(&self) -> Vec<Shell> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn first(&self) -> Option<Shell> {
        self.all().into_iter().next()
    }
}

fn is_there(file: &Path) -> bool {
    std::fs::symlink_metadata(file).is_ok_and(|about| !about.is_dir())
}

#[cfg(windows)]
fn on_the_path(program: &str) -> Option<PathBuf> {
    let folders = std::env::var_os("PATH")?;
    std::env::split_paths(&folders)
        .map(|folder| folder.join(program))
        .find(|file| is_there(file))
}

#[cfg(windows)]
fn first_there(files: impl IntoIterator<Item = Option<PathBuf>>) -> Option<PathBuf> {
    files.into_iter().flatten().find(|file| is_there(file))
}

#[cfg(windows)]
fn below(variable: impl AsRef<OsStr>, rest: &str) -> Option<PathBuf> {
    std::env::var_os(variable).map(|folder| PathBuf::from(folder).join(rest))
}

#[cfg(windows)]
pub fn local() -> Vec<Shell> {
    const NO_BANNER: &[&str] = &["-NoLogo"];
    let newer = first_there([
        below("ProgramFiles", r"PowerShell\7\pwsh.exe"),
        on_the_path("pwsh.exe"),
        below("LOCALAPPDATA", r"Microsoft\WindowsApps\pwsh.exe"),
    ]);
    let older = r"System32\WindowsPowerShell\v1.0\powershell.exe";
    let older = first_there([below("SystemRoot", older), on_the_path("powershell.exe")]);
    let plain = r"System32\cmd.exe";
    let plain = first_there([below("SystemRoot", plain), on_the_path("cmd.exe")]);
    let beside_git = on_the_path("git.exe")
        .and_then(|git| Some(git.parent()?.parent()?.join(r"usr\bin\bash.exe")));
    let bash = first_there([
        below("ProgramFiles", r"Git\usr\bin\bash.exe"),
        below("ProgramFiles(x86)", r"Git\usr\bin\bash.exe"),
        below("LOCALAPPDATA", r"Programs\Git\usr\bin\bash.exe"),
        beside_git,
    ]);
    let bash = bash.map(|program| Shell {
        variables: vec![
            ("MSYSTEM".to_string(), "MINGW64".to_string()),
            ("CHERE_INVOKING".to_string(), "1".to_string()),
        ],
        ..Shell::new("Git Bash", program, &["--login", "-i"])
    });
    [
        newer.map(|program| Shell::new("PowerShell 7", program, NO_BANNER)),
        older.map(|program| Shell::new("Windows PowerShell", program, NO_BANNER)),
        plain.map(|program| Shell::new("Command Prompt", program, &[])),
        bash,
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[cfg(windows)]
fn inside_linux() -> Vec<Shell> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const WITHOUT_A_WINDOW: u32 = 0x0800_0000;
    let program = below("SystemRoot", r"System32\wsl.exe").filter(|file| is_there(file));
    let Some(program) = program else {
        return Vec::new();
    };
    let listed = Command::new(&program)
        .args(["--list", "--quiet"])
        .stdin(Stdio::null())
        .creation_flags(WITHOUT_A_WINDOW)
        .output();
    match listed {
        Ok(listed) if listed.status.success() => linux_shells(&program, &listed.stdout),
        _ => Vec::new(),
    }
}

#[cfg(windows)]
fn linux_shells(program: &Path, listed: &[u8]) -> Vec<Shell> {
    const NOT_FOR_PEOPLE: &str = "docker-desktop";
    let text: Vec<u8> = listed.iter().copied().filter(|byte| *byte != 0).collect();
    String::from_utf8_lossy(&text)
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty() && !name.starts_with(NOT_FOR_PEOPLE))
        .map(|name| Shell {
            shows_its_programs: false,
            ..Shell::new(&format!("WSL: {name}"), program, &["-d", name])
        })
        .collect()
}

#[cfg(not(windows))]
fn listed_shells(listed: &str) -> impl Iterator<Item = PathBuf> {
    const HOLD_OTHER_SHELLS: [&str; 2] = ["screen", "tmux"];
    listed
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('/'))
        .map(PathBuf::from)
        .filter(|program| {
            let name = program.file_name();
            !HOLD_OTHER_SHELLS
                .iter()
                .any(|other| name == Some(OsStr::new(other)))
        })
}

#[cfg(not(windows))]
pub fn local() -> Vec<Shell> {
    let listed = std::fs::read_to_string("/etc/shells").unwrap_or_default();
    let own = std::env::var_os("SHELL").map(PathBuf::from);
    let mut shells: Vec<Shell> = Vec::new();
    for program in own.into_iter().chain(listed_shells(&listed)) {
        let Some(name) = program.file_name().map(OsStr::to_string_lossy) else {
            continue;
        };
        if is_there(&program) && shells.iter().all(|shell| shell.name != name) {
            shells.push(Shell::new(&name, &program, &[]));
        }
    }
    shells
}

#[cfg(not(windows))]
fn inside_linux() -> Vec<Shell> {
    Vec::new()
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn the_list_of_linux_systems_is_read_in_both_encodings() {
        let wide: Vec<u8> = "kali-linux\r\ndocker-desktop\r\nDebian\r\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        for listed in [&wide[..], b"kali-linux\ndocker-desktop-data\nDebian\n"] {
            let shells = linux_shells(Path::new("wsl.exe"), listed);
            let names: Vec<&str> = shells.iter().map(|shell| shell.name.as_str()).collect();
            assert_eq!(names, ["WSL: kali-linux", "WSL: Debian"]);
            assert_eq!(shells[0].arguments, ["-d", "kali-linux"]);
        }
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn programs_that_hold_other_shells_are_not_offered() {
        let listed = "# valid shells\n/bin/bash\n/usr/bin/screen\n/usr/bin/tmux\n/bin/sh\n";
        let programs: Vec<PathBuf> = listed_shells(listed).collect();
        assert_eq!(programs, ["/bin/bash", "/bin/sh"].map(PathBuf::from));
    }
}
