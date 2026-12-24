#![cfg(windows)]

use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::{Duration, Instant};

use tickora_editor::terminal::palette::Palette;
use tickora_editor::terminal::screen::Screen;
use tickora_editor::terminal::session::{Session, Size};
use tickora_editor::terminal::shells::local;

const WITHOUT_A_WINDOW: u32 = 0x0800_0000;
const PATIENCE: Duration = Duration::from_secs(60);

fn below_this_test() -> Vec<String> {
    let this = std::process::id();
    let ask = format!(
        "Get-CimInstance Win32_Process -Filter 'ParentProcessId={this}' | \
         Where-Object ProcessId -ne $PID | ForEach-Object Name"
    );
    let told = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &ask])
        .creation_flags(WITHOUT_A_WINDOW)
        .output()
        .unwrap();
    let told = String::from_utf8_lossy(&told.stdout).into_owned();
    let names = told.lines().map(str::trim).filter(|name| !name.is_empty());
    names.map(str::to_string).collect()
}

fn is_alive(process: u32) -> bool {
    let told = Command::new("tasklist.exe")
        .args(["/NH", "/FO", "CSV", "/FI", &format!("PID eq {process}")])
        .creation_flags(WITHOUT_A_WINDOW)
        .output()
        .unwrap();
    String::from_utf8_lossy(&told.stdout).contains(&format!("\"{process}\""))
}

fn told(session: &Session) -> String {
    let screen = Screen::read(&session.term().lock(), &Palette::default());
    let (name, all) = (&session.shell().name, session.processes());
    format!("{name} with {all:?} shows\n{}", screen.text().trim_end())
}

#[test]
fn no_process_is_left_after_closing() {
    let folder = std::env::temp_dir();
    let mut sessions = Vec::new();
    for shell in local() {
        let session = Session::start(&shell, &folder, Size::new(80, 24), || {}).unwrap();
        session.write(b"ping -n 500 127.0.0.1\r".to_vec());
        sessions.push(session);
    }
    let start = Instant::now();
    while !sessions.iter().all(Session::runs_a_program) {
        let is_late = start.elapsed() > PATIENCE;
        let late = sessions
            .iter()
            .filter(|one| is_late && !one.runs_a_program());
        let late: Vec<String> = late.map(told).collect();
        assert!(late.is_empty(), "ping did not start: {}", late.join("\n"));
        std::thread::sleep(Duration::from_millis(50));
    }
    let processes: Vec<u32> = sessions.iter().flat_map(Session::processes).collect();
    assert!(processes.len() >= 2 * sessions.len(), "{processes:?}");
    assert!(!below_this_test().is_empty());
    for session in &mut sessions {
        session.end();
        assert!(session.wait_until_gone(PATIENCE));
    }
    std::thread::sleep(Duration::from_millis(500));
    let left: Vec<u32> = processes.into_iter().filter(|id| is_alive(*id)).collect();
    assert!(left.is_empty(), "{left:?} still run");
    assert_eq!(below_this_test(), Vec::<String>::new());
}
