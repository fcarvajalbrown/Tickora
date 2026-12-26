use std::time::{Duration, Instant};

use tickora_editor::terminal::palette::Palette;
use tickora_editor::terminal::screen::Screen;
use tickora_editor::terminal::session::{Session, Size};
use tickora_editor::terminal::shells::local;

const VIM: &str =
    "vim -n -u NONE -N --cmd 'set shortmess+=F' +'set ruler laststatus=2 number' story.txt\r";
const SIZES: [(usize, usize); 10] = [
    (120, 40),
    (40, 10),
    (100, 30),
    (99, 31),
    (60, 12),
    (150, 45),
    (30, 8),
    (81, 24),
    (110, 20),
    (97, 23),
];

fn seen(session: &Session) -> Screen {
    Screen::read(&session.term().lock(), &Palette::default())
}

fn wait_for(session: &Session, words: &[&str]) {
    let start = Instant::now();
    loop {
        let text = seen(session).text();
        if words.iter().all(|word| text.contains(word)) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "only\n{text}");
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn watch(what: &str, sessions: [&Session; 2], time: Duration) {
    let start = Instant::now();
    let mut before = [seen(sessions[0]), seen(sessions[1])];
    let mut torn = 0;
    println!(
        "{what}: at first cursors {:?} {:?}, equal {}",
        before[0].cursor.map(|at| (at.line, at.column)),
        before[1].cursor.map(|at| (at.line, at.column)),
        before[0] == before[1]
    );
    while start.elapsed() < time {
        let now = [seen(sessions[0]), seen(sessions[1])];
        if before[0] == before[1] && now[0].cells == now[1].cells && now[0].cursor != now[1].cursor
        {
            torn += 1;
        }
        for (side, name) in ["resized", "fresh"].iter().enumerate() {
            if now[side].cursor != before[side].cursor {
                println!(
                    "{what}: {:7.1} ms {name} cursor {:?}, cells changed {}",
                    start.elapsed().as_secs_f64() * 1000.0,
                    now[side].cursor.map(|at| (at.line, at.column)),
                    now[side].cells != before[side].cells
                );
            }
        }
        before = now;
    }
    println!("{what}: equal, then only the cursor differs: {torn}");
}

fn main() {
    let folder = std::env::current_dir().unwrap();
    let lines: String = (1..=300)
        .map(|line| format!("{line} the lamp in the mine goes out and the cart rolls on\n"))
        .collect();
    std::fs::write("story.txt", lines).unwrap();
    let shells = local();
    let shell = shells.iter().find(|shell| shell.name == "Git Bash").unwrap();
    let open = |size: Size| {
        let session = Session::start(shell, &folder, size, || {}).unwrap();
        wait_for(&session, &["$"]);
        session.write(VIM.as_bytes().to_vec());
        wait_for(&session, &["1 the lamp", "story.txt", "Top"]);
        session
    };
    let resized = open(Size::new(80, 24));
    for (columns, lines) in SIZES {
        resized.resize(Size::new(columns, lines));
        std::thread::sleep(Duration::from_millis(40));
    }
    let fresh = open(Size::new(97, 23));
    watch("opened", [&resized, &fresh], Duration::from_millis(1500));
    for session in [&resized, &fresh] {
        session.write(b"\x1b".to_vec());
    }
    watch("escape", [&resized, &fresh], Duration::from_millis(2500));
}
