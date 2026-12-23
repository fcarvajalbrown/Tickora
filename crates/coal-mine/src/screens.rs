use tickora_mine::Outcome;
use tickora_render::{ViewMode, tone};

use crate::canvas::Canvas;
use crate::engine::Readout;
use crate::font::{self, Face};
use crate::hud;
use crate::menu::{Ask, Item, Page, Tab, View};
use crate::settings::{Field, Settings};

pub const TITLE: [&str; 2] = ["EL CHIFL\u{d3}N", "DEL DIABLO"];
pub const TEXT: [u8; 4] = [204, 198, 184, 255];
pub const DIM: [u8; 4] = [152, 145, 130, 255];
pub const AMBER: [u8; 4] = [218, 172, 74, 255];
const RED: [u8; 4] = [164, 62, 48, 255];
const RULE: [u8; 4] = [92, 86, 76, 255];
pub const PLATE: [u8; 4] = [0, 0, 0, 170];
pub const BLACKOUT_TICKS: u64 = 60;
pub const END_TEXT_TICKS: u64 = 45;
const END_FADE_TICKS: u64 = 30;
const BAR_CELLS: i32 = 10;
pub const DARK_MARK: f64 = 0.002;
pub const LIGHT_MARK: f64 = 0.025;

pub const CONTROLS: [(&str, &str); 7] = [
    ("W A S D", "Walk"),
    ("Mouse", "Look"),
    ("Shift", "Run, which is loud"),
    ("F", "Lamp on or off"),
    ("E", "Take, pour, start, stop"),
    ("Esc", "Pause"),
    ("R", "Hold to wind the lamp, loud"),
];
pub const RULES: [&str; 3] = [
    "It comes to noise.",
    "The lamp makes you easy to see.",
    "In the dark it sees you only up close.",
];
pub const CREDITS: [(&str, &str); 11] = [
    ("A game by", "Felipe Carvajal Brown"),
    ("", "Br\u{f8}wn Marc\u{f3} Studios"),
    ("Engine", "Tickora"),
    ("Sound", "Joseph Sardin, BigSoundBank"),
    ("Textures", "Rob Tuytel, Rico Cilliers"),
    ("", "Dario Barresi, colormass"),
    ("", "Poly Haven"),
    ("Typeface", "Special Elite, Astigmatic"),
    ("", "Apache License 2.0"),
    ("Mixing", "Keel"),
    ("", "\u{a9} Felipe Carvajal Brown"),
];

#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub height: u32,
    pub unit: u32,
    pub margin: i32,
    pub title: u32,
    pub heading: u32,
    pub body: u32,
    pub small: u32,
}

