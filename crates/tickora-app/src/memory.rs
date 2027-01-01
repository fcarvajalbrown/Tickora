use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

const PAUSE: Duration = Duration::from_secs(2);

pub(crate) fn watched() -> Arc<Mutex<Option<u64>>> {
    let megabytes = Arc::new(Mutex::new(None));
    let watched: Weak<Mutex<Option<u64>>> = Arc::downgrade(&megabytes);
    std::thread::spawn(move || {
        while let Some(megabytes) = watched.upgrade() {
            let now = in_use();
            *megabytes.lock().unwrap_or_else(PoisonError::into_inner) = now;
            drop(megabytes);
            std::thread::sleep(PAUSE);
        }
    });
    megabytes
}

#[cfg(windows)]
fn in_use() -> Option<u64> {
    use std::os::windows::process::CommandExt;

    const WITHOUT_A_CONSOLE: u32 = 0x0800_0000;
    let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let program = std::path::Path::new(&system).join(r"System32\tasklist.exe");
    let mut asked = std::process::Command::new(program);
    let filter = format!("PID eq {}", std::process::id());
    asked.args(["/FI", &filter, "/FO", "CSV", "/NH"]);
    let said = asked.creation_flags(WITHOUT_A_CONSOLE).output().ok()?;
    kilobytes_listed(&String::from_utf8_lossy(&said.stdout)).map(|it| it / 1024)
}

#[cfg(any(windows, test))]
fn kilobytes_listed(row: &str) -> Option<u64> {
    let last = row.trim().trim_end_matches('"').rsplit('"').next()?;
    let digits: String = last.chars().filter(char::is_ascii_digit).collect();
    digits.parse().ok()
}

#[cfg(target_os = "linux")]
fn in_use() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let row = status.lines().find_map(|row| row.strip_prefix("VmRSS:"))?;
    let kilobytes: u64 = row.split_whitespace().next()?.parse().ok()?;
    Some(kilobytes / 1024)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn in_use() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_is_read_from_a_list_in_any_language() {
        let row = "\"game.exe\",\"4711\",\"Console\",\"1\",\"123.456 KB\"\r\n";
        assert_eq!(kilobytes_listed(row), Some(123_456));
        assert_eq!(kilobytes_listed("INFO: no tasks"), None);
    }

    #[test]
    #[cfg(any(windows, target_os = "linux"))]
    fn this_program_uses_some_memory() {
        assert!(in_use().is_some_and(|megabytes| megabytes > 0));
    }
}
