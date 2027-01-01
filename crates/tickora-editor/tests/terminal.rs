#[path = "../examples/shared/cellar.rs"]
mod cellar;
#[allow(dead_code)]
mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use alacritty_terminal::Term;
use alacritty_terminal::event::VoidListener;
use alacritty_terminal::term::{Config, TermMode};
use alacritty_terminal::vte::ansi::Processor;
use common::Folder;
use eframe::App;
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, Rect, TouchPhase, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use tickora_editor::app::EditorApp;
use tickora_editor::layout::LayoutFile;
use tickora_editor::look::{BUILT_IN, Look};
use tickora_editor::panel::Panel;
use tickora_editor::terminal::Terminals;
use tickora_editor::terminal::palette::Palette;
use tickora_editor::terminal::screen::Screen;
use tickora_editor::terminal::session::{Session, Size};
use tickora_editor::terminal::shells::{Shell, Shells, local};
use tickora_editor::tools::Tool;

const PATIENCE: Duration = Duration::from_secs(60);
const A_LOOK: Duration = Duration::from_millis(15);
const QUIET: Duration = Duration::from_millis(500);
const LEAST_CONTRAST: f64 = 4.5;
const CTRL: Modifiers = Modifiers {
    ctrl: true,
    command: true,
    ..Modifiers::NONE
};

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

const VIM: &str =
    "vim -n -u NONE -N --cmd 'set shortmess+=F' +'set ruler laststatus=2 number' story.txt\r";

type Editor = Harness<'static, EditorApp>;

fn shell(name: &str) -> Option<Shell> {
    let found = local().into_iter().find(|shell| shell.name == name);
    if found.is_none() {
        eprintln!("skipped: {name} is not on this computer");
    }
    found
}

fn plain_shell() -> Shell {
    local()
        .into_iter()
        .find(|shell| ["Command Prompt", "bash", "sh"].contains(&shell.name.as_str()))
        .expect("every system has a plain shell")
}

fn until(what: &str, mut is_so: impl FnMut() -> bool) {
    let start = Instant::now();
    while !is_so() {
        assert!(start.elapsed() < PATIENCE, "it never came: {what}");
        std::thread::sleep(A_LOOK);
    }
}

fn until_quiet_for_a_while(editor: &mut Editor) {
    let mut since = Instant::now();
    until("quiet shells", || {
        editor.step();
        if editor.state().terminals().is_busy() {
            since = Instant::now();
        }
        since.elapsed() >= QUIET
    });
}

fn session_shows(session: &Session, what: &str, is_so: impl Fn(&str) -> bool) {
    let start = Instant::now();
    loop {
        let text = seen(session).text();
        if is_so(&text) {
            return;
        }
        assert!(
            start.elapsed() < PATIENCE,
            "it never came: {what}, only\n{text}"
        );
        std::thread::sleep(A_LOOK);
    }
}

fn started(shell: &Shell, size: Size) -> Session {
    let folder = std::env::temp_dir();
    let session = Session::start(shell, &folder, size, || {}).unwrap();
    until("the first prompt", || {
        !seen(&session).text().trim().is_empty()
    });
    session
}

fn seen(session: &Session) -> Screen {
    Screen::read(&session.term().lock(), &Palette::default())
}

fn has_line(screen: &Screen, line: &str) -> bool {
    screen.text().lines().any(|shown| shown == line)
}

fn editor(shell: Shell, folder: &Path) -> Editor {
    editor_with(Terminals::with_shells(Shells::of(vec![shell])), folder)
}

fn editor_with(terminals: Terminals, folder: &Path) -> Editor {
    editor_of(vec2(1600.0, 900.0), terminals, folder)
}

fn editor_of(size: egui::Vec2, terminals: Terminals, folder: &Path) -> Editor {
    let project = tickora_editor::open::OpenProject::open(folder).unwrap();
    let mut editor = Harness::builder()
        .with_size(size)
        .with_accessibility_check(false)
        .with_step_dt(1.0 / 60.0)
        .allow_missing_glyphs()
        .build_eframe(|creation| {
            let fonts = egui_system_font_provider::SystemFontProvider::new();
            creation.egui_ctx.add_font_provider(Arc::new(fonts));
            EditorApp::new(&creation.egui_ctx, LayoutFile::none())
                .with_project(Some(project))
                .with_terminals(terminals)
        });
    editor.run_steps(4);
    editor
}

fn project(name: &str) -> Folder {
    let folder = Folder::new(name);
    cellar::write(folder.path()).unwrap();
    folder
}

fn screen(editor: &Editor) -> &Screen {
    editor.state().terminals().current().unwrap().screen()
}

fn shows(editor: &mut Editor, what: &str, is_so: impl Fn(&Screen) -> bool) {
    until(what, || {
        editor.step();
        is_so(screen(editor))
    });
}