impl Metrics {
    pub fn new(width: u32, height: u32) -> Self {
        let unit = height.min(width * 3 / 4);
        Metrics {
            height,
            unit,
            margin: (width * 9 / 100) as i32,
            title: unit * 135 / 1000,
            heading: unit * 66 / 1000,
            body: unit * 47 / 1000,
            small: unit * 35 / 1000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub from: (i32, i32),
    pub to: (i32, i32),
    pub index: usize,
    pub step: Option<i32>,
    pub tab: Option<Tab>,
}

impl Hit {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= f64::from(self.from.0)
            && x < f64::from(self.to.0)
            && y >= f64::from(self.from.1)
            && y < f64::from(self.to.1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub seconds: u64,
    pub found: usize,
    pub total: usize,
    pub seed: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Info<'a> {
    pub view: View,
    pub selected: usize,
    pub in_run: bool,
    pub settings: &'a Settings,
    pub summary: Summary,
    pub end_age: u64,
    pub readout: Option<&'a Readout>,
}

pub fn faded(color: [u8; 4], alpha: f64) -> [u8; 4] {
    let alpha = (f64::from(color[3]) * alpha.clamp(0.0, 1.0)).round() as u8;
    [color[0], color[1], color[2], alpha]
}

pub fn shadowed(
    canvas: &mut Canvas,
    face: &Face,
    text: &str,
    (x, y): (i32, i32),
    tracking: u32,
    color: [u8; 4],
) {
    let offset = (face.size / 18).max(1) as i32;
    let shadow = [0, 0, 0, (u32::from(color[3]) * 3 / 4) as u8];
    if canvas.outlined {
        for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1)] {
            let at = (x + dx * offset * 2, y + dy * offset * 2);
            face.draw(canvas, text, at, tracking, shadow);
        }
    }
    face.draw(canvas, text, (x + offset, y + offset), tracking, shadow);
    face.draw(canvas, text, (x, y), tracking, color);
}

pub fn calibration(gamma: f32) -> [u8; 2] {
    [DARK_MARK, LIGHT_MARK].map(|linear| {
        let mapped = tone::tone_map(linear, tone::DEFAULT_EXPOSURE, tone::DEFAULT_WHITE_POINT);
        tone::encode_byte(mapped, f64::from(gamma))
    })
}

pub fn draw(canvas: &mut Canvas, info: &Info) -> Vec<Hit> {
    let metrics = Metrics::new(canvas.width, canvas.height);
    let mut hits = Vec::new();
    match info.view {
        View::Playing => {}
        View::Title => title(canvas, info, &metrics, &mut hits),
        View::Pause => pause(canvas, info, &metrics, &mut hits),
        View::Page(page) => {
            match page {
                Page::Settings(Tab::Graphics | Tab::Engine) => {
                    canvas.veil([0, 0, 0, 30]);
                    canvas.shade_left(0.62, 190.0);
                }
                _ => {
                    canvas.veil([0, 0, 0, if info.in_run { 130 } else { 140 }]);
                    canvas.shade_left(0.85, 150.0);
                }
            }
            match page {
                Page::Settings(tab) => settings(canvas, info, &metrics, tab, &mut hits),
                Page::Controls => controls(canvas, info, &metrics, &mut hits),
                Page::Credits => credits(canvas, info, &metrics, &mut hits),
                Page::Confirm(ask) => confirm(canvas, info, &metrics, ask, &mut hits),
            }
        }
        View::End(outcome) => end(canvas, info, &metrics, outcome, &mut hits),
    }
    hits
}

fn marker(canvas: &mut Canvas, metrics: &Metrics, (x, y): (i32, i32), cap: u32) {
    let line = (metrics.height / 360).max(1) as i32;
    let middle = y + cap as i32 / 2;
    let length = metrics.body as i32 * 3 / 4;
    let end = x - metrics.body as i32 / 2;
    canvas.fill((end - length, middle), (end, middle + line), AMBER);
}

fn column(
    canvas: &mut Canvas,
    info: &Info,
    metrics: &Metrics,
    items: &[Item],
    top: i32,
    hits: &mut Vec<Hit>,
) {
    let face = font::face(metrics.body);
    let tracking = face.size / 14;
    let step = (face.size * 7 / 4) as i32;
    let widest = items
        .iter()
        .map(|item| face.width(item.label(), tracking))
        .max()
        .unwrap_or(0) as i32;
    let x = metrics.margin;
    let pad = metrics.body as i32;
    for (index, item) in items.iter().enumerate() {
        let y = top + index as i32 * step;
        let chosen = index == info.selected;
        if chosen {
            marker(canvas, metrics, (x, y), face.cap);
        }
        let color = if chosen { AMBER } else { TEXT };
        shadowed(canvas, face, item.label(), (x, y), tracking, color);
        let above = (step - face.cap as i32) / 2;
        hits.push(Hit {
            from: (x - pad, y - above),
            to: (x + widest + pad, y - above + step),
            index,
            step: None,
            tab: None,
        });
    }
}

fn title_face(metrics: &Metrics, room: u32) -> &'static Face {
    let tracking = metrics.title / 12;
    let first = font::fitted(metrics.title, TITLE[0], tracking, room);
    let second = font::fitted(metrics.title, TITLE[1], tracking, room);
    if first.size < second.size {
        first
    } else {
        second
    }
}

