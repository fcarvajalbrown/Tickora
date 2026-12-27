use crate::canvas::Canvas;
use crate::font::{Face, Letters};
use crate::nav::Nav;
use crate::paint::Metrics;
use crate::words::{self, Words};

pub const NEW_PAGE: &str = "[new_page]";
const PAPER: [u8; 4] = [190, 180, 154, 250];
const INK: [u8; 4] = [34, 28, 22, 255];
const FAINT_INK: [u8; 4] = [96, 86, 70, 255];
const DIMMED: [u8; 4] = [0, 0, 0, 150];

#[derive(Clone, Copy, Debug)]
pub struct Letter<'a> {
    pub title: &'a str,
    pub text: &'a [String],
    pub letters: Letters,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reader {
    pub sheet: usize,
    pub from: usize,
}

struct Paper {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    margin: i32,
    line: i32,
    rows: usize,
    body: &'static Face,
    heading: &'static Face,
}

impl Paper {
    fn new((width, height): (u32, u32), letters: Letters) -> Paper {
        let metrics = Metrics::of((width, height), letters);
        let (body, heading) = (metrics.face(metrics.body), metrics.face(metrics.heading));
        let (width, height, unit) = (width as i32, height as i32, metrics.unit as i32);
        let (top, bottom, margin) = if letters.is_larger() {
            (height / 24, height * 23 / 24, unit / 20)
        } else {
            (height / 12, height * 11 / 12, unit / 14)
        };
        let across = if letters.is_larger() {
            (unit * body.size as i32 / metrics.usual().body as i32).min(width * 9 / 10)
        } else {
            unit
        };
        let line = body.line as i32;
        let heading_room = heading.line as i32 * 3 / 2;
        let room = bottom - top - 2 * margin - heading_room - 2 * line;
        Paper {
            left: width / 2 - across / 2,
            top,
            right: width / 2 + across / 2,
            bottom,
            margin,
            line,
            rows: usize::try_from(room / line.max(1)).unwrap_or(0).max(1),
            body,
            heading,
        }
    }

    fn room(&self) -> u32 {
        u32::try_from(self.right - self.left - 2 * self.margin).unwrap_or(0)
    }

    fn lines(&self, sheet: &[String]) -> Vec<String> {
        let paragraphs = sheet.iter();
        paragraphs
            .flat_map(|text| wrapped(self.body, text, self.room()))
            .collect()
    }
}

fn broken<'a>(word: &'a str, fits: &impl Fn(&str) -> bool) -> Vec<(&'a str, bool)> {
    let mut pieces = Vec::new();
    let mut rest = word;
    while !fits(rest) {
        let ends = rest.char_indices().map(|(at, _)| at).skip(1);
        let end = ends.take_while(|end| fits(&rest[..*end])).last();
        let first = rest.chars().next().map_or(0, char::len_utf8);
        let end = end.unwrap_or(first);
        if end == rest.len() {
            break;
        }
        pieces.push((&rest[..end], !pieces.is_empty()));
        rest = &rest[end..];
    }
    pieces.push((rest, !pieces.is_empty()));
    pieces
}

pub fn wrapped(face: &Face, text: &str, room: u32) -> Vec<String> {
    let mut lines = vec![String::new()];
    let fits = |text: &str| face.width(text, 0) <= room;
    let pieces = text.split_whitespace().flat_map(|word| broken(word, &fits));
    for (word, goes_on) in pieces {
        let line = lines.last_mut().expect("there is always one line");
        let longer = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if !goes_on && (line.is_empty() || fits(&longer)) {
            *line = longer;
        } else {
            lines.push(word.to_string());
        }
    }
    lines
}

pub fn translated(title: &str, text: &[String], words: &Words) -> (String, Vec<String>) {
    let text = text.iter().map(|row| words.of(row).into_owned());
    (words.of(title).into_owned(), text.collect())
}

impl<'a> Letter<'a> {
    pub fn sheets(&self) -> Vec<&'a [String]> {
        let text = match self.text.split_first() {
            Some((first, rest)) if first.trim() == NEW_PAGE => rest,
            _ => self.text,
        };
        text.split(|row| row.trim() == NEW_PAGE).collect()
    }

    fn farthest(&self, sheet: usize, size: (u32, u32)) -> usize {
        let paper = Paper::new(size, self.letters);
        let sheets = self.sheets();
        let lines = sheets
            .get(sheet)
            .map_or(0, |sheet| paper.lines(sheet).len());
        lines.saturating_sub(paper.rows)
    }
}

impl Reader {
    pub fn hear(&mut self, nav: Nav, letter: &Letter, size: (u32, u32)) -> bool {
        let last = letter.sheets().len().saturating_sub(1);
        match nav {
            Nav::Down => self.scroll(1, letter, size),
            Nav::Up => self.scroll(-1, letter, size),
            Nav::Right if self.sheet < last => self.turn_to(self.sheet + 1),
            Nav::Left if self.sheet > 0 => self.turn_to(self.sheet - 1),
            Nav::Left | Nav::Right => {}
            Nav::Pick | Nav::Back => return true,
        }
        false
    }

    pub fn click(&mut self, letter: &Letter) -> bool {
        let is_last = self.sheet + 1 >= letter.sheets().len();
        if !is_last {
            self.turn_to(self.sheet + 1);
        }
        is_last
    }