fn grid(editor: &Editor) -> Rect {
    editor.get_by_role(Role::Terminal).rect()
}

fn has_keyboard(editor: &Editor) -> bool {
    editor.state().terminals().has_keyboard(&editor.ctx)
}

fn give(editor: &mut Editor, events: impl IntoIterator<Item = Event>) {
    for event in events {
        editor.event(event);
    }
    editor.run_steps(2);
}

fn button(pos: Pos2, button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn click(editor: &mut Editor, at: Pos2) {
    give(editor, [Event::PointerMoved(at)]);
    give(editor, [button(at, PointerButton::Primary, true)]);
    give(editor, [button(at, PointerButton::Primary, false)]);
}

fn key(key: Key, modifiers: Modifiers) -> [Event; 2] {
    [true, false].map(|pressed| Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers,
    })
}

fn enter(editor: &mut Editor, line: &str) {
    give(editor, [Event::Text(line.to_string())]);
    give(editor, key(Key::Enter, Modifiers::NONE));
}

fn ready(name: &str) -> (Folder, Editor) {
    let folder = project(name);
    let mut editor = editor(plain_shell(), folder.path());
    shows(&mut editor, "a prompt", |screen| {
        !screen.text().trim().is_empty()
    });
    let middle = grid(&editor).center();
    click(&mut editor, middle);
    assert!(has_keyboard(&editor));
    (folder, editor)
}

#[test]
fn every_shell_prints_a_line_and_it_is_on_the_grid() {
    for shell in local() {
        let session = started(&shell, Size::new(80, 20));
        session.write(b"echo tickora_works\r".to_vec());
        session_shows(&session, &shell.name, |text| {
            text.lines().any(|line| line == "tickora_works")
        });
        until(&shell.name, || !session.runs_a_program());
    }
}

#[test]
fn the_panel_opens_a_shell_in_the_folder_of_the_project() {
    let (folder, mut editor) = ready("terminal-folder");
    assert_eq!(editor.state().terminals().tabs().len(), 1);
    let print = if cfg!(windows) { "cd" } else { "pwd" };
    enter(&mut editor, print);
    let name = folder.path().file_name().unwrap().to_string_lossy();
    shows(&mut editor, "the folder", |screen| {
        let text = screen.text().replace('\n', "");
        text.matches(&*name).count() >= 2
    });
}

#[test]
fn it_stands_beside_the_view_at_full_height_with_80_columns() {
    let folder = project("terminal-place");
    let terminals = Terminals::with_shells(Shells::of(vec![plain_shell()]));
    let mut editor = editor_of(vec2(1920.0, 1080.0), terminals, folder.path());
    shows(&mut editor, "a screen of its own size", |screen| {
        screen.columns >= 80
    });
    let tab = |panel: Panel| {
        let tabs = editor.get_all_by_role_and_label(Role::Tab, panel.name());
        tabs.map(|tab| tab.rect())
            .min_by(|one, other| one.top().total_cmp(&other.top()))
            .unwrap()
    };
    let [view, outliner, _, files, terminal] = Panel::ALL.map(tab);
    let grid = grid(&editor);
    assert_eq!(terminal.top(), view.top());
    assert!(grid.left() > view.right() && grid.right() <= outliner.left());
    assert!(grid.bottom() > 1040.0, "{grid:?}");
    let shown = vec2(grid.left() - view.left(), files.top() - view.bottom());
    let own = vec2(grid.width(), grid.bottom() - terminal.bottom());
    let side = vec2(1920.0 - outliner.left(), 1080.0 - outliner.bottom());
    assert!(shown.x * shown.y > own.x * own.y, "{shown:?} {own:?}");
    assert!(shown.x * shown.y > side.x * side.y, "{shown:?} {side:?}");
}

