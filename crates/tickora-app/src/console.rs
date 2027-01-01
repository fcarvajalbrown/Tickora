use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tickora_core::console::{IS_BUILT_IN, LONGEST_LINE, Line, MARK, Word, quoted, words};
use tickora_render::{Lines, PerspectiveCamera, Scene3};
use winit::keyboard::KeyCode;

use crate::bindings::Press;
use crate::canvas::Canvas;
use crate::game::{Game, KeyInput, Picture};
use crate::memory;
use crate::paint::{DIM, PLATE, TEXT, shadowed};
use crate::readout::Readout;
use crate::report;
use crate::sheet::wrapped;

const MOST_ROWS: usize = 400;
const MOST_HISTORY: usize = 100;
const MOST_OFFERS: usize = 12;
const LOG_ROWS: usize = 20;
const ROWS_A_TURN: usize = 3;
const SLOWEST: f64 = 0.05;
const FASTEST: f64 = 4.0;
const MOST_STEPS: u32 = 600;
const WRONG: [u8; 4] = [226, 128, 104, 255];
const GROUND: [u8; 4] = [8, 9, 10, 225];
const NEAREST_CM: f64 = 5.0;
const SHOWS: [&str; 5] = ["paths", "areas", "triggers", "all", "none"];

const OWN: [(&str, &str, &str); 10] = [
    ("help", "[COMMAND]", "Lists the commands, or explains one"),
    ("clear", "", "Empties the console"),
    (
        "time",
        "[0.05 to 4]",
        "How fast the game runs; alone it is usual again",
    ),
    ("pause", "", "Stops and starts time; the console works on"),
    (
        "step",
        "[TICKS]",
        "Lets a stopped game go on by some ticks, 60 a second",
    ),
    (
        "stats",
        "",
        "Shows and hides a line with frame times and memory",
    ),
    (
        "show",
        "paths|areas|triggers|all|none",
        "Draws where creatures go, no-go areas and triggers",
    ),
    ("log", "[ROWS]", "Prints the end of the log"),
    (
        "mistakes",
        "",
        "Prints what scripts did wrong in this level",
    ),
    ("close", "", "Closes the console"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Show {
    pub paths: bool,
    pub areas: bool,
    pub triggers: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    Typed,
    Said,
    Wrong,
}

#[derive(Debug)]
pub struct Console {
    is_there: bool,
    is_open: bool,
    skips_text: bool,
    line: String,
    caret: usize,
    history: Vec<String>,
    recalled: Option<usize>,
    rows: VecDeque<(Tone, String)>,
    scrolled: usize,
    offers: Vec<String>,
    has_stats: bool,
    memory: Option<Arc<Mutex<Option<u64>>>>,
    show: Show,
    rate: f64,
    is_stopped: bool,
    steps: u32,
}

impl Default for Console {
    fn default() -> Console {
        Console {
            is_there: IS_BUILT_IN,
            is_open: false,
            skips_text: false,
            line: String::new(),
            caret: 0,
            history: Vec::new(),
            recalled: None,
            rows: VecDeque::new(),
            scrolled: 0,
            offers: Vec::new(),
            has_stats: false,
            memory: None,
            show: Show::default(),
            rate: 1.0,
            is_stopped: false,
            steps: 0,
        }
    }
}

fn own_words() -> Vec<Word> {
    if !IS_BUILT_IN {
        return Vec::new();
    }
    OWN.iter()
        .map(|(name, takes, about)| Word::new(name, takes, about))
        .collect()
}

fn all_words<G: Game>(game: &G) -> Vec<Word> {
    if !IS_BUILT_IN {
        return Vec::new();
    }
    let mut words = own_words();
    words.extend(game.console_words());
    words.sort_by(|a, b| a.name.cmp(&b.name));
    words
}

fn writes(code: KeyCode) -> bool {
    let name = format!("{code:?}");
    ["Key", "Digit", "Space", "Numpad"]
        .iter()
        .any(|start| name.starts_with(start))
}

fn shared_start(names: &[String]) -> String {
    let Some((first, rest)) = names.split_first() else {
        return String::new();
    };
    let mut shared: Vec<char> = first.chars().collect();
    for name in rest {
        let same = shared.iter().zip(name.chars());
        let same = same.take_while(|(a, b)| a.to_lowercase().eq(b.to_lowercase()));
        let same = same.count();
        shared.truncate(same);
    }
    shared.into_iter().collect()
}

impl Console {
    #[cfg(test)]
    pub(crate) fn left_out() -> Console {
        Console {
            is_there: false,
            ..Console::default()
        }
    }

    fn is_there(&self) -> bool {
        IS_BUILT_IN && self.is_there
    }

    pub fn is_open(&self) -> bool {
        self.is_there() && self.is_open
    }

    pub fn line(&self) -> &str {
        &self.line
    }

    pub fn said(&self) -> impl DoubleEndedIterator<Item = &str> {
        self.rows.iter().map(|(_, row)| row.as_str())
    }

    pub(crate) fn usual_time(&self) -> bool {
        !self.is_there() || !self.is_stopped && self.rate == 1.0
    }

    pub(crate) fn played(&self, elapsed: Duration) -> Duration {
        if self.usual_time() {
            elapsed
        } else if self.is_stopped {
            Duration::ZERO
        } else {
            elapsed.mul_f64(self.rate)
        }
    }

    pub(crate) fn take_steps(&mut self) -> u32 {
        std::mem::take(&mut self.steps)
    }

    fn print(&mut self, tone: Tone, text: &str) {
        for row in text.lines() {
            if self.rows.len() == MOST_ROWS {
                self.rows.pop_front();
            }
            self.rows.push_back((tone, row.to_string()));
        }
        self.scrolled = 0;
    }

    pub(crate) fn answer(&mut self, answer: Result<String, String>) {
        match answer {
            Ok(said) => self.print(Tone::Said, &said),
            Err(why) => self.print(Tone::Wrong, &why),
        }
    }

    pub(crate) fn hear<G: Game>(&mut self, input: KeyInput, game: &mut G) -> bool {
        if !IS_BUILT_IN {
            return false;
        }
        if !self.is_there() || !input.pressed || !game.running() {
            return false;
        }
        self.skips_text = false;
        let opens = game.opens_console(Press::Key(input.code));
        if !self.is_open {
            if opens && input.is_fresh() {
                self.open();
            }
            return self.is_open;
        }
        if input.synthetic {
            return true;
        }
        if opens && (self.line.is_empty() || !writes(input.code)) {
            self.is_open = false;
            return true;
        }
        match input.code {
            KeyCode::Escape => self.is_open = false,
            KeyCode::Enter | KeyCode::NumpadEnter => self.enter(game),
            KeyCode::Tab => self.complete(game),
            KeyCode::ArrowUp => self.recall(-1),
            KeyCode::ArrowDown => self.recall(1),
            KeyCode::ArrowLeft => self.caret = self.before_the_caret(),
            KeyCode::ArrowRight => self.caret = self.after_the_caret(),
            KeyCode::Home => self.caret = 0,
            KeyCode::End => self.caret = self.line.len(),
            KeyCode::PageUp => self.scroll(1),
            KeyCode::PageDown => self.scroll(-1),
            KeyCode::Backspace => {
                let from = self.before_the_caret();
                self.line.replace_range(from..self.caret, "");
                self.caret = from;
                self.offers.clear();
            }
            KeyCode::Delete => {
                let to = self.after_the_caret();
                self.line.replace_range(self.caret..to, "");
                self.offers.clear();
            }
            _ => {}
        }
        true
    }

    fn open(&mut self) {
        if !IS_BUILT_IN {
            return;
        }
        self.is_open = true;
        self.skips_text = true;
        if self.rows.is_empty() {
            self.print(Tone::Said, &format!("{MARK}. help lists the commands."));
        }
    }

    fn before_the_caret(&self) -> usize {
        let before = self.line[..self.caret].char_indices();
        before.last().map_or(0, |(at, _)| at)
    }

    fn after_the_caret(&self) -> usize {
        let next = self.line[self.caret..].chars().next();
        self.caret + next.map_or(0, char::len_utf8)
    }

    pub(crate) fn text(&mut self, text: &str) {
        if !IS_BUILT_IN {
            return;
        }
        if !self.is_open() || std::mem::take(&mut self.skips_text) {
            return;
        }
        let typed: String = text.chars().filter(|it| !it.is_control()).collect();
        if typed.is_empty() || self.line.len() + typed.len() > LONGEST_LINE {
            return;
        }
        self.line.insert_str(self.caret, &typed);
        self.caret += typed.len();
        self.recalled = None;
        self.offers.clear();
    }

    pub(crate) fn scroll(&mut self, turns: i32) {
        let by = turns.unsigned_abs() as usize * ROWS_A_TURN;
        self.scrolled = if turns > 0 {
            (self.scrolled + by).min(self.rows.len().saturating_sub(1))
        } else {
            self.scrolled.saturating_sub(by)
        };
    }

    fn write(&mut self, line: String) {
        self.caret = line.len();
        self.line = line;
        self.offers.clear();
    }

    fn recall(&mut self, way: i32) {
        let last = self.history.len();
        let now = self.recalled.unwrap_or(last);
        let wanted = now.saturating_add_signed(way as isize).min(last);
        self.recalled = (wanted < last).then_some(wanted);
        let line = self.recalled.map(|at| self.history[at].clone());
        self.write(line.unwrap_or_default());
    }

    fn complete<G: Game>(&mut self, game: &G) {
        if !IS_BUILT_IN {
            return;
        }
        let (line, after) = self.line.split_at(self.caret);
        let after = after.to_string();
        let mut before = words(line);
        let is_new = line.is_empty()
            || line.ends_with(char::is_whitespace) && line.matches('"').count() % 2 == 0;
        let begun = if is_new {
            String::new()
        } else {
            before.pop().unwrap_or_default()
        };
        let mut names = match before.as_slice() {
            [] => all_words(game).into_iter().map(|it| it.name).collect(),
            [help] if help == "help" => all_words(game).into_iter().map(|it| it.name).collect(),
            [show] if show == "show" => SHOWS.map(str::to_string).to_vec(),
            before => game.console_follows(before),
        };
        names.sort();
        names.dedup();
        let wanted = begun.to_lowercase();
        names.retain(|name| name.to_lowercase().starts_with(&wanted));
        let whole = match names.as_slice() {
            [] => return,
            [only] => format!("{} ", quoted(only)),
            several => {
                let shared = shared_start(several);
                let is_open = shared.contains(char::is_whitespace);
                format!("{}{shared}", if is_open { "\"" } else { "" })
            }
        };
        let start: String = before.iter().map(|word| quoted(word) + " ").collect();
        let line = start + &whole;
        if line.len() + after.len() > LONGEST_LINE {
            return;
        }
        self.caret = line.len();
        self.line = line + &after;
        self.offers = if names.len() > 1 { names } else { Vec::new() };
    }

    fn enter<G: Game>(&mut self, game: &mut G) {
        if !IS_BUILT_IN {
            return;
        }
        let line = std::mem::take(&mut self.line);
        self.write(String::new());
        self.recalled = None;
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        self.print(Tone::Typed, &format!("> {line}"));
        if self.history.last().is_none_or(|last| last != line) {
            self.history.push(line.to_string());
        }
        if self.history.len() > MOST_HISTORY {
            self.history.remove(0);
        }
        self.obey(line, game);
    }

    fn obey<G: Game>(&mut self, line: &str, game: &mut G) {
        if !IS_BUILT_IN {
            return;
        }
        let words = words(line);
        let Some((name, rest)) = words.split_first() else {
            return;
        };
        let answer = if OWN.iter().any(|(own, ..)| own == name) {
            self.does_itself(name, rest, game)
        } else {
            let line = Line::new(line).ok_or("that is no line the game understands".to_string());
            line.and_then(|line| {
                let said = game.console_line(line)?;
                self.steps = self.steps.max(u32::from(self.is_stopped));
                Ok(said)
            })
        };
        self.answer(answer);
    }

    fn does_itself<G: Game>(
        &mut self,
        name: &str,
        rest: &[String],
        game: &G,
    ) -> Result<String, String> {
        if !IS_BUILT_IN {
            return Ok(String::new());
        }
        let usage = || {
            let word = own_words().into_iter().find(|word| word.name == name);
            format!("it is: {}", word.map_or(String::new(), |it| it.usage()))
        };
        let said = match (name, rest) {
            ("help", []) => {
                let words = all_words(game).into_iter();
                let rows = words.map(|word| format!("{}: {}", word.usage(), word.about));
                rows.collect::<Vec<_>>().join("\n")
            }
            ("help", [wanted]) => {
                let word = all_words(game).into_iter().find(|it| it.name == *wanted);
                let word = word.ok_or_else(|| format!("there is no command {wanted:?}"))?;
                format!("{}: {}", word.usage(), word.about)
            }
            ("clear", []) => {
                self.rows.clear();
                String::new()
            }
            ("time", []) => {
                (self.rate, self.is_stopped) = (1.0, false);
                "time runs as usual".to_string()
            }
            ("time", [rate]) => {
                let rate: Option<f64> = rate.parse().ok();
                let rate = rate.filter(|rate| (SLOWEST..=FASTEST).contains(rate));
                self.rate = rate.ok_or_else(usage)?;
                self.is_stopped = false;
                format!("time runs {} times as fast", self.rate)
            }
            ("pause", []) => {
                self.is_stopped = !self.is_stopped;
                let now = if self.is_stopped { "stands" } else { "runs" };
                format!("time {now}")
            }
            ("step", rest) if rest.len() < 2 => {
                if !self.is_stopped {
                    return Err("time runs; pause stops it".to_string());
                }
                let steps = rest.first().map_or(Some(1), |it| it.parse().ok());
                let steps = steps.filter(|steps| (1..=MOST_STEPS).contains(steps));
                self.steps = steps.ok_or_else(usage)?;
                format!("{} ticks on", self.steps)
            }
            ("stats", []) => {
                self.has_stats = !self.has_stats;
                self.memory = self.has_stats.then(memory::watched);
                String::new()
            }
            ("show", [what]) => {
                self.show = match what.as_str() {
                    "paths" => Show {
                        paths: !self.show.paths,
                        ..self.show
                    },
                    "areas" => Show {
                        areas: !self.show.areas,
                        ..self.show
                    },
                    "triggers" => Show {
                        triggers: !self.show.triggers,
                        ..self.show
                    },
                    "all" => Show {
                        paths: true,
                        areas: true,
                        triggers: true,
                    },
                    "none" => Show::default(),
                    _ => return Err(usage()),
                };
                let on = [
                    (self.show.paths, "paths"),
                    (self.show.areas, "areas"),
                    (self.show.triggers, "triggers"),
                ];
                let on: Vec<&str> = on.iter().filter(|it| it.0).map(|it| it.1).collect();
                if on.is_empty() {
                    "nothing is drawn".to_string()
                } else {
                    format!("drawn: {}", on.join(", "))
                }
            }
            ("log", rest) if rest.len() < 2 => {
                let rows = rest.first().map_or(Some(LOG_ROWS), |it| it.parse().ok());
                let log = report::recent(rows.ok_or_else(usage)?);
                if log.is_empty() {
                    "the log is empty".to_string()
                } else {
                    log.join("\n")
                }
            }
            ("mistakes", []) => {
                let mistakes = game.mistakes();
                if mistakes.is_empty() {
                    "no script did anything wrong here".to_string()
                } else {
                    mistakes.join("\n")
                }
            }
            ("close", []) => {
                self.is_open = false;
                String::new()
            }
            _ => return Err(usage()),
        };
        Ok(said)
    }

    pub(crate) fn draw<G: Game>(&self, picture: &mut Picture, game: &G, size: (u32, u32)) {
        if !IS_BUILT_IN {
            return;
        }
        if !self.is_there() {
            return;
        }
        let mut canvas = Canvas::new(size.0, size.1).with(game.letters());
        if self.show != Show::default() {
            let lines = game.console_lines(self.show);
            draw_lines(&mut canvas, &picture.scene.camera, &lines);
        }
        if self.has_stats {
            let readout = game.stage().measured();
            self.draw_stats(&mut canvas, readout, &picture.scene);
        }
        if self.is_open && game.running() {
            self.draw_rows(&mut canvas);
        }
        picture.overlay.append(&mut canvas.rects);
    }

    fn draw_stats(&self, canvas: &mut Canvas, readout: Readout, scene: &Scene3) {
        if !IS_BUILT_IN {
            return;
        }
        let readout = readout.count(scene);
        let memory = self.memory.as_ref().and_then(|memory| {
            let megabytes = memory.lock().unwrap_or_else(PoisonError::into_inner);
            megabytes.map(|it| format!(", {it} MB"))
        });
        let row = format!(
            "{:.0} fps, {:.1} ms, slowest {:.1} ms{}, {} triangles, {} lights, tick {}",
            1000.0 / readout.frame_ms.max(0.001),
            readout.frame_ms,
            readout.worst_ms,
            memory.unwrap_or_default(),
            readout.triangles,
            readout.lights,
            readout.tick
        );
        let metrics = canvas.metrics();
        let face = metrics.face(metrics.small);
        let edge = face.size as i32 / 2;
        let (face, row) = canvas.fitted(face.size, &row, canvas.width - 2 * edge as u32);
        let left = canvas.width as i32 - face.width(&row, 0) as i32 - edge;
        let bottom = canvas.height as i32 - edge;
        let top = bottom - face.line as i32;
        canvas.fill((left - edge, top), (canvas.width as i32, bottom), PLATE);
        shadowed(canvas, face, &row, (left, top), 0, TEXT);
    }

    fn draw_rows(&self, canvas: &mut Canvas) {
        if !IS_BUILT_IN {
            return;
        }
        let metrics = canvas.metrics();
        let face = metrics.face(metrics.small);
        let (line, edge) = (face.line as i32, face.size as i32);
        let width = canvas.width as i32;
        let bottom = canvas.height as i32 / 2;
        canvas.fill((0, 0), (width, bottom), GROUND);
        canvas.fill((0, bottom), (width, bottom + 2), DIM);
        let room = (width - 2 * edge).max(1) as u32;
        let mut y = bottom - line - edge / 2;
        let before = format!("> {}", &self.line[..self.caret]);
        let after = &self.line[self.caret..];
        let x = edge + face.width(&before, 0) as i32;
        shadowed(canvas, face, &before, (edge, y), 0, TEXT);
        shadowed(canvas, face, after, (x + 2, y), 0, TEXT);
        canvas.fill((x, y), (x + 2, y + line), TEXT);
        if !self.offers.is_empty() {
            let more = self.offers.len().saturating_sub(MOST_OFFERS);
            let mut offers = self.offers[..self.offers.len() - more].join(", ");
            if more > 0 {
                offers += &format!(", and {more} more");
            }
            for row in wrapped(face, &offers, room).iter().rev() {
                y -= line;
                shadowed(canvas, face, row, (edge, y), 0, DIM);
            }
        }
        for (tone, text) in self.rows.iter().rev().skip(self.scrolled) {
            let color = match tone {
                Tone::Typed => DIM,
                Tone::Said => TEXT,
                Tone::Wrong => WRONG,
            };
            for row in wrapped(face, text, room).iter().rev() {
                y -= line;
                if y < 0 {
                    return;
                }
                shadowed(canvas, face, row, (edge, y), 0, color);
            }
        }
    }
}

fn on_screen(
    camera: &PerspectiveCamera,
    (width, height): (f64, f64),
    ends: [[f32; 3]; 2],
) -> Option<[(f64, f64); 2]> {
    let [forward, right, up] = camera.rotation.axes();
    let seen = ends.map(|end| {
        let away = [0, 1, 2].map(|part| f64::from(end[part]) - camera.location[part]);
        let along = |way: [f64; 3]| away[0] * way[0] + away[1] * way[1] + away[2] * way[2];
        [along(forward), along(right), along(up)]
    });
    let [mut a, mut b] = seen;
    if a[0] < NEAREST_CM && b[0] < NEAREST_CM {
        return None;
    }
    let cut = |far: [f64; 3], near: [f64; 3]| {
        let share = (NEAREST_CM - near[0]) / (far[0] - near[0]);
        [0, 1, 2].map(|part| near[part] + (far[part] - near[part]) * share)
    };
    if a[0] < NEAREST_CM {
        a = cut(b, a);
    } else if b[0] < NEAREST_CM {
        b = cut(a, b);
    }
    let scale = width / 2.0 / (camera.fov.to_radians() / 2.0).tan();
    Some([a, b].map(|[depth, aside, above]| {
        (
            width / 2.0 + aside / depth * scale,
            height / 2.0 - above / depth * scale,
        )
    }))
}

fn inside((from, to): ((f64, f64), (f64, f64)), size: (f64, f64)) -> Option<[(f64, f64); 2]> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let (mut first, mut last) = (0.0_f64, 1.0_f64);
    for (at, by, most) in [(from.0, dx, size.0), (from.1, dy, size.1)] {
        if by == 0.0 {
            if at < 0.0 || at > most {
                return None;
            }
            continue;
        }
        let (a, b) = ((0.0 - at) / by, (most - at) / by);
        first = first.max(a.min(b));
        last = last.min(a.max(b));
    }
    (first < last).then(|| [first, last].map(|share| (from.0 + dx * share, from.1 + dy * share)))
}

fn draw_lines(canvas: &mut Canvas, camera: &PerspectiveCamera, lines: &[Lines]) {
    let size = (f64::from(canvas.width), f64::from(canvas.height));
    let thick = (canvas.height / 540).max(1) as i32;
    for lines in lines {
        for ends in lines.ends.chunks_exact(2) {
            let seen = on_screen(camera, size, [ends[0], ends[1]]);
            let seen = seen.and_then(|[from, to]| inside((from, to), size));
            if let Some([from, to]) = seen {
                draw_line(canvas, from, to, thick, lines.color);
            }
        }
    }
}

fn draw_line(canvas: &mut Canvas, from: (f64, f64), to: (f64, f64), thick: i32, color: [u8; 4]) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let pieces = (dx.abs().min(dy.abs()) / f64::from(thick)).ceil().max(1.0);
    for piece in 0..pieces as i32 {
        let at = |share: f64| (from.0 + dx * share, from.1 + dy * share);
        let (a, b) = (
            at(f64::from(piece) / pieces),
            at(f64::from(piece + 1) / pieces),
        );
        let low = (a.0.min(b.0).floor() as i32, a.1.min(b.1).floor() as i32);
        let high = (a.0.max(b.0).ceil() as i32, a.1.max(b.1).ceil() as i32);
        let high = (high.0.max(low.0 + thick), high.1.max(low.1 + thick));
        canvas.fill(low, high, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::Options;
    use crate::running::Running;
    use crate::toy::Toy;

    fn press(running: &mut Running<Toy>, code: KeyCode) {
        running.key(KeyInput {
            code,
            pressed: true,
            repeat: false,
            synthetic: false,
        });
    }

    fn playing() -> Running<Toy> {
        let mut running = Running::<Toy>::start(1, &Options::default()).unwrap();
        running.focus(true);
        running.hold_mouse(true);
        running
    }

    fn says(running: &mut Running<Toy>, line: &str) -> String {
        running.text(line);
        press(running, KeyCode::Enter);
        running.frame(Duration::from_millis(17));
        let last = running.console().said().next_back();
        last.unwrap_or_default().to_string()
    }

    #[test]
    fn a_game_that_says_nothing_about_it_has_the_commands_of_the_engine() {
        let mut running = playing();
        press(&mut running, KeyCode::Backquote);
        press(&mut running, KeyCode::KeyT);
        assert_eq!(says(&mut running, "time 2"), "time runs 2 times as fast");
        assert_eq!(says(&mut running, "time 9"), "it is: time [0.05 to 4]");
        assert!(says(&mut running, "dance").contains("no command \"dance\""));
        let drawn = running.draw(640, 360).overlay.len();
        press(&mut running, KeyCode::Escape);
        assert!(!running.game().stage().paused());
        assert!(drawn > running.draw(640, 360).overlay.len());
    }

    #[test]
    fn a_console_that_was_left_out_hears_shows_and_changes_nothing() {
        let mut running = playing();
        running.leave_the_console_out();
        let action = running.key(KeyInput {
            code: KeyCode::Backquote,
            pressed: true,
            repeat: false,
            synthetic: false,
        });
        assert_eq!(action, crate::Action::Quit);
        running.text("stats");
        press(&mut running, KeyCode::Enter);
        assert!(!running.console().is_open());
        assert_eq!(running.console().said().count(), 0);
        assert!(running.draw(640, 360).overlay.is_empty());
    }

    #[test]
    fn a_line_is_drawn_where_the_camera_sees_it_and_cut_behind_it() {
        let ahead = tickora_render::Rotator::new(0.0, 0.0, 0.0);
        let camera = PerspectiveCamera::new([0.0; 3], ahead, 90.0).unwrap();
        let size = (200.0, 100.0);
        let seen = on_screen(&camera, size, [[100.0, 0.0, 0.0], [100.0, 50.0, 25.0]]);
        let [from, to] = seen.unwrap();
        assert_eq!(from, (100.0, 50.0));
        assert!((to.0 - 150.0).abs() < 1e-6 && (to.1 - 25.0).abs() < 1e-6);
        let behind = [[-100.0, 0.0, 0.0], [-50.0, 0.0, 0.0]];
        assert_eq!(on_screen(&camera, size, behind), None);
        let through = [[-100.0, 10.0, 0.0], [100.0, 10.0, 0.0]];
        assert!(on_screen(&camera, size, through).is_some());
        assert_eq!(
            inside(((-10.0, 50.0), (10.0, 50.0)), size).unwrap()[0].0,
            0.0
        );
        assert_eq!(inside(((-10.0, 5.0), (-1.0, 50.0)), size), None);
    }
}
