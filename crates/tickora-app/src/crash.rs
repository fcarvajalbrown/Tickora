use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use tickora_render::AdapterInfo;

use crate::report::LOG;
use crate::session::sidecar;

pub const FOLDER: &str = "crashes";
pub const COMPUTER: &str = "computer.txt";
pub const SESSION: &str = "session.tkil";
const SOMEBODY: &str = "~";
const HOMES: [&str; 2] = ["users", "home"];
const NAMED_BY: [&str; 3] = ["USERNAME", "USER", "LOGNAME"];
const HOME_IN: [&str; 2] = ["USERPROFILE", "HOME"];
const SHORTEST_NAME: usize = 2;
const KIB_IN_A_GIB: f64 = 1_048_576.0;
const UNKNOWN: &str = "unknown";

thread_local! {
    static GRAPHICS: RefCell<Option<AdapterInfo>> = const { RefCell::new(None) };
    static RECORDED: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Computer {
    system: Option<String>,
    processor: Option<String>,
    memory_kib: Option<(f64, f64)>,
}

pub(crate) fn drawn_by(info: &AdapterInfo) {
    GRAPHICS.set(Some(info.clone()));
}

pub(crate) fn recorded_to(path: &Path) {
    RECORDED.set(Some(path.to_path_buf()));
}

pub fn keep(data: &Path, game: &str, error: &str, unix_seconds: u64) -> Result<PathBuf, String> {
    let names = names_of_the_user();
    let folder = new_folder(&data.join(FOLDER), unix_seconds)?;
    let write = |name: &str, bytes: &[u8]| {
        let path = folder.join(name);
        fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))
    };
    let log = fs::read(data.join(LOG)).unwrap_or_default();
    let log = format!("{}{error}\n", String::from_utf8_lossy(&log));
    write(LOG, without_names(&log, &names).as_bytes())?;
    let recorded = RECORDED.with_borrow(Clone::clone);
    let session = recorded.and_then(|path| {
        let inputs = fs::read(&path).ok()?;
        Some((inputs, fs::read_to_string(sidecar(&path)).ok()?))
    });
    if let Some((inputs, summary)) = session {
        write(SESSION, &inputs)?;
        let summary = without_names(&summary, &names);
        let beside = sidecar(Path::new(SESSION));
        write(&beside.to_string_lossy(), summary.as_bytes())?;
    }
    let about = GRAPHICS.with_borrow(|graphics| described(game, graphics.as_ref(), &computer()));
    write(COMPUTER, without_names(&about, &names).as_bytes())?;
    Ok(folder)
}

fn new_folder(inside: &Path, unix_seconds: u64) -> Result<PathBuf, String> {
    let mut number = unix_seconds;
    while inside.join(number.to_string()).exists() {
        number += 1;
    }
    let folder = inside.join(number.to_string());
    fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    Ok(folder)
}

fn described(game: &str, graphics: Option<&AdapterInfo>, computer: &Computer) -> String {
    let known = |text: Option<&str>| {
        let text = text.map(str::trim).filter(|text| !text.is_empty());
        text.unwrap_or(UNKNOWN).to_string()
    };
    let card = graphics.map(|it| format!("{} ({}, {})", it.name, it.backend, it.device_type));
    let memory = computer.memory_kib.map(|(whole, free)| {
        let [whole, free] = [whole, free].map(|kib| kib / KIB_IN_A_GIB);
        format!("{whole:.1} GB, {free:.1} GB free")
    });
    let lines = [
        ("game", game.to_string()),
        ("engine", format!("Tickora {}", env!("CARGO_PKG_VERSION"))),
        ("graphics card", known(card.as_deref())),
        ("driver", known(graphics.map(|it| it.driver.as_str()))),
        ("system", known(computer.system.as_deref())),
        ("processor", known(computer.processor.as_deref())),
        ("memory", known(memory.as_deref())),
    ];
    lines
        .map(|(name, value)| format!("{name}: {value}\n"))
        .concat()
}

fn names_of_the_user() -> Vec<String> {
    let said = NAMED_BY.iter().filter_map(|name| std::env::var(name).ok());
    let homes = HOME_IN.iter().filter_map(|name| std::env::var(name).ok());
    let last = |home: String| {
        let name = Path::new(&home).file_name()?;
        Some(name.to_string_lossy().into_owned())
    };
    said.chain(homes.filter_map(last))
        .filter(|name| name.chars().count() >= SHORTEST_NAME)
        .collect()
}

fn length_of_a_name(part: &str, names: &[String], is_in_a_home: bool) -> usize {
    if is_in_a_home {
        let ends = |letter: char| "\"\u{27}:<>|\r\n".contains(letter);
        return part.find(ends).unwrap_or(part.len());
    }
    let is_the_name = |name: &&String| {
        let start = part.get(..name.len());
        let next = part.get(name.len()..).and_then(|rest| rest.chars().next());
        start.is_some_and(|start| start.eq_ignore_ascii_case(name))
            && next.is_none_or(|next| !next.is_alphanumeric())
    };
    names.iter().find(is_the_name).map_or(0, String::len)
}