#[test]
fn terminals_are_opened_named_chosen_and_closed() {
    let (_folder, mut editor) = ready("terminal-tabs");
    let numbers = |editor: &Editor| -> Vec<u64> {
        let tabs = editor.state().terminals().tabs();
        tabs.iter().map(|tab| tab.number()).collect()
    };
    let current = |editor: &Editor| editor.state().terminals().current().map(|tab| tab.number());
    editor.get_by_label("New Terminal").click();
    editor.run_steps(4);
    assert_eq!(numbers(&editor), [1, 2]);
    assert!(has_keyboard(&editor));
    give(&mut editor, key(Key::Backtick, CTRL | Modifiers::SHIFT));
    give(&mut editor, key(Key::Semicolon, CTRL | Modifiers::SHIFT));
    editor.run_steps(4);
    assert_eq!(numbers(&editor), [1, 2, 3, 4]);
    let menus = editor.get_all_by_label("Terminal");
    let menu = menus.min_by(|one, other| one.rect().top().total_cmp(&other.rect().top()));
    menu.unwrap().click();
    editor.run_steps(4);
    editor
        .get_by(|node| {
            node.label()
                .is_some_and(|label| label.starts_with("New Terminal Ctrl"))
        })
        .click();
    editor.run_steps(4);
    assert_eq!(numbers(&editor), [1, 2, 3, 4, 5]);
    editor.get_by_label("Choose a Shell").click();
    editor.run_steps(4);
    let name = plain_shell().name;
    let listed = editor.get_all_by_role_and_label(Role::Button, &name);
    listed.last().unwrap().click();
    editor.run_steps(4);
    assert_eq!(numbers(&editor), [1, 2, 3, 4, 5, 6]);
    assert_eq!(current(&editor), Some(6));
    until_quiet_for_a_while(&mut editor);
    let crosses = |editor: &Editor| -> Vec<Rect> {
        let strip = editor.get_by_label("New Terminal").rect().y_range();
        let mut all: Vec<Rect> = editor
            .query_all(egui_kittest::kittest::by().predicate(|node| {
                node.label()
                    .is_some_and(|label| label.starts_with("Close ") && !label.contains("Terminal"))
            }))
            .map(|node| node.rect())
            .filter(|cross| strip.contains(cross.center().y))
            .collect();
        all.sort_by(|one, other| one.left().total_cmp(&other.left()));
        all
    };
    editor.run_steps(40);
    let last = crosses(&editor)[5];
    let buttons = editor.get_by_label("New Terminal").rect();
    assert!(last.right() <= buttons.left(), "{last:?} {buttons:?}");
    until_quiet_for_a_while(&mut editor);
    click(&mut editor, last.center());
    assert!(
        !editor.state().terminals().is_asking(),
        "a shell was still at work"
    );
    editor.run_steps(40);
    assert_eq!(numbers(&editor), [1, 2, 3, 4, 5]);
    assert_eq!(current(&editor), Some(5));
    let fourth = crosses(&editor)[3];
    click(&mut editor, fourth.center());
    assert_eq!(numbers(&editor), [1, 2, 3, 5]);
    assert_eq!(current(&editor), Some(5));
}

#[test]
fn the_editor_gets_no_key_while_the_terminal_has_the_keyboard() {
    let (_folder, mut editor) = ready("terminal-keys");
    let tool = editor.state().tools().tool;
    assert_eq!(tool, Tool::Move);
    let scale = editor.ctx.pixels_per_point();
    let mut events = Vec::new();
    for (pressed, text) in [(Key::E, "e"), (Key::G, "g"), (Key::W, "w")] {
        events.extend(key(pressed, Modifiers::NONE));
        events.push(Event::Text(text.to_string()));
    }
    for pressed in [Key::ArrowLeft, Key::Tab, Key::End, Key::Delete, Key::Escape] {
        events.extend(key(pressed, Modifiers::NONE));
    }
    events.extend(key(Key::S, CTRL));
    events.extend(key(Key::Plus, CTRL));
    give(&mut editor, events);
    editor.run_steps(4);
    assert!(has_keyboard(&editor));
    assert_eq!(editor.state().tools().tool, Tool::Move);
    assert!(editor.state().tools().icons);
    assert_eq!(editor.ctx.pixels_per_point(), scale);
    let elsewhere = editor.get_by_label("Nothing is selected");
    let elsewhere = elsewhere.rect().center();
    click(&mut editor, elsewhere);
    assert!(!has_keyboard(&editor));
    give(&mut editor, key(Key::E, Modifiers::NONE));
    assert_eq!(editor.state().tools().tool, Tool::Turn);
}

#[test]
fn the_text_grows_and_shrinks_with_ctrl() {
    let (_folder, mut editor) = ready("terminal-size");
    let columns = screen(&editor).columns;
    for _ in 0..4 {
        give(&mut editor, key(Key::Plus, CTRL));
    }
    editor.run_steps(10);
    let fewer = screen(&editor).columns;
    assert!(fewer < columns, "{fewer} and {columns}");
    for _ in 0..8 {
        give(&mut editor, key(Key::Minus, CTRL));
    }
    editor.run_steps(10);
    assert!(screen(&editor).columns > columns);
    give(&mut editor, key(Key::Num0, CTRL));
    editor.run_steps(10);
    assert_eq!(screen(&editor).columns, columns);
}

