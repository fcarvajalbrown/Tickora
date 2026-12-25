use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tickora_editor::terminal::palette::Palette;
use tickora_editor::terminal::screen::Screen;
use tickora_editor::terminal::session::{Session, Size};
use tickora_editor::terminal::shells::{Shell, local};

const VIM: &str =
    "vim -n -u NONE -N --cmd 'set shortmess+=F' +'set ruler laststatus=2 number' story.txt\r";
const SIZES: &str = "120x40,40x10,100x30,99x31,60x12,150x45,30x8,81x24,110x20,97x23";
const HELP: &str = "resize_probe OUT [gap=40] [settle=0] [patience=20] [sizes=120x40,40x10] \
    [keys=1] [program=vim] [logs=0] [neighbour=none|spins|asks]: starts vim, signals (perl of Git Bash or bash) or events (a plain \
    Windows program), changes the size, and says how it ended. \
    0 good, 10 vim answers but its picture is wrong, 11 vim runs and does not answer, \
    12 vim is gone, 13 it never started, 20 signals or events: the last size was never told, 21 it was told after a key.";

struct Wanted {
    out: PathBuf,
    gap: Duration,
    settle: Duration,
    patience: Duration,
    sizes: Vec<Size>,
    keys: bool,
    program: String,
    logs: bool,
    neighbour: String,
}

fn sizes(text: &str) -> Vec<Size> {
    text.split(',')
        .map(|size| {
            let (columns, lines) = size.split_once('x').expect(HELP);
            Size::new(columns.parse().expect(HELP), lines.parse().expect(HELP))
        })
        .collect()
}

fn wanted() -> Wanted {
    let mut words = std::env::args().skip(1);
    let out = PathBuf::from(words.next().expect(HELP));
    let mut wanted = Wanted {
        out,
        gap: Duration::from_millis(40),
        settle: Duration::ZERO,
        patience: Duration::from_secs(20),
        sizes: sizes(SIZES),
        keys: true,
        program: "vim".to_string(),
        logs: false,
        neighbour: "none".to_string(),
    };
    for word in words {
        let (name, value) = word.split_once('=').expect(HELP);
        let number = || value.parse::<u64>().expect(HELP);
        match name {
            "gap" => wanted.gap = Duration::from_millis(number()),
            "settle" => wanted.settle = Duration::from_millis(number()),
            "patience" => wanted.patience = Duration::from_secs(number()),
            "sizes" => wanted.sizes = sizes(value),
            "program" => wanted.program = value.to_string(),
            "neighbour" => wanted.neighbour = value.to_string(),
            "logs" => wanted.logs = number() != 0,
            "keys" => wanted.keys = number() != 0,
            _ => panic!("{HELP}"),
        }
    }
    wanted
}

fn text(session: &Session) -> String {
    Screen::read(&session.term().lock(), &Palette::default()).text()
}