fn without_names(text: &str, names: &[String]) -> String {
    let mut clean = String::with_capacity(text.len());
    let (mut is_in_a_path, mut is_in_a_home) = (false, false);
    for piece in text.split_inclusive(['\\', '/']) {
        let part = piece.trim_end_matches(['\\', '/']);
        let length = if is_in_a_path {
            length_of_a_name(part, names, is_in_a_home)
        } else {
            0
        };
        if length > 0 {
            clean += SOMEBODY;
        }
        clean += &piece[length..];
        if !part.is_empty() {
            is_in_a_home = HOMES.iter().any(|home| part.eq_ignore_ascii_case(home));
        }
        is_in_a_path = true;
    }
    clean
}

fn two_numbers(text: &str) -> Option<(f64, f64)> {
    let mut numbers = text.split_whitespace().map(str::parse::<f64>);
    Some((numbers.next()?.ok()?, numbers.next()?.ok()?))
}

#[cfg(windows)]
fn computer() -> Computer {
    const SCRIPT: &str = "$o = Get-CimInstance Win32_OperatingSystem; \
        $p = @(Get-CimInstance Win32_Processor)[0]; \
        $o.Caption + ' ' + $o.Version; $p.Name; \
        [string]$o.TotalVisibleMemorySize + ' ' + [string]$o.FreePhysicalMemory";
    let said = crate::report::asked_of_the_system(SCRIPT).unwrap_or_default();
    let mut lines = said.lines().map(str::to_string);
    Computer {
        system: lines.next(),
        processor: lines.next(),
        memory_kib: lines.next().as_deref().and_then(two_numbers),
    }
}

#[cfg(not(windows))]
fn computer() -> Computer {
    let read = |path: &str| fs::read_to_string(path).unwrap_or_default();
    let after = |text: &str, name: &str, sign: char| {
        let mut lines = text.lines().filter_map(|line| line.split_once(sign));
        let found = lines.find(|(known, _)| known.trim() == name);
        found.map(|(_, value)| value.trim().trim_matches('"').to_string())
    };
    let system = after(&read("/etc/os-release"), "PRETTY_NAME", '=');
    let kernel = read("/proc/sys/kernel/osrelease");
    let memory = read("/proc/meminfo");
    let kib = |name: &str| Some(after(&memory, name, ':')?.replace("kB", ""));
    let memory = kib("MemTotal").zip(kib("MemAvailable"));
    Computer {
        system: system.map(|system| format!("{system} {}", kernel.trim())),
        processor: after(&read("/proc/cpuinfo"), "model name", ':'),
        memory_kib: memory.and_then(|(whole, free)| two_numbers(&format!("{whole} {free}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Vec<String> {
        vec!["Ana Rojas".to_string(), "arojas".to_string()]
    }

    #[test]
    fn no_path_keeps_the_name_of_the_user() {
        for (text, wanted) in [
            (
                r"session C:\Users\Ana Rojas\AppData\Local\1.tkil",
                r"session C:\Users\~\AppData\Local\1.tkil",
            ),
            (
                r#"cannot read "C:\\Users\\Somebody Else\\x.txt""#,
                r#"cannot read "C:\\Users\\~\\x.txt""#,
            ),
            ("at /home/builder/x.rs:3", "at /home/~/x.rs:3"),
            ("/home/arojas: is full", "/home/~: is full"),
            (r"D:\games\AROJAS\saves", r"D:\games\~\saves"),
            ("/mnt/arojas\nnext", "/mnt/~\nnext"),
            ("/mnt/arojas2/x", "/mnt/arojas2/x"),
            ("a door/window by arojas", "a door/window by arojas"),
        ] {
            assert_eq!(without_names(text, &names()), wanted);
        }
    }

    #[test]
    fn a_crash_leaves_one_folder_with_the_log_the_session_and_the_computer() {
        let data = std::env::temp_dir().join(format!("tickora-crash-{}", std::process::id()));
        let _ = fs::remove_dir_all(&data);
        let session = data.join("sessions").join("5.tkil");
        fs::create_dir_all(session.parent().unwrap()).unwrap();
        fs::write(&session, [1, 2, 3]).unwrap();
        fs::write(sidecar(&session), "seed=5\nbroke=/home/arojas/x\n").unwrap();
        fs::write(data.join(LOG), "read /home/arojas/settings.txt\n").unwrap();
        recorded_to(&session);
        drawn_by(&AdapterInfo {
            name: "A Card".to_string(),
            backend: "vulkan".to_string(),
            device_type: "discrete".to_string(),
            driver: "driver 1.2".to_string(),
        });
        let folder = keep(&data, "toy", "it broke", 7).unwrap();
        assert_eq!(folder, data.join(FOLDER).join("7"));
        let read = |name: &str| fs::read_to_string(folder.join(name)).unwrap();
        assert_eq!(read(LOG), "read /home/~/settings.txt\nit broke\n");
        assert_eq!(read("session.txt"), "seed=5\nbroke=/home/~/x\n");
        assert_eq!(fs::read(folder.join(SESSION)).unwrap(), [1, 2, 3]);
        let about = read(COMPUTER);
        assert!(about.contains("graphics card: A Card (vulkan, discrete)\n"));
        assert!(about.contains("driver: driver 1.2\n"), "{about}");
        for name in ["system", "processor", "memory"] {
            let line = about.lines().find(|line| line.starts_with(name)).unwrap();
            assert!(!line.ends_with(UNKNOWN), "{about}");
        }
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 4);
        let next = keep(&data, "toy", "", 7).unwrap();
        assert_eq!(next, data.join(FOLDER).join("8"));
        fs::remove_dir_all(&data).unwrap();
    }
}