#[test]
fn text_is_typed_selected_copied_and_pasted() {
    let (_folder, mut editor) = ready("terminal-copy");
    enter(&mut editor, "echo coal mine");
    shows(&mut editor, "the echo", |screen| {
        has_line(screen, "coal mine")
    });
    let line = screen(&editor).text();
    let line = line.lines().position(|line| line == "coal mine").unwrap();
    let place = grid(&editor);
    let cell = vec2(
        (place.width() - 16.0) / screen(&editor).columns as f32,
        (place.height() - 6.0) / screen(&editor).lines as f32,
    );
    let at =
        |column: f32| place.min + vec2(6.0 + cell.x * column, 3.0 + cell.y * (line as f32 + 0.5));
    let (from, to) = (at(0.1), at(3.9));
    give(&mut editor, [Event::PointerMoved(from)]);
    give(&mut editor, [button(from, PointerButton::Primary, true)]);
    give(&mut editor, [Event::PointerMoved(at(2.0))]);
    give(&mut editor, [Event::PointerMoved(to)]);
    give(&mut editor, [button(to, PointerButton::Primary, false)]);
    assert!(screen(&editor).has_selection);
    let copied = copied_by(&mut editor, key(Key::C, CTRL | Modifiers::SHIFT));
    assert_eq!(copied.as_deref(), Some("coal"));
    assert!(!screen(&editor).has_selection);
    std::thread::sleep(Duration::from_millis(10));
    editor.run_steps(40);
    for _ in 0..2 {
        let events = [true, false].map(|down| button(at(6.0), PointerButton::Primary, down));
        give(&mut editor, events);
    }
    let copied = copied_by(&mut editor, key(Key::C, CTRL | Modifiers::SHIFT));
    assert_eq!(copied.as_deref(), Some("mine"));
    give(
        &mut editor,
        [Event::Paste("echo from the lamp\n".to_string())],
    );
    if cfg!(unix) {
        give(&mut editor, key(Key::Enter, Modifiers::NONE));
    }
    shows(&mut editor, "the pasted echo", |screen| {
        has_line(screen, "from the lamp")
    });
}

fn copied_by(editor: &mut Editor, [press, _]: [Event; 2]) -> Option<String> {
    editor.event(press);
    editor.step();
    let commands = &editor.output().platform_output.commands;
    commands.iter().find_map(|command| match command {
        egui::OutputCommand::CopyText(text) => Some(text.clone()),
        _ => None,
    })
}

#[test]
fn the_wheel_goes_back_and_typing_returns_to_the_end() {
    let (_folder, mut editor) = ready("terminal-wheel");
    let many = if cfg!(windows) {
        "for /L %i in (1,1,200) do @echo line %i"
    } else {
        "for i in $(seq 200); do echo line $i; done"
    };
    enter(&mut editor, many);
    shows(&mut editor, "the last line", |screen| {
        has_line(screen, "line 200")
    });
    let middle = grid(&editor).center();
    let wheel = |delta: f32| Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, delta),
        phase: TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    };
    give(&mut editor, [Event::PointerMoved(middle), wheel(5.0)]);
    assert_eq!(screen(&editor).below, 15);
    assert!(!has_line(screen(&editor), "line 200"));
    give(&mut editor, [wheel(-2.0)]);
    assert_eq!(screen(&editor).below, 9);
    give(&mut editor, key(Key::Home, Modifiers::SHIFT));
    assert_eq!(screen(&editor).above, 0);
    give(&mut editor, [Event::Text("x".to_string())]);
    assert_eq!(screen(&editor).below, 0);
    assert!(has_line(screen(&editor), "line 200"));
}

#[test]
fn colours_bold_accents_and_wide_letters_are_on_the_grid() {
    let Some(shell) = shell("Git Bash").or_else(|| shell("bash")) else {
        return;
    };
    let session = started(&shell, Size::new(80, 20));
    let line = "clear; printf '\\e[31mred\\e[0m \\e[1mbold\\e[0m \\e[38;2;1;2;3mown\\e[0m \
                \\e[7mback\\e[0m ñandú 日本 end\\n'\r";
    session.write(line.as_bytes().to_vec());
    let wanted = "red bold own back ñandú 日本 end";
    until("the coloured line", || has_line(&seen(&session), wanted));
    let shown = seen(&session);
    let text = shown.text();
    let line = text.lines().position(|line| line == wanted).unwrap();
    let cells = shown.line(line);
    let palette = Palette::default();
    use alacritty_terminal::term::cell::Flags;
    assert_eq!(cells[0].ink, palette.red);
    assert!(cells[4].flags.contains(Flags::BOLD));
    assert_eq!(cells[9].ink, egui::Color32::from_rgb(1, 2, 3));
    assert_eq!(cells[13].paper, palette.text);
    assert_eq!(cells[13].ink, palette.background);
    assert_eq!(cells[24].letter, '日');
    assert!(cells[24].flags.contains(Flags::WIDE_CHAR));
    assert_eq!(cells[26].letter, '本');
    assert_eq!(cells[29].letter, 'e');
}