fn comes(patience: Duration, mut is_so: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while !is_so() {
        if start.elapsed() > patience {
            return false;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    true
}

fn is_whole(text: &str, size: Size) -> bool {
    let lines: Vec<&str> = text.lines().collect();
    let shown = size.lines - 2;
    let story = (0..shown).all(|line| {
        let start = format!("{0:>3} {0} the lamp", line + 1);
        lines[line].starts_with(&start)
    });
    story && lines[shown].starts_with("story.txt") && lines[shown].ends_with("Top")
}

fn how_it_ended(session: &Session, folder: &Path) -> (i32, String) {
    let answer = folder.join("answer.txt");
    let ask = "\x1b\x1b:call writefile([&columns.'x'.&lines.' '.mode(1).' stty '.trim(system('stty size </dev/tty'))],'answer.txt')\r";
    session.write(ask.as_bytes().to_vec());
    let is_there = || std::fs::read_to_string(&answer).is_ok_and(|said| said.ends_with('\n'));
    if comes(Duration::from_secs(10), is_there) {
        let said = std::fs::read_to_string(&answer).unwrap();
        return (10, format!("vim says {}", said.trim()));
    }
    let processes = session.processes().len();
    if processes > 1 {
        (11, format!("{processes} processes, no answer"))
    } else {
        (12, format!("{processes} processes"))
    }
}

fn resize(wanted: &Wanted, session: &Session, folder: &Path) -> String {
    std::thread::sleep(wanted.settle);
    let recording = folder.join("alacritty.recording");
    let mut marks = String::new();
    for (number, size) in wanted.sizes.iter().enumerate() {
        if number > 0 {
            std::thread::sleep(wanted.gap);
        }
        let at = std::fs::metadata(&recording).map_or(0, |about| about.len());
        marks += &format!("{at} {}x{}\n", size.columns, size.lines);
        session.resize(*size);
    }
    marks
}

fn told(wanted: &Wanted, shell: &Shell, folder: &Path) -> (i32, String) {
    let start = Session::start_recording(shell, folder, Size::new(80, 24), true, || {});
    let session = start.unwrap();
    if !comes(Duration::from_secs(60), || text(&session).contains("ready")) {
        return (13, text(&session));
    }
    let marks = resize(wanted, &session, folder);
    let last = wanted.sizes.last().unwrap();
    let last = format!("{}x{}", last.columns, last.lines);
    let log = folder.join("log.txt");
    let said = || std::fs::read_to_string(&log).unwrap_or_default();
    let signals = || said().matches("signal ").count();
    let is_told = || {
        let said = said();
        let signal = said.lines().rfind(|line| line.starts_with("signal "));
        signal.is_some_and(|signal| signal.split(' ').nth(1) == Some(&last))
    };
    if comes(wanted.patience, is_told) {
        return (0, String::new());
    }
    let before = signals();
    for _ in 0..3 {
        session.write(b"q".to_vec());
        std::thread::sleep(Duration::from_secs(1));
    }
    let code = if is_told() { 21 } else { 20 };
    std::fs::write(folder.join("marks.txt"), marks).unwrap();
    let said = said().replace('\n', ", ");
    (
        code,
        format!("{before} signals, {} after three keys: {said}", signals()),
    )
}

fn listener(program: &str, neighbour: &str, bash: &Shell) -> Shell {
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/terminal_resize");
    let script = |name: &str| tools.join(name).to_string_lossy().replace('\\', "/");
    if program == "events" {
        let script = script("console_events.py");
        return Shell::new("events", "python", &[&script, "log.txt"]);
    }
    let perl = if cfg!(windows) { "perl.exe" } else { "perl" };
    let perl = bash.program.with_file_name(perl);
    let mut shell = Shell::new(
        "signals",
        perl,
        &[&script("signals.pl"), "log.txt", neighbour],
    );
    if let Some(folder) = bash.program.parent().and_then(Path::to_str) {
        let path = std::env::var("PATH").unwrap_or_default();
        let between = if cfg!(windows) { ';' } else { ':' };
        shell.variables = vec![("PATH".to_string(), format!("{folder}{between}{path}"))];
    }
    shell
}

fn run(wanted: &Wanted, shell: &Shell, folder: &Path) -> (i32, String) {
    let start = Session::start_recording(shell, folder, Size::new(80, 24), true, || {});
    let session = start.unwrap();
    let long = Duration::from_secs(60);
    if !comes(long, || text(&session).contains('$')) {
        return (13, "no prompt".to_string());
    }
    let vim = if wanted.logs {
        VIM.replace("--cmd", "--cmd 'call ch_logfile(\"vim.log\",\"w\")' --cmd")
    } else {
        VIM.to_string()
    };
    session.write(vim.into_bytes());
    let is_vim = || {
        let text = text(&session);
        text.contains("1 the lamp") && text.contains("story.txt") && text.contains("Top")
    };
    if !comes(long, is_vim) {
        return (13, "no vim".to_string());
    }
    let marks = resize(wanted, &session, folder);
    let last = *wanted.sizes.last().unwrap();
    let mut key_at = Instant::now();
    let good = comes(wanted.patience, || {
        if wanted.keys && key_at.elapsed() > Duration::from_secs(1) {
            session.write(b"\x1b".to_vec());
            key_at = Instant::now();
        }
        is_whole(&text(&session), last)
    });
    if good {
        return (0, String::new());
    }
    std::fs::write(folder.join("marks.txt"), marks).unwrap();
    std::fs::write(folder.join("screen.txt"), text(&session)).unwrap();
    let (code, said) = how_it_ended(&session, folder);
    session.resize(Size::new(last.columns, last.lines + 1));
    std::thread::sleep(Duration::from_secs(1));
    session.resize(last);
    let heals = comes(Duration::from_secs(10), || {
        session.write(b"\x1b".to_vec());
        std::thread::sleep(Duration::from_millis(500));
        is_whole(&text(&session), last)
    });
    (code, format!("{said}, healed by one more resize: {heals}"))
}

fn main() {
    let wanted = wanted();
    let folder = wanted.out.join(std::process::id().to_string());
    std::fs::create_dir_all(&folder).unwrap();
    let folder = std::path::absolute(folder).unwrap();
    std::env::set_current_dir(&folder).unwrap();
    let story: String = (1..=300)
        .map(|line| format!("{line} the lamp in the mine goes out and the cart rolls on\n"))
        .collect();
    std::fs::write("story.txt", story).unwrap();
    let is_bash = |shell: &Shell| ["Git Bash", "bash"].contains(&shell.name.as_str());
    let shell = local().into_iter().find(is_bash).expect("bash is needed");
    let (code, said) = match wanted.program.as_str() {
        "vim" => run(&wanted, &shell, &folder),
        program => told(
            &wanted,
            &listener(program, &wanted.neighbour, &shell),
            &folder,
        ),
    };
    std::env::set_current_dir("..").unwrap();
    if code == 0 {
        let _ = std::fs::remove_dir_all(&folder);
    } else {
        println!("{code} {said} in {}", folder.display());
    }
    std::process::exit(code);
}