fn title(canvas: &mut Canvas, info: &Info, metrics: &Metrics, hits: &mut Vec<Hit>) {
    canvas.veil([0, 0, 0, 40]);
    canvas.shade_left(0.75, 225.0);
    let (width, height) = (canvas.width as i32, canvas.height as i32);
    let room = (width - 2 * metrics.margin) as u32;
    let face = title_face(metrics, room);
    let tracking = face.size / 12;
    let y = height * 14 / 100;
    let next = face.cap as i32 * 8 / 5;
    for (index, part) in TITLE.iter().enumerate() {
        let at = (metrics.margin, y + index as i32 * next);
        shadowed(canvas, face, part, at, tracking, TEXT);
    }
    let line = (metrics.height / 540).max(1) as i32;
    let under = y + next + face.cap as i32 + face.size as i32 * 2 / 5;
    let length = TITLE
        .iter()
        .map(|part| face.width(part, tracking))
        .max()
        .unwrap_or(0) as i32;
    canvas.fill(
        (metrics.margin, under),
        (metrics.margin + length, under + line),
        RULE,
    );
    column(
        canvas,
        info,
        metrics,
        info.view.items(),
        height * 52 / 100,
        hits,
    );
}

fn pause(canvas: &mut Canvas, info: &Info, metrics: &Metrics, hits: &mut Vec<Hit>) {
    canvas.veil([0, 0, 0, 85]);
    canvas.shade_left(0.65, 200.0);
    let height = canvas.height as i32;
    heading(canvas, metrics, "PAUSED", height * 19 / 100);
    column(
        canvas,
        info,
        metrics,
        info.view.items(),
        height * 35 / 100,
        hits,
    );
    hud::hint_lines(canvas, metrics, DIM);
}

fn heading(canvas: &mut Canvas, metrics: &Metrics, text: &str, y: i32) {
    let room = canvas.width - 2 * metrics.margin as u32;
    let face = font::fitted(metrics.heading, text, metrics.heading / 10, room);
    shadowed(
        canvas,
        face,
        text,
        (metrics.margin, y),
        face.size / 10,
        TEXT,
    );
}

fn back(canvas: &mut Canvas, info: &Info, metrics: &Metrics, y: i32, hits: &mut Vec<Hit>) {
    let index = info.view.items().len() - 1;
    let shown = Info {
        selected: if info.selected == index { 0 } else { 1 },
        ..*info
    };
    column(canvas, &shown, metrics, &[Item::Back], y, hits);
    if let Some(hit) = hits.last_mut() {
        hit.index = index;
    }
}

fn tabs(canvas: &mut Canvas, metrics: &Metrics, open: Tab, y: i32, hits: &mut Vec<Hit>) {
    let words = |face: &Face| -> u32 {
        Tab::ALL
            .iter()
            .map(|tab| tab.label())
            .chain(["Q", "E"])
            .map(|word| face.width(word, 0))
            .sum()
    };
    let gaps = Tab::ALL.len() as u32 + 1;
    let room = canvas.width - 2 * metrics.margin as u32;
    let mut face = font::face(metrics.small);
    let across = words(face) + face.size * gaps;
    if across > room {
        face = font::face(face.size * room / across);
    }
    let gap = (room.saturating_sub(words(face)) / gaps).min(face.size) as i32;
    let line = (metrics.height / 360).max(1) as i32;
    let above = face.size as i32 / 3;
    let mut x = metrics.margin;
    face.draw(canvas, "Q", (x, y), 0, DIM);
    x += face.width("Q", 0) as i32 + gap;
    for tab in Tab::ALL {
        let width = face.width(tab.label(), 0) as i32;
        let chosen = tab == open;
        let color = if chosen { AMBER } else { TEXT };
        shadowed(canvas, face, tab.label(), (x, y), 0, color);
        if chosen {
            let under = y + face.cap as i32 + above;
            canvas.fill((x, under), (x + width, under + line), AMBER);
        }
        hits.push(Hit {
            from: (x - gap / 2, y - above),
            to: (x + width + gap / 2, y + face.cap as i32 + above + line),
            index: usize::MAX,
            step: None,
            tab: Some(tab),
        });
        x += width + gap;
    }
    face.draw(canvas, "E", (x, y), 0, DIM);
}