    fn turn_to(&mut self, sheet: usize) {
        *self = Reader { sheet, from: 0 };
    }

    pub fn scroll(&mut self, lines: isize, letter: &Letter, size: (u32, u32)) {
        let farthest = letter.farthest(self.sheet, size);
        let from = self.from.min(farthest);
        let is_down = lines > 0;
        if is_down && from == farthest && self.sheet + 1 < letter.sheets().len() {
            self.turn_to(self.sheet + 1);
        } else if lines < 0 && from == 0 && self.sheet > 0 {
            let sheet = self.sheet - 1;
            let from = letter.farthest(sheet, size);
            *self = Reader { sheet, from };
        } else {
            self.from = from.saturating_add_signed(lines).min(farthest);
        }
    }

    pub fn draw(&self, canvas: &mut Canvas, letter: &Letter, close: &str, words: &Words) {
        let paper = Paper::new((canvas.width, canvas.height), letter.letters);
        let sheets = letter.sheets();
        let number = self.sheet.min(sheets.len().saturating_sub(1));
        canvas.veil(DIMMED);
        canvas.fill((paper.left, paper.top), (paper.right, paper.bottom), PAPER);
        let left = paper.left + paper.margin;
        let mut y = paper.top + paper.margin;
        let (heading, title) = canvas.fitted(paper.heading.size, letter.title, paper.room());
        heading.draw(canvas, &title, (left, y), 0, INK);
        y += paper.heading.line as i32 * 3 / 2;
        let lines = sheets.get(number).map(|sheet| paper.lines(sheet));
        let lines = lines.unwrap_or_default();
        let from = self.from.min(lines.len().saturating_sub(paper.rows));
        for line in lines.iter().skip(from).take(paper.rows) {
            paper.body.draw(canvas, line, (left, y), 0, INK);
            y += paper.line;
        }
        let more = if from + paper.rows < lines.len() {
            format!("  {}", words.of("(more below)"))
        } else {
            String::new()
        };
        let below = format!("{close}  {}{more}", words.of("close"));
        let y = paper.bottom - paper.margin - paper.line;
        let mut room = paper.room();
        if sheets.len() > 1 {
            let [now, all] = [number + 1, sheets.len()].map(|sheet| sheet.to_string());
            let count = words.filled(words::SHEET_OF, &[&now, &all]);
            let across = paper.body.width(&count, 0);
            let right = paper.right - paper.margin - across as i32;
            paper.body.draw(canvas, &count, (right, y), 0, FAINT_INK);
            room = room.saturating_sub(across + paper.body.size);
        }
        let (face, below) = canvas.fitted(paper.body.size, &below, room);
        face.draw(canvas, &below, (left, y), 0, FAINT_INK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font;

    const SIZE: (u32, u32) = (640, 360);

    fn rows(rows: &[&str]) -> Vec<String> {
        rows.iter().map(|row| row.to_string()).collect()
    }

    #[test]
    fn a_long_text_breaks_between_words_and_keeps_empty_lines() {
        let face = font::face(20);
        let text = "one two three four five six seven";
        let room = face.width("one two three", 0);
        let lines = wrapped(face, text, room);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|line| face.width(line, 0) <= room));
        assert_eq!(lines.join(" "), text);
        assert_eq!(wrapped(face, "", room), [""]);
    }

    #[test]
    fn a_sheet_scrolls_only_as_far_as_it_has_lines() {
        let long: Vec<String> = (0..60).map(|line| format!("line {line}")).collect();
        let letter = |text| Letter {
            title: "Letter",
            text,
            letters: Letters::default(),
        };
        assert_eq!(letter(&long[..2]).farthest(0, SIZE), 0);
        let most = letter(&long).farthest(0, SIZE);
        assert!(most > 0 && most < 60);
        let picture = |from| {
            let mut canvas = Canvas::new(SIZE.0, SIZE.1);
            let words = Words::default();
            Reader { sheet: 0, from }.draw(&mut canvas, &letter(&long), "E", &words);
            (canvas.rects, canvas.spilled)
        };
        assert_ne!(picture(0), picture(1));
        assert_eq!(picture(most), picture(most + 10));
        assert_eq!(picture(0).1, 0);
    }

    #[test]
    fn a_new_page_starts_a_new_sheet_and_the_wheel_alone_reaches_every_one() {
        let text = rows(&[NEW_PAGE, "One.", "", NEW_PAGE, "Two.", NEW_PAGE, "Three."]);
        let letter = Letter {
            title: "Letter",
            text: &text,
            letters: Letters::default(),
        };
        assert_eq!(letter.sheets(), [&text[1..3], &text[4..5], &text[6..7]]);
        let mut reader = Reader::default();
        for sheet in [1, 2, 2] {
            reader.scroll(1, &letter, SIZE);
            assert_eq!(reader.sheet, sheet);
        }
        assert!(!reader.hear(Nav::Left, &letter, SIZE));
        assert_eq!(reader.sheet, 1);
        reader.scroll(-1, &letter, SIZE);
        reader.scroll(-1, &letter, SIZE);
        assert_eq!(reader, Reader::default());
        assert!(!reader.click(&letter) && !reader.click(&letter) && reader.click(&letter));
        assert!(reader.hear(Nav::Pick, &letter, SIZE));
        let empty = Letter {
            title: "",
            text: &[],
            letters: Letters::default(),
        };
        assert!(Reader::default().click(&empty));
    }
}
