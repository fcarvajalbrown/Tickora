use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use alacritty_terminal::Term;
use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::Config;
use alacritty_terminal::tty;

use crate::terminal::family::Family;
use crate::terminal::palette::Palette;
use crate::terminal::shells::Shell;

pub const LINES_KEPT: usize = 10_000;
const BETWEEN_LOOKS: Duration = Duration::from_millis(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub columns: usize,
    pub lines: usize,
    pub cell: [u16; 2],
}

impl Size {
    pub fn new(columns: usize, lines: usize) -> Size {
        Size {
            columns,
            lines,
            cell: [8, 16],
        }
    }

    fn window(self) -> WindowSize {
        WindowSize {
            num_lines: self.lines as u16,
            num_cols: self.columns as u16,
            cell_width: self.cell[0],
            cell_height: self.cell[1],
        }
    }
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ended {
    pub code: Option<i32>,
}

#[derive(Default)]
struct Heard {
    title: Option<String>,
    copied: Option<String>,
    code: Option<i32>,
    ended: bool,
}

struct Shared {
    heard: Mutex<Heard>,
    news: AtomicBool,
    shown: AtomicBool,
    size: Mutex<Size>,
    palette: Mutex<Palette>,
    sender: OnceLock<EventLoopSender>,
    wake: Box<dyn Fn() + Send + Sync>,
}

fn locked<T>(kept: &Mutex<T>) -> MutexGuard<'_, T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        let bytes = bytes.into();
        if let Some(sender) = self.sender.get().filter(|_| !bytes.is_empty()) {
            let _ = sender.send(Msg::Input(bytes));
        }
    }

    fn wake_once(&self) {
        let is_news = !self.news.swap(true, Ordering::AcqRel);
        if is_news && self.shown.load(Ordering::Acquire) {
            (self.wake)();
        }
    }
}

#[derive(Clone)]
pub struct Ear(Arc<Shared>);

impl EventListener for Ear {
    fn send_event(&self, event: Event) {
        let shared = &self.0;
        match event {
            Event::Wakeup => shared.wake_once(),
            Event::PtyWrite(text) => shared.write(text.into_bytes()),
            Event::ColorRequest(index, words) => {
                let color = locked(&shared.palette).asked(index);
                shared.write(words(color).into_bytes());
            }
            Event::TextAreaSizeRequest(words) => {
                let size = locked(&shared.size).window();
                shared.write(words(size).into_bytes());
            }
            Event::Title(title) => {
                locked(&shared.heard).title = Some(title);
                (shared.wake)();
            }
            Event::ResetTitle => {
                locked(&shared.heard).title = None;
                (shared.wake)();
            }
            Event::ClipboardStore(_, text) => {
                locked(&shared.heard).copied = Some(text);
                (shared.wake)();
            }
            Event::ChildExit(status) => locked(&shared.heard).code = status.code(),
            Event::Exit => {
                locked(&shared.heard).ended = true;
                (shared.wake)();
            }
            Event::ClipboardLoad(..)
            | Event::MouseCursorDirty
            | Event::CursorBlinkingChange
            | Event::Bell => {}
        }
    }
}

pub struct Session {
    shell: Shell,
    term: Arc<FairMutex<Term<Ear>>>,
    shared: Arc<Shared>,
    family: Option<Family>,
    reader: Option<JoinHandle<()>>,
}