fn settings(canvas: &mut Canvas, info: &Info, metrics: &Metrics, tab: Tab, hits: &mut Vec<Hit>) {
    let (width, height) = (canvas.width as i32, canvas.height as i32);
    let face = font::face(metrics.small);
    let body = face.size as i32;
    let widest = Field::ALL
        .iter()
        .map(|field| face.width(field.label(), 0))
        .max()
        .unwrap_or(0) as i32;
    let label_x = metrics.margin;
    let value_x = label_x + widest + body * 2;
    let group = body * 10;
    if info.settings.view == ViewMode::Wireframe {
        canvas.shade_left(0.8, 230.0);
        canvas.outlined = true;
    }
    heading(canvas, metrics, "SETTINGS", height * 7 / 100);
    tabs(canvas, metrics, tab, height * 18 / 100, hits);
    let fields: Vec<Field> = info
        .view
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Set(field) => Some(*field),
            _ => None,
        })
        .collect();
    let step = (body * 7 / 4).min(height * 60 / 100 / fields.len().max(1) as i32);
    let top = height * 26 / 100;
    let above = (step - face.cap as i32) / 2;
    for (index, &field) in fields.iter().enumerate() {
        let y = top + index as i32 * step;
        let chosen = index == info.selected;
        let color = if chosen { AMBER } else { TEXT };
        let soft = if chosen { AMBER } else { DIM };
        if chosen {
            marker(canvas, metrics, (label_x, y), face.cap);
        }
        shadowed(canvas, face, field.label(), (label_x, y), 0, color);
        face.draw(canvas, "<", (value_x, y), 0, soft);
        let close = value_x + group - face.width(">", 0) as i32;
        face.draw(canvas, ">", (close, y), 0, soft);
        value(canvas, info, field, face, (value_x, y), group, color);
        let (from, to) = (y - above, y - above + step);
        for (left, right, turn) in [
            (label_x - body, value_x - body / 2, None),
            (value_x - body / 2, value_x + body * 3 / 2, Some(-1)),
            (value_x + body * 3 / 2, close - body, None),
            (close - body, value_x + group + body / 2, Some(1)),
        ] {
            hits.push(Hit {
                from: (left, from),
                to: (right, to),
                index,
                step: turn,
                tab: None,
            });
        }
    }
    let rows_end = top + fields.len() as i32 * step;
    let mut back_y = rows_end + metrics.body as i32 / 2;
    if tab == Tab::Display {
        let side_x = (width * 61 / 100).max(value_x + group + body * 2);
        let side_width = (width * 93 / 100 - side_x).min(metrics.unit as i32 / 2);
        let beside = side_width >= metrics.unit as i32 * 36 / 100;
        let box_height = metrics.unit as i32 * if beside { 30 } else { 19 } / 100;
        let panel = if beside {
            (side_x, top - above, side_width, box_height)
        } else {
            back_y = rows_end + box_height + step / 3;
            (value_x, rows_end, group, box_height)
        };
        calibration_panel(canvas, info.settings.gamma(), metrics, panel);
    }
    if tab == Tab::Engine {
        let rows = info.readout.map(Readout::rows).unwrap_or_default();
        let line = body * 3 / 2;
        for (index, (name, shown)) in rows.iter().enumerate() {
            let y = rows_end + step / 2 + index as i32 * line;
            shadowed(canvas, face, name, (label_x, y), 0, DIM);
            let room = canvas.width - (value_x + metrics.margin / 2) as u32;
            let fitted = font::fitted(metrics.small, shown, 0, room);
            shadowed(
                canvas,
                fitted,
                &fitted.shortened(shown, room),
                (value_x, y),
                0,
                TEXT,
            );
        }
        back_y = rows_end + step + Readout::ROWS as i32 * line;
    }
    back(canvas, info, metrics, back_y, hits);
    if let Some(field) = fields.get(info.selected) {
        let room = canvas.width - 2 * metrics.margin as u32;
        let line = font::fitted(metrics.small, field.help(), 0, room);
        let y = height - line.line as i32 - line.size as i32 / 4;
        shadowed(canvas, line, field.help(), (label_x, y), 0, DIM);
    }
}