#[test]
fn accents_typed_by_hand_arrive() {
    for shell in local() {
        let session = started(&shell, Size::new(80, 20));
        session.write("echo ñandú_áéí\r".as_bytes().to_vec());
        until(&shell.name, || has_line(&seen(&session), "ñandú_áéí"));
    }
}

#[test]
fn ctrl_c_stops_a_program() {
    let session = started(&plain_shell(), Size::new(80, 20));
    let long = if cfg!(windows) {
        "ping -n 500 127.0.0.1\r"
    } else {
        "sleep 500\r"
    };
    session.write(long.as_bytes().to_vec());
    until("the program", || session.runs_a_program());
    std::thread::sleep(Duration::from_millis(300));
    session.write(vec![0x03]);
    until(
        "the end of the program; a parent that ignores Ctrl+C passes that on, \
         see tools/build/with_ctrl_c.py",
        || !session.runs_a_program(),
    );
    session.write(b"echo still_here\r".to_vec());
    until("the shell", || has_line(&seen(&session), "still_here"));
}

#[test]
fn a_shell_that_ends_says_so_and_starts_again() {
    let (_folder, mut editor) = ready("terminal-end");
    enter(&mut editor, "exit 7");
    let words = format!("{} has ended with code 7", plain_shell().name);
    until("the words", || {
        editor.step();
        editor.query_by_label(&words).is_some()
    });
    editor.get_by_label("Start Again").click();
    editor.run_steps(4);
    assert!(editor.query_by_label(&words).is_none());
    assert!(has_keyboard(&editor));
    enter(&mut editor, "echo again");
    shows(&mut editor, "the new shell", |screen| {
        has_line(screen, "again")
    });
    enter(&mut editor, "exit 0");
    until("the end", || {
        editor.step();
        editor.query_by_label("Start Again").is_some()
    });
    give(&mut editor, key(Key::Enter, Modifiers::NONE));
    assert!(editor.query_by_label("Start Again").is_none());
}

#[test]
fn a_shell_that_cannot_start_is_told() {
    let folder = project("terminal-missing");
    let missing = Shell::new("Nothing", "no-such-program-here", &[]);
    let mut editor = editor(missing, folder.path());
    editor.run_steps(4);
    if cfg!(windows) {
        editor.get_by(|node| {
            let words = node.value().or(node.label()).unwrap_or_default();
            node.role() == Role::Label && words.starts_with("Nothing cannot be started")
        });
    }
}

#[test]
fn closing_asks_while_a_program_runs() {
    let (_folder, mut editor) = ready("terminal-ask");
    let long = if cfg!(windows) {
        "ping -n 500 127.0.0.1"
    } else {
        "sleep 500"
    };
    enter(&mut editor, long);
    until("the program", || {
        editor.step();
        editor.state().terminals().is_busy()
    });
    let close = |editor: &mut Editor| {
        let number = editor.state().terminals().tabs()[0].number();
        editor.state_mut().terminals_mut().ask_to_close(number);
        editor.run_steps(4);
    };
    close(&mut editor);
    editor.get_by_label("Keep Open").click();
    editor.run_steps(4);
    assert_eq!(editor.state().terminals().tabs().len(), 1);
    close(&mut editor);
    editor.get_by_label("Close Terminal").click();
    editor.run_steps(4);
    assert!(editor.state().terminals().tabs().is_empty());
    editor.get_by_label(Panel::Terminal.empty_text());
}

#[test]
fn the_mouse_and_brackets_reach_a_program_that_asked_for_them() {
    let Some(shell) = shell("Git Bash").or_else(|| shell("bash")) else {
        return;
    };
    let folder = project("terminal-mouse");
    let mut editor = editor(shell, folder.path());
    shows(&mut editor, "a prompt", |screen| {
        screen.text().contains('$')
    });
    let place = grid(&editor);
    click(&mut editor, place.center());
    let asks = "printf '\\e[?1049h\\e[?1000h\\e[?1006h\\e[?2004h'; stty -echo -icanon; cat -v";
    enter(&mut editor, asks);
    let wanted = TermMode::SGR_MOUSE | TermMode::MOUSE_REPORT_CLICK | TermMode::BRACKETED_PASTE;
    shows(&mut editor, "the modes", |screen| {
        screen.mode.contains(wanted)
    });
    std::thread::sleep(Duration::from_millis(300));
    click(&mut editor, place.min + vec2(8.0, 6.0));
    give(&mut editor, [Event::Paste("coal".to_string())]);
    shows(&mut editor, "the reports", |screen| {
        let text = screen.text().replace('\n', "");
        text.contains("^[[<0;1;1M^[[<0;1;1m^[[200~coal^[[201~")
    });
}

fn is_the_drawn_picture(resized: &Screen, fresh: &Screen) -> bool {
    let vim_hides_the_cursor_while_it_draws = fresh.cursor.is_none();
    !vim_hides_the_cursor_while_it_draws && resized == fresh
}