impl Session {
    pub fn start(
        shell: &Shell,
        folder: &Path,
        size: Size,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Session, String> {
        Session::start_recording(shell, folder, size, false, wake)
    }

    pub fn start_recording(
        shell: &Shell,
        folder: &Path,
        size: Size,
        recording: bool,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Session, String> {
        #[cfg(windows)]
        crate::terminal::console::put_beside_the_program();
        let shared = Arc::new(Shared {
            heard: Mutex::default(),
            news: AtomicBool::new(true),
            shown: AtomicBool::new(true),
            size: Mutex::new(size),
            palette: Mutex::default(),
            sender: OnceLock::new(),
            wake: Box::new(wake),
        });
        let ear = Ear(shared.clone());
        let config = Config {
            scrolling_history: LINES_KEPT,
            ..Config::default()
        };
        let term = Arc::new(FairMutex::new(Term::new(config, &size, ear.clone())));
        let failed = |error: std::io::Error| {
            let program = shell.program.display();
            format!("{} cannot be started: {program}: {error}", shell.name)
        };
        let pty = tty::new(&options(shell, folder), size.window(), 0).map_err(failed)?;
        let family = Family::of(&pty);
        let reader = EventLoop::new(term.clone(), ear, pty, true, recording).map_err(failed)?;
        let _ = shared.sender.set(reader.channel());
        let reader = reader.spawn();
        let reader = std::thread::Builder::new()
            .name("terminal".to_string())
            .spawn(move || drop(reader.join()))
            .map_err(failed)?;
        Ok(Session {
            shell: shell.clone(),
            term,
            shared,
            family,
            reader: Some(reader),
        })
    }

    pub fn shell(&self) -> &Shell {
        &self.shell
    }

    pub fn term(&self) -> &FairMutex<Term<Ear>> {
        &self.term
    }

    pub fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        self.shared.write(bytes);
    }

    pub fn size(&self) -> Size {
        *locked(&self.shared.size)
    }

    pub fn resize(&self, size: Size) {
        let before = std::mem::replace(&mut *locked(&self.shared.size), size);
        if before == size {
            return;
        }
        self.term.lock().resize(size);
        if let Some(sender) = self.shared.sender.get() {
            let _ = sender.send(Msg::Resize(size.window()));
        }
    }

    pub fn use_palette(&self, palette: &Palette) {
        let mut own = locked(&self.shared.palette);
        if *own != *palette {
            *own = palette.clone();
        }
    }

    pub fn set_shown(&self, shown: bool) {
        self.shared.shown.store(shown, Ordering::Release);
    }

    pub fn take_news(&self) -> bool {
        self.shared.news.swap(false, Ordering::AcqRel)
    }

    pub fn title(&self) -> Option<String> {
        locked(&self.shared.heard).title.clone()
    }

    pub fn take_copied(&self) -> Option<String> {
        locked(&self.shared.heard).copied.take()
    }

    pub fn ended(&self) -> Option<Ended> {
        let heard = locked(&self.shared.heard);
        heard.ended.then_some(Ended { code: heard.code })
    }

    pub fn processes(&self) -> Vec<u32> {
        self.family.as_ref().map(Family::all).unwrap_or_default()
    }

    pub fn runs_a_program(&self) -> bool {
        if self.ended().is_some() {
            return false;
        }
        !self.shell.shows_its_programs || self.processes().len() > 1
    }

    pub fn end(&mut self) {
        let ends_the_reader = self.family.take().is_some_and(Family::end);
        if !ends_the_reader && let Some(sender) = self.shared.sender.get() {
            let _ = sender.send(Msg::Shutdown);
        }
    }

    pub fn is_gone(&self) -> bool {
        self.reader.as_ref().is_none_or(JoinHandle::is_finished)
    }

    pub fn wait_until_gone(&self, most: Duration) -> bool {
        let start = Instant::now();
        while !self.is_gone() {
            if start.elapsed() > most {
                return false;
            }
            std::thread::sleep(BETWEEN_LOOKS);
        }
        true
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.end();
    }
}

fn options(shell: &Shell, folder: &Path) -> tty::Options {
    let mut program = shell.program.to_string_lossy().into_owned();
    if cfg!(windows) && program.contains(' ') {
        program = format!("\"{program}\"");
    }
    let known = [("TERM", "xterm-256color"), ("COLORTERM", "truecolor")];
    let known = known.map(|(name, value)| (name.to_string(), value.to_string()));
    tty::Options {
        shell: Some(tty::Shell::new(program, shell.arguments.clone())),
        working_directory: Some(plain(folder)),
        drain_on_exit: true,
        env: known.into_iter().chain(shell.variables.clone()).collect(),
        #[cfg(windows)]
        escape_args: true,
    }
}

fn plain(folder: &Path) -> PathBuf {
    let text = folder.to_string_lossy();
    match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => PathBuf::from(format!(r"\\{rest}")),
        None => PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_given_in_the_form_every_shell_reads() {
        let same = |from: &str, to: &str| assert_eq!(plain(Path::new(from)), PathBuf::from(to));
        same(r"\\?\C:\games\one", r"C:\games\one");
        same(r"\\?\UNC\server\games", r"\\server\games");
        same("/home/one", "/home/one");
    }
}