fn value(
    canvas: &mut Canvas,
    info: &Info,
    field: Field,
    face: &Face,
    (x, y): (i32, i32),
    group: i32,
    color: [u8; 4],
) {
    let text = info.settings.value_text(field);
    let text_width = face.width(&text, 0) as i32;
    let inner = x + face.size as i32 * 3 / 2;
    let inner_width = group - face.size as i32 * 3;
    let Some(filled) = info.settings.filled(field) else {
        let face = font::fitted(face.size, &text, 0, inner_width as u32);
        let text_width = face.width(&text, 0) as i32;
        let at = inner + (inner_width - text_width) / 2;
        shadowed(canvas, face, &text, (at, y), 0, color);
        return;
    };
    let slot = face.width("0.0", 0) as i32;
    let bar = inner_width - slot - face.size as i32 / 2;
    let cell = (bar / BAR_CELLS).max(2);
    let gap = (cell / 4).max(1);
    let lit = (filled * f64::from(BAR_CELLS)).round() as i32;
    for index in 0..BAR_CELLS {
        let left = inner + index * cell;
        let tone = if index < lit {
            color
        } else {
            faded(RULE, 0.55)
        };
        canvas.fill((left, y), (left + cell - gap, y + face.cap as i32), tone);
    }
    let at = inner + inner_width - text_width;
    shadowed(canvas, face, &text, (at, y), 0, color);
}

fn calibration_panel(
    canvas: &mut Canvas,
    gamma: f32,
    metrics: &Metrics,
    (x, y, width, height): (i32, i32, i32, i32),
) {
    let line = (metrics.height / 720).max(1) as i32;
    canvas.fill(
        (x - line, y - line),
        (x + width + line, y + height + line),
        faded(RULE, 0.7),
    );
    canvas.fill((x, y), (x + width, y + height), [0, 0, 0, 255]);
    let side = height * 34 / 100;
    for (index, (byte, caption)) in calibration(gamma)
        .into_iter()
        .zip(["faint", "clear"])
        .enumerate()
    {
        let centre = x + width * (2 * index as i32 + 1) / 4 + width / 24 * (1 - 2 * index as i32);
        let top = y + height * 22 / 100;
        canvas.fill(
            (centre - side / 2, top),
            (centre + side / 2, top + side),
            [byte, byte, byte, 255],
        );
        let face = font::fitted(metrics.small, caption, 0, width as u32 * 9 / 20);
        let at = centre - face.width(caption, 0) as i32 / 2;
        face.draw(canvas, caption, (at, y + height * 74 / 100), 0, DIM);
    }
}

fn table(
    canvas: &mut Canvas,
    metrics: &Metrics,
    rows: &[(&str, &str)],
    top: i32,
    step: i32,
) -> i32 {
    let face = font::face(metrics.small);
    let widest = rows
        .iter()
        .map(|(name, _)| face.width(name, 0))
        .max()
        .unwrap_or(0) as i32;
    let second = metrics.margin + widest + face.size as i32 * 2;
    for (index, (name, value)) in rows.iter().enumerate() {
        let y = top + index as i32 * step;
        shadowed(canvas, face, name, (metrics.margin, y), 0, DIM);
        shadowed(canvas, face, value, (second, y), 0, TEXT);
    }
    top + rows.len() as i32 * step
}

fn controls(canvas: &mut Canvas, info: &Info, metrics: &Metrics, hits: &mut Vec<Hit>) {
    let height = canvas.height as i32;
    heading(canvas, metrics, "CONTROLS", height * 10 / 100);
    let face = font::face(metrics.small);
    let mut rows = CONTROLS;
    if info.settings.run_toggle {
        rows[2].1 = "Run on and off, loud";
    }
    let step = face.size as i32 * 17 / 10;
    let end = table(canvas, metrics, &rows, height * 23 / 100, step);
    for (index, line) in RULES.iter().enumerate() {
        let y = end + face.size as i32 + index as i32 * face.size as i32 * 3 / 2;
        shadowed(canvas, face, line, (metrics.margin, y), 0, DIM);
    }
    back(canvas, info, metrics, height * 90 / 100, hits);
}

fn credits(canvas: &mut Canvas, info: &Info, metrics: &Metrics, hits: &mut Vec<Hit>) {
    let height = canvas.height as i32;
    heading(canvas, metrics, "CREDITS", height * 10 / 100);
    let face = font::face(metrics.small);
    let step = (face.size as i32 * 3 / 2).min(height * 60 / 100 / CREDITS.len() as i32);
    table(canvas, metrics, &CREDITS, height * 23 / 100, step);
    back(canvas, info, metrics, height * 90 / 100, hits);
}

