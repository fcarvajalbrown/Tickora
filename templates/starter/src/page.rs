use tickora_app::canvas::Canvas;
use tickora_app::font::{self, Face};
use tickora_app::paint::Metrics;
use tickora_objects::Page;

const PAPER: [u8; 4] = [190, 180, 154, 250];
const INK: [u8; 4] = [34, 28, 22, 255];
const FAINT_INK: [u8; 4] = [96, 86, 70, 255];
const DIMMED: [u8; 4] = [0, 0, 0, 150];

struct Sheet {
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

impl Sheet {
    fn new((width, height): (u32, u32)) -> Sheet {
        let metrics = Metrics::new(width, height);
        let (body, heading) = (font::face(metrics.body), font::face(metrics.heading));
        let (width, height, unit) = (width as i32, height as i32, metrics.unit as i32);
        let (top, bottom, margin) = (height / 12, height * 11 / 12, unit / 14);
        let line = body.line as i32;
        let heading_room = heading.line as i32 * 3 / 2;
        let room = bottom - top - 2 * margin - heading_room - 2 * line;
        Sheet {
            left: width / 2 - unit / 2,
            top,
            right: width / 2 + unit / 2,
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

    fn lines(&self, page: &Page) -> Vec<String> {
        let paragraphs = page.text.iter();
        paragraphs
            .flat_map(|text| wrapped(self.body, text, self.room()))
            .collect()
    }
}

pub fn wrapped(face: &Face, text: &str, room: u32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("there is always one line");
        let longer = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if line.is_empty() || face.width(&longer, 0) <= room {
            *line = longer;
        } else {
            lines.push(word.to_string());
        }
    }
    lines
}

pub fn farthest(page: &Page, size: (u32, u32)) -> usize {
    let sheet = Sheet::new(size);
    sheet.lines(page).len().saturating_sub(sheet.rows)
}

pub fn draw(canvas: &mut Canvas, page: &Page, from: usize, close: &str) {
    let size = (canvas.width, canvas.height);
    let sheet = Sheet::new(size);
    canvas.veil(DIMMED);
    canvas.fill((sheet.left, sheet.top), (sheet.right, sheet.bottom), PAPER);
    let left = sheet.left + sheet.margin;
    let mut y = sheet.top + sheet.margin;
    let title = sheet.heading.shortened(page.title, sheet.room());
    sheet.heading.draw(canvas, &title, (left, y), 0, INK);
    y += sheet.heading.line as i32 * 3 / 2;
    let lines = sheet.lines(page);
    let from = from.min(lines.len().saturating_sub(sheet.rows));
    for line in lines.iter().skip(from).take(sheet.rows) {
        sheet.body.draw(canvas, line, (left, y), 0, INK);
        y += sheet.line;
    }
    let more = if from + sheet.rows < lines.len() {
        "  (more below)"
    } else {
        ""
    };
    let below = format!("{close}  close{more}");
    let at = (left, sheet.bottom - sheet.margin - sheet.line);
    sheet.body.draw(canvas, &below, at, 0, FAINT_INK);
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_page_scrolls_only_as_far_as_it_has_lines() {
        let long: Vec<String> = (0..60).map(|line| format!("line {line}")).collect();
        let page = |text| Page {
            id: "note-a",
            title: "Letter",
            text,
            voice: "",
        };
        let size = (640, 360);
        assert_eq!(farthest(&page(&long[..2]), size), 0);
        let most = farthest(&page(&long), size);
        assert!(most > 0 && most < 60);
        let picture = |from| {
            let mut canvas = Canvas::new(size.0, size.1);
            draw(&mut canvas, &page(&long), from, "E");
            (canvas.rects, canvas.spilled)
        };
        assert_ne!(picture(0), picture(1));
        assert_eq!(picture(most), picture(most + 10));
        assert_eq!(picture(0).1, 0);
    }
}