fn last_pictures(resized: &Session, fresh: &Session) -> [Screen; 2] {
    let a_key_so_vim_reads_its_new_size = b"\x1b";
    let start = Instant::now();
    loop {
        let pictures = [seen(resized), seen(fresh)];
        if is_the_drawn_picture(&pictures[0], &pictures[1]) || start.elapsed() > PATIENCE {
            return pictures;
        }
        std::thread::sleep(Duration::from_millis(500));
        for session in [resized, fresh] {
            session.write(a_key_so_vim_reads_its_new_size.to_vec());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn only_vim_missed_the_last_size(
    session: &Session,
    [shown, wanted]: &[Screen; 2],
    folder: &Path,
    last: Size,
) {
    assert_eq!((shown.columns, shown.lines), (last.columns, last.lines));
    let answer = folder.join("sizes.txt");
    let ask = "\x1b\x1b:call writefile([&lines.' '.&columns, \
        trim(system('stty size </dev/tty'))], 'sizes.txt')\r";
    session.write(ask.as_bytes().to_vec());
    let sizes = || std::fs::read_to_string(&answer).unwrap_or_default();
    until("vim's answer about its size", || {
        sizes().lines().count() == 2 && sizes().ends_with('\n')
    });
    let sizes = sizes();
    let (vim, console) = sizes.split_once('\n').unwrap();
    let right = format!("{} {}", last.lines, last.columns);
    assert_eq!(console.trim(), right, "the console has another size");
    assert_ne!(
        vim,
        right,
        "vim knows its size and shows\n{}\ncursor {:?} and not\n{}\ncursor {:?}",
        shown.text(),
        shown.cursor,
        wanted.text(),
        wanted.cursor
    );
    eprintln!("msys never told vim about the last size: vim {vim}, console {right}");
}

#[test]
fn a_full_screen_program_resized_ten_times_looks_like_a_fresh_one() {
    let Some(shell) = shell("Git Bash").or_else(|| shell("bash")) else {
        return;
    };
    let folder = Folder::new("terminal-resize");
    let lines: String = (1..=300)
        .map(|line| format!("{line} the lamp in the mine goes out and the cart rolls on\n"))
        .collect();
    std::fs::write(folder.file("story.txt"), lines).unwrap();
    let (columns, lines) = SIZES[SIZES.len() - 1];
    let last = Size::new(columns, lines);
    let open = |size: Size| {
        let session = Session::start(&shell, folder.path(), size, || {}).unwrap();
        session_shows(&session, "a prompt", |text| text.contains('$'));
        session.write(VIM.as_bytes().to_vec());
        session_shows(&session, "vim", |text| {
            text.contains("1 the lamp") && text.contains("story.txt") && text.contains("Top")
        });
        session
    };
    let resized = open(Size::new(80, 24));
    for (columns, lines) in SIZES {
        resized.resize(Size::new(columns, lines));
        std::thread::sleep(Duration::from_millis(40));
    }
    let fresh = open(last);
    let mut pictures = last_pictures(&resized, &fresh);
    if cfg!(windows) && !is_the_drawn_picture(&pictures[0], &pictures[1]) {
        only_vim_missed_the_last_size(&resized, &pictures, folder.path(), last);
        resized.resize(Size::new(last.columns, last.lines + 1));
        std::thread::sleep(Duration::from_secs(1));
        resized.resize(last);
        pictures = last_pictures(&resized, &fresh);
    }
    let [resized, fresh] = pictures;
    assert!(fresh.cursor.is_some(), "vim never showed its cursor");
    assert_eq!(resized.text(), fresh.text());
    assert_eq!(resized.cells, fresh.cells);
    assert_eq!(resized.cursor, fresh.cursor);
}

#[cfg(windows)]
#[test]
fn a_windows_program_is_told_the_last_of_ten_sizes() {
    let python = std::process::Command::new("python")
        .arg("--version")
        .output();
    if !python.is_ok_and(|said| said.status.success()) {
        eprintln!("skipped: python is not on this computer");
        return;
    }
    let folder = Folder::new("terminal-events");
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/terminal_resize/console_events.py")
        .display()
        .to_string();
    let shell = Shell::new("events", "python", &[&script, "log.txt"]);
    let session = Session::start(&shell, folder.path(), Size::new(80, 24), || {}).unwrap();
    session_shows(&session, "the listener", |text| text.contains("ready"));
    for (columns, lines) in SIZES {
        std::thread::sleep(Duration::from_millis(40));
        session.resize(Size::new(columns, lines));
    }
    let (columns, lines) = SIZES[SIZES.len() - 1];
    let last = format!("signal {columns}x{lines} event {columns}x{lines}");
    until("the event of the last size", || {
        let log = std::fs::read_to_string(folder.file("log.txt")).unwrap_or_default();
        log.lines().last() == Some(&last)
    });
}

fn played(name: &str) -> Screen {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/recordings");
    let bytes = std::fs::read(folder.join(name).with_extension("bytes")).unwrap();
    let sizes = std::fs::read_to_string(folder.join(name).with_extension("sizes")).unwrap();
    let mut sizes = sizes.lines().map(|line| {
        let numbers: Vec<usize> = line.split(' ').map(|part| part.parse().unwrap()).collect();
        (numbers[0], Size::new(numbers[1], numbers[2]))
    });
    let (mut from, first) = sizes.next().unwrap();
    let mut term = Term::new(Config::default(), &first, VoidListener);
    let mut reader: Processor = Processor::new();
    for (to, size) in sizes {
        reader.advance(&mut term, &bytes[from..to]);
        term.resize(size);
        from = to;
    }
    reader.advance(&mut term, &bytes[from..]);
    Screen::read(&term, &Palette::default())
}

#[test]
fn a_recorded_program_resized_ten_times_leaves_the_screen_of_a_fresh_one() {
    let (resized, fresh) = (played("vim-resized"), played("vim-fresh"));
    assert!(fresh.text().contains("the lamp in the mine"));
    assert_eq!(resized.text(), fresh.text());
    assert_eq!(resized.cells, fresh.cells);
    assert_eq!(resized.cursor, fresh.cursor);
}

fn brightness(color: egui::Color32) -> f64 {
    let part = |part: u8| {
        let part = f64::from(part) / 255.0;
        if part <= 0.04045 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(color.r()) + 0.7152 * part(color.g()) + 0.0722 * part(color.b())
}

fn contrast(one: egui::Color32, other: egui::Color32) -> f64 {
    let (one, other) = (brightness(one), brightness(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

#[test]
fn the_colours_of_every_theme_can_be_read_in_the_terminal() {
    for (name, _) in BUILT_IN {
        let palette = Look::built_in(name).unwrap().terminal;
        let named = palette.named();
        for (at, color) in named.iter().enumerate().skip(1) {
            let has = contrast(*color, palette.background);
            assert!(has >= LEAST_CONTRAST, "{name}: colour {at} has {has:.2}");
        }
        for (one, other) in [
            (palette.text, palette.background),
            (palette.text, palette.selected),
            (palette.background, palette.cursor),
        ] {
            let has = contrast(one, other);
            assert!(has >= LEAST_CONTRAST, "{name}: {has:.2}");
        }
    }
}

#[test]
fn an_idle_terminal_asks_for_no_picture_and_a_word_from_it_does() {
    let (_folder, mut editor) = ready("terminal-idle");
    std::thread::sleep(Duration::from_millis(1500));
    editor.run_steps(60);
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!editor.ctx.has_requested_repaint());
    let session = editor.state().terminals().current().unwrap().session();
    session.unwrap().write(b"echo awake\r".to_vec());
    until("a wish for a picture", || {
        editor.ctx.has_requested_repaint()
    });
}

#[test]
fn a_million_lines_do_not_freeze_the_window() {
    const LONGEST_FRAME: Duration = Duration::from_millis(250);
    let Some(shell) = shell("Git Bash").or_else(|| shell("bash")) else {
        return;
    };
    let folder = project("terminal-million");
    let mut editor = editor(shell, folder.path());
    shows(&mut editor, "a prompt", |screen| {
        screen.text().contains('$')
    });
    let session = editor.state().terminals().current().unwrap().session();
    session
        .unwrap()
        .write(b"seq 1 1000000 > all.txt; cat all.txt\r".to_vec());
    let start = Instant::now();
    let mut frames = Vec::new();
    while !has_line(screen(&editor), "1000000") {
        assert!(
            start.elapsed() < PATIENCE,
            "the lines never ended after {} frames, the last {:?}, only\n{}",
            frames.len(),
            frames.last(),
            screen(&editor).text()
        );
        let before = Instant::now();
        editor.step();
        frames.push(before.elapsed());
        std::thread::sleep(Duration::from_millis(5));
    }
    frames.sort();
    let longest = frames[frames.len() - 1];
    println!(
        "{:?} for all, {} frames, middle {:?}, longest {longest:?}",
        start.elapsed(),
        frames.len(),
        frames[frames.len() / 2]
    );
    assert!(longest < LONGEST_FRAME, "a frame took {longest:?}");
}

#[test]
fn leaving_asks_while_a_program_runs_in_the_terminal() {
    let (_folder, mut editor) = ready("terminal-leave");
    let wish = |editor: &mut Editor| {
        let root = editor.input_mut().viewports.entry(egui::ViewportId::ROOT);
        root.or_default().events.push(egui::ViewportEvent::Close);
        editor.step();
        let root = editor.input_mut().viewports.entry(egui::ViewportId::ROOT);
        root.or_default().events.clear();
        editor.run_steps(4);
    };
    let long = if cfg!(windows) {
        "ping -n 500 127.0.0.1"
    } else {
        "sleep 500"
    };
    enter(&mut editor, long);
    until("the program", || editor.state().terminals().is_busy());
    wish(&mut editor);
    editor.get_by_label("Leave the editor?");
    editor.get_by_label("Stay").click();
    editor.run_steps(4);
    assert!(editor.query_by_label("Leave the editor?").is_none());
    assert!(editor.state().terminals().is_busy());
    editor.state_mut().on_exit();
    assert!(editor.state().terminals().tabs().is_empty());
}

const EDITOR_KEYS: [(Key, Modifiers); 9] = [
    (Key::F, Modifiers::NONE),
    (Key::H, Modifiers::NONE),
    (Key::E, Modifiers::NONE),
    (Key::End, Modifiers::NONE),
    (Key::Delete, Modifiers::NONE),
    (Key::D, CTRL),
    (Key::A, CTRL),
    (Key::Z, CTRL),
    (Key::Escape, Modifiers::NONE),
];

fn state_of_the_editor(editor: &Editor) -> String {
    let app = editor.state();
    let project = app.project().unwrap();
    format!(
        "{:?} {:?} {:?} {} {}",
        app.selected(),
        app.tools().tool,
        app.view().camera(),
        project.revision(),
        project.hides_something()
    )
}

#[test]
fn keys_of_the_terminal_and_of_the_editor_do_not_mix() {
    let (_folder, mut editor) = ready("terminal-mix");
    let first = {
        let project = editor.state().project().unwrap();
        project
            .level()
            .unwrap()
            .objects()
            .next()
            .unwrap()
            .id()
            .clone()
    };
    editor.state_mut().select_all(&[first]);
    editor.run_steps(4);
    let before = state_of_the_editor(&editor);
    for (which, modifiers) in EDITOR_KEYS {
        give(&mut editor, key(which, modifiers));
        assert_eq!(state_of_the_editor(&editor), before, "{which:?}");
        assert!(has_keyboard(&editor), "{which:?}");
    }
    give(&mut editor, [Event::Copy, Event::Cut]);
    assert_eq!(state_of_the_editor(&editor), before);

    std::thread::sleep(Duration::from_millis(500));
    editor.run_steps(4);
    let shown = screen(&editor).text();
    let view = editor
        .get_by_role_and_label(Role::Tab, Panel::Viewport.name())
        .rect();
    let in_view = view.left_bottom() + vec2(200.0, 200.0);
    give(&mut editor, [Event::PointerMoved(in_view)]);
    give(
        &mut editor,
        [button(in_view, PointerButton::Secondary, true)],
    );
    give(&mut editor, key(Key::W, Modifiers::NONE));
    give(&mut editor, [Event::Text("w".to_string())]);
    give(
        &mut editor,
        [button(in_view, PointerButton::Secondary, false)],
    );
    assert!(!has_keyboard(&editor));
    give(&mut editor, [Event::Text("coal".to_string())]);
    std::thread::sleep(Duration::from_millis(500));
    editor.run_steps(4);
    assert_eq!(screen(&editor).text(), shown);
}

#[test]
fn a_right_click_in_the_terminal_opens_its_own_menu() {
    let (_folder, mut editor) = ready("terminal-menu");
    let middle = grid(&editor).center();
    give(
        &mut editor,
        [button(middle, PointerButton::Secondary, true)],
    );
    give(
        &mut editor,
        [button(middle, PointerButton::Secondary, false)],
    );
    editor.run_steps(4);
    editor.get_by_label_contains("Paste");
    editor.get_by_label("Clear");
    assert!(editor.query_by_label_contains("Duplicate").is_none());
}

#[test]
fn a_closed_panel_comes_back_with_its_shell_and_an_empty_one_offers_a_start() {
    let (_folder, mut editor) = ready("terminal-back");
    for _ in 0..2 {
        editor.get_by_label("Window").click();
        editor.run_steps(4);
        editor
            .get_by_role_and_label(Role::CheckBox, Panel::Terminal.name())
            .click();
        editor.run_steps(4);
    }
    assert!(editor.state().is_open(Panel::Terminal));
    assert_eq!(editor.state().terminals().tabs()[0].number(), 1);
    assert_eq!(editor.state().terminals().tabs().len(), 1);
    editor.state_mut().terminals_mut().close(1);
    editor.run_steps(4);
    editor.get_by_label(Panel::Terminal.empty_text());
    editor.get_by_label("Open a Terminal").click();
    editor.run_steps(4);
    assert_eq!(editor.state().terminals().tabs().len(), 1);
    assert!(has_keyboard(&editor));
}