fn confirm(canvas: &mut Canvas, info: &Info, metrics: &Metrics, ask: Ask, hits: &mut Vec<Hit>) {
    let height = canvas.height as i32;
    let question = match ask {
        Ask::Restart => "RESTART THIS RUN?",
        Ask::Leave => "LEAVE FOR THE MENU?",
        Ask::Quit => "QUIT THE GAME?",
    };
    heading(canvas, metrics, question, height * 32 / 100);
    let face = font::face(metrics.small);
    let y = height * 43 / 100;
    shadowed(
        canvas,
        face,
        "This run will be lost.",
        (metrics.margin, y),
        0,
        DIM,
    );
    column(
        canvas,
        info,
        metrics,
        info.view.items(),
        height * 55 / 100,
        hits,
    );
}

fn centred(canvas: &mut Canvas, face: &Face, text: &str, y: i32, tracking: u32, color: [u8; 4]) {
    let x = (canvas.width as i32 - face.width(text, tracking) as i32) / 2;
    shadowed(canvas, face, text, (x, y), tracking, color);
}

pub fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub fn ending(outcome: Outcome) -> (&'static str, &'static str) {
    match outcome {
        Outcome::Caught => ("IT FOUND YOU", "You did not leave the mine."),
        Outcome::Escaped | Outcome::Playing => {
            ("YOU MADE IT OUT", "The lift took you up into the air.")
        }
    }
}

