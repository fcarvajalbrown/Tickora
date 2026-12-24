use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tickora_editor::terminal::palette::Palette;
use tickora_editor::terminal::screen::Screen;
use tickora_editor::terminal::session::{Session, Size};
use tickora_editor::terminal::shells::{Shell, local};

const WRITTEN_BY_THE_LIBRARY: &str = "alacritty.recording";
const QUIET: Duration = Duration::from_millis(1200);
const SIZES: [[usize; 2]; 11] = [
    [80, 24],
    [120, 40],
    [40, 10],
    [100, 30],
    [99, 31],
    [60, 12],
    [150, 45],
    [30, 8],
    [81, 24],
    [110, 20],
    [97, 23],
];

fn length(folder: &Path) -> u64 {
    std::fs::metadata(folder.join(WRITTEN_BY_THE_LIBRARY)).map_or(0, |file| file.len())
}

fn wait_for_quiet(folder: &Path) {
    let mut before = length(folder);
    let mut since = Instant::now();
    while since.elapsed() < QUIET {
        std::thread::sleep(Duration::from_millis(20));
        let now = length(folder);
        if now != before {
            (before, since) = (now, Instant::now());
        }
    }
}

fn record(shell: &Shell, folder: &Path, sizes: &[[usize; 2]], line: &str, to: &Path) {
    let size = |[columns, lines]: [usize; 2]| Size::new(columns, lines);
    let _ = std::fs::remove_file(folder.join(WRITTEN_BY_THE_LIBRARY));
    let session = Session::start_recording(shell, folder, size(sizes[0]), true, || {}).unwrap();
    wait_for_quiet(folder);
    session.write(format!("{line}\r").into_bytes());
    wait_for_quiet(folder);
    let mut said = String::new();
    for next in &sizes[1..] {
        let [columns, lines] = next;
        said += &format!("{} {columns} {lines}\n", length(folder));
        session.resize(size(*next));
        wait_for_quiet(folder);
    }
    let [columns, lines] = sizes[0];
    said.insert_str(0, &format!("0 {columns} {lines}\n"));
    let bytes = std::fs::read(folder.join(WRITTEN_BY_THE_LIBRARY)).unwrap();
    std::fs::write(to.with_extension("bytes"), bytes).unwrap();
    std::fs::write(to.with_extension("sizes"), said).unwrap();
    let screen = Screen::read(&session.term().lock(), &Palette::default());
    println!("{}", screen.text());
}

fn main() {
    let mut words = std::env::args().skip(1);
    let (Some(folder), Some(name), Some(line)) = (words.next(), words.next(), words.next()) else {
        eprintln!("record_terminal FOLDER NAME LINE: runs LINE in a bare bash inside FOLDER");
        std::process::exit(2);
    };
    let to = std::path::absolute("crates/tickora-editor/tests/recordings").unwrap();
    std::fs::create_dir_all(&to).unwrap();
    let folder = PathBuf::from(folder);
    std::env::set_current_dir(&folder).unwrap();
    let shells = local();
    let is_bash = |shell: &&Shell| ["Git Bash", "bash"].contains(&shell.name.as_str());
    let found = shells.iter().find(is_bash).expect("bash is needed");
    let mut shell = Shell::new(
        "bare bash",
        &found.program,
        &["--norc", "--noprofile", "-i"],
    );
    shell.variables = vec![("PS1".to_string(), "$ ".to_string())];
    record(
        &shell,
        &folder,
        &SIZES,
        &line,
        &to.join(format!("{name}-resized")),
    );
    let last = &SIZES[SIZES.len() - 1..];
    record(
        &shell,
        &folder,
        last,
        &line,
        &to.join(format!("{name}-fresh")),
    );
}