fn end(canvas: &mut Canvas, info: &Info, metrics: &Metrics, outcome: Outcome, hits: &mut Vec<Hit>) {
    let dark = info.end_age as f64 / BLACKOUT_TICKS as f64;
    canvas.veil(faded([0, 0, 0, 255], dark));
    let alpha = info.end_age.saturating_sub(END_TEXT_TICKS) as f64 / END_FADE_TICKS as f64;
    if alpha <= 0.0 {
        return;
    }
    let (width, height) = (canvas.width as i32, canvas.height as i32);
    let (title, line) = ending(outcome);
    let color = if outcome == Outcome::Caught {
        RED
    } else {
        TEXT
    };
    let wanted = metrics.title * 7 / 10;
    let face = font::fitted(wanted, title, wanted / 10, canvas.width * 9 / 10);
    let tracking = face.size / 10;
    centred(
        canvas,
        face,
        title,
        height * 22 / 100,
        tracking,
        faded(color, alpha),
    );
    let small = font::fitted(metrics.small, line, 0, canvas.width * 9 / 10);
    centred(canvas, small, line, height * 37 / 100, 0, faded(DIM, alpha));
    let summary = info.summary;
    let rows = [
        ("Time", clock(summary.seconds)),
        (
            "Fuel cans",
            format!("{} of {}", summary.found, summary.total),
        ),
        ("Seed", summary.seed.to_string()),
    ];
    let face = font::face(metrics.small);
    let gap = face.size as i32;
    for (index, (name, value)) in rows.iter().enumerate() {
        let y = height * 49 / 100 + index as i32 * face.size as i32 * 17 / 10;
        let left = width / 2 - gap / 2 - face.width(name, 0) as i32;
        shadowed(canvas, face, name, (left, y), 0, faded(DIM, alpha));
        shadowed(
            canvas,
            face,
            value,
            (width / 2 + gap / 2, y),
            0,
            faded(TEXT, alpha),
        );
    }
    let face = font::face(metrics.body);
    let tracking = face.size / 14;
    let step = (face.size * 7 / 4) as i32;
    for (index, item) in info.view.items().iter().enumerate() {
        let y = height * 72 / 100 + index as i32 * step;
        let text_width = face.width(item.label(), tracking) as i32;
        let x = (width - text_width) / 2;
        let chosen = index == info.selected;
        if chosen {
            marker(canvas, metrics, (x, y), face.cap);
        }
        let color = if chosen { AMBER } else { TEXT };
        shadowed(
            canvas,
            face,
            item.label(),
            (x, y),
            tracking,
            faded(color, alpha),
        );
        let above = (step - face.cap as i32) / 2;
        hits.push(Hit {
            from: (x - gap * 2, y - above),
            to: (x + text_width + gap * 2, y - above + step),
            index,
            step: None,
            tab: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::BRIGHTNESS;

    #[test]
    fn calibration_rises_with_brightness_and_the_marks_stay_apart() {
        let mut previous = [0, 0];
        for brightness in BRIGHTNESS.0..=BRIGHTNESS.1 {
            let settings = Settings {
                brightness,
                ..Settings::default()
            };
            let marks = calibration(settings.gamma());
            assert!(
                marks[0] > previous[0] && marks[1] > previous[1],
                "{marks:?}"
            );
            assert!(marks[1] > marks[0] + 5);
            previous = marks;
        }
        let at_default = calibration(Settings::default().gamma());
        assert!((6..=14).contains(&at_default[0]), "{at_default:?}");
        assert!((26..=42).contains(&at_default[1]), "{at_default:?}");
    }

    const SIZES: [(u32, u32); 7] = [
        (320, 240),
        (640, 360),
        (800, 600),
        (1280, 720),
        (1920, 1080),
        (2048, 1152),
        (720, 1280),
    ];

    fn views() -> Vec<View> {
        let mut views = vec![
            View::Title,
            View::Pause,
            View::End(Outcome::Caught),
            View::End(Outcome::Escaped),
        ];
        views.extend(Tab::ALL.map(|tab| View::Page(Page::Settings(tab))));
        views.extend(
            [
                Page::Controls,
                Page::Credits,
                Page::Confirm(Ask::Restart),
                Page::Confirm(Ask::Leave),
                Page::Confirm(Ask::Quit),
            ]
            .map(View::Page),
        );
        views
    }

    fn overlap(a: &Hit, b: &Hit) -> bool {
        a.from.0 < b.to.0 && b.from.0 < a.to.0 && a.from.1 < b.to.1 && b.from.1 < a.to.1
    }

    #[test]
    fn every_screen_stays_inside_every_frame_with_separate_targets() {
        let readout = Readout {
            frame_ms: 999.9,
            worst_ms: 999.9,
            triangles: 9_999_999,
            lights: 32,
            shadowed: 4,
            tick: u64::MAX,
            adapter: "NVIDIA GeForce RTX 3060 Laptop GPU (dx12)".to_string(),
            state_hash: u64::MAX,
        };
        let settings = Settings {
            graphics: crate::graphics::Graphics {
                filtering: 16,
                ..Default::default()
            },
            frame_limit: 144,
            view: tickora_render::ViewMode::Wireframe,
            sensitivity: 86_400.0,
            run_toggle: true,
            fullscreen: true,
            ..Settings::default()
        };
        for (width, height) in SIZES {
            for view in views() {
                for selected in 0..view.items().len() {
                    let mut canvas = Canvas::new(width, height);
                    let info = Info {
                        view,
                        selected,
                        in_run: true,
                        settings: &settings,
                        summary: Summary {
                            seconds: 5_999,
                            found: 4,
                            total: 4,
                            seed: u64::MAX,
                        },
                        end_age: 1_000,
                        readout: Some(&readout),
                    };
                    let hits = draw(&mut canvas, &info);
                    let place = format!("{view:?} {selected} {width}x{height}");
                    assert_eq!(canvas.spilled, 0, "{place}");
                    for index in 0..view.items().len() {
                        assert!(hits.iter().any(|hit| hit.index == index), "{place}");
                    }
                    for (at, hit) in hits.iter().enumerate() {
                        assert!(
                            hit.from.0 >= 0
                                && hit.from.1 >= 0
                                && hit.to.0 <= width as i32
                                && hit.to.1 <= height as i32
                                && hit.from.0 < hit.to.0
                                && hit.from.1 < hit.to.1,
                            "{place} {hit:?}"
                        );
                        for other in &hits[at + 1..] {
                            assert!(!overlap(hit, other), "{place} {hit:?} {other:?}");
                        }
                    }
                    let mut dry = Canvas::dry(width, height);
                    assert_eq!(draw(&mut dry, &info), hits, "{place}");
                    assert!(dry.rects.is_empty());
                }
            }
        }
    }

    #[test]
    fn the_title_keeps_its_full_size_on_the_common_windows() {
        for (width, height) in [(1280, 720), (1920, 1080)] {
            let metrics = Metrics::new(width, height);
            let room = width - 2 * metrics.margin as u32;
            assert_eq!(
                title_face(&metrics, room).size,
                font::face(metrics.title).size
            );
        }
    }

    #[test]
    fn time_is_minutes_and_seconds() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(605), "10:05");
    }
}
