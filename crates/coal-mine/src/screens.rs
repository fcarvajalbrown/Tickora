use tickora_app::canvas::Canvas;
use tickora_app::font::{self, Face};
use tickora_app::paint::{DIM, Metrics, TEXT, centred, faded, shadowed};
use tickora_app::readout::{Readout, ReadoutWords};
use tickora_app::{Device, Names, PadButton};
use tickora_mine::words::Ending;
use tickora_mine::{Language, Outcome, Words};
use tickora_render::{ViewMode, tone};

use crate::hud;
use crate::input::TAB_BUTTONS;
use crate::menu::{Ask, Item, Page, Tab, View};
use crate::settings::{Field, Settings};

pub const TITLE: [&str; 2] = ["EL CHIFL\u{d3}N", "DEL DIABLO"];
pub const AMBER: [u8; 4] = [218, 172, 74, 255];
const RED: [u8; 4] = [164, 62, 48, 255];
const RULE: [u8; 4] = [92, 86, 76, 255];
pub const BLACKOUT_TICKS: u64 = 60;
pub const END_TEXT_TICKS: u64 = 45;
const END_FADE_TICKS: u64 = 30;
const DAWN_TICKS: u64 = 90;
const TITLE_AT: u64 = 180;
const LINES_AT: [u64; 2] = [270, 390];
const SUMMARY_AT: u64 = 540;
const BAR_CELLS: i32 = 10;
pub const DARK_MARK: f64 = 0.002;
pub const LIGHT_MARK: f64 = 0.025;

pub const CONTROLS: [(Words, Words); 10] = [
    (Words::same("W A S D"), Words::new("Walk", "Caminar")),
    (Words::same("Mouse"), Words::new("Look", "Mirar")),
    (
        Words::same("Shift"),
        Words::new("Run, which is loud", "Correr, hace ruido"),
    ),
    (
        Words::same("F"),
        Words::new("Lamp on or off", "Encender o apagar la lámpara"),
    ),
    (
        Words::new("Q, right mouse", "Q, clic der."),
        Words::new("Shutter: glow or beam", "Pantalla: halo o haz"),
    ),
    (
        Words::same("E"),
        Words::new("Take, pour, start, stop", "Tomar, echar, encender, apagar"),
    ),
    (
        Words::new("Hold E", "Mantén E"),
        Words::new(
            "Crank the dead lift, loud",
            "Subir la jaula a mano, ruidoso",
        ),
    ),
    (
        Words::new("E, prop", "E, puntal"),
        Words::new("Hold up a roof or drop it", "Sostener un techo o botarlo"),
    ),
    (Words::same("Esc"), Words::new("Pause", "Pausa")),
    (
        Words::same("R"),
        Words::new(
            "Hold to wind the lamp, loud",
            "Mantén para dar cuerda, ruidoso",
        ),
    ),
];
const TRIAL_KEYS: [(Words, Words); 9] = [
    (Words::same("W A S D"), Words::new("Walk", "Caminar")),
    (Words::new("Mouse", "Ratón"), Words::new("Look", "Mirar")),
    (
        Words::new("Hold C", "Mantén C"),
        Words::new("Creep", "Ir con sigilo"),
    ),
    (
        Words::new("Hold Shift", "Mantén Shift"),
        Words::new("Run", "Correr"),
    ),
    (
        Words::same("F"),
        Words::new("Lamp on or off", "Encender o apagar la lámpara"),
    ),
    (
        Words::same("Q"),
        Words::new("Lamp all round or as a beam", "Lámpara abierta o en haz"),
    ),
    (
        Words::new("Hold R", "Mantén R"),
        Words::new("Wind the lamp up again", "Dar cuerda a la lámpara"),
    ),
    (
        Words::same("E"),
        Words::new(
            "Take a can, pour it, call the lift",
            "Tomar un bidón, echarlo, llamar la jaula",
        ),
    ),
    (Words::same("Esc"), Words::new("Pause", "Pausa")),
];
const TRIAL_GOAL: [Words; 2] = [
    Words::new(
        "Take the fuel cans to the generator.",
        "Lleva los bidones al generador.",
    ),
    Words::new(
        "Call the lift and get out.",
        "Llama la jaula y sal de aquí.",
    ),
];
const PAD_NAMES: [PadName; 10] = [
    PadName::Stick(Words::new("Left stick", "Palanca izq.")),
    PadName::Stick(Words::new("Right stick", "Palanca der.")),
    PadName::Button(PadButton::LeftTrigger),
    PadName::Button(PadButton::West),
    PadName::Button(PadButton::LeftShoulder),
    PadName::Button(PadButton::RightShoulder),
    PadName::Held(PadButton::RightShoulder),
    PadName::Prop(PadButton::RightShoulder),
    PadName::Button(PadButton::Start),
    PadName::Button(PadButton::North),
];
const HOLD: Words = Words::new("Hold", "Mantén");
const PROP: Words = Words::new("prop", "puntal");

#[derive(Clone, Copy, Debug)]
enum PadName {
    Stick(Words),
    Button(PadButton),
    Held(PadButton),
    Prop(PadButton),
}

impl PadName {
    fn shown(self, names: Names, language: Language) -> String {
        match self {
            PadName::Stick(words) => words.within(language).to_string(),
            PadName::Button(button) => button.shown(names).to_string(),
            PadName::Held(button) => {
                format!("{} {}", HOLD.within(language), button.shown(names))
            }
            PadName::Prop(button) => {
                format!("{}, {}", button.shown(names), PROP.within(language))
            }
        }
    }
}

const RUN_SWITCHES: Words = Words::new("Run on and off, loud", "Alternar correr, hace ruido");
pub const RULES: [Words; 3] = [
    Words::new("It comes to noise.", "Viene hacia el ruido."),
    Words::new(
        "The glow shows you to it from every side.",
        "El halo te muestra por todos lados.",
    ),
    Words::new(
        "The beam shows you only to what it lights.",
        "El haz te muestra solo a lo que alumbra.",
    ),
];
pub const CREDITS: [(Words, &str); 10] = [
    (
        Words::new("A game by", "Un juego de"),
        "Felipe Carvajal Brown",
    ),
    (Words::same(""), "Br\u{f8}wn Marc\u{f3} Studios"),
    (Words::new("Engine", "Motor"), "Tickora"),
    (Words::new("Sound", "Sonido"), "Joseph Sardin, BigSoundBank"),
    (
        Words::new("Textures", "Texturas"),
        "Rob Tuytel, Rico Cilliers",
    ),
    (Words::same(""), "Dario Barresi, colormass"),
    (Words::same(""), "Poly Haven"),
    (
        Words::new("Typeface", "Tipografía"),
        "Special Elite, Astigmatic",
    ),
    (Words::same(""), "Apache License 2.0"),
    (Words::new("Mixing", "Mezcla"), "Keel"),
];
const PAUSED: Words = Words::new("PAUSED", "EN PAUSA");
const MARKS: [Words; 2] = [Words::new("faint", "tenue"), Words::new("clear", "clara")];
const LOST: Words = Words::new("This run will be lost.", "Vas a perder esta partida.");
const SPANISH_READOUT: ReadoutWords = ReadoutWords {
    names: [
        "Tiempo por cuadro",
        "Triángulos",
        "Luces",
        "Tick",
        "Hash del estado",
        "Tarjeta gráfica",
    ],
    not_measured: "sin medir",
    worst: "peor",
    with_shadows: "con sombras",
};

pub fn readout_words(language: Language) -> ReadoutWords {
    match language {
        Language::English => ReadoutWords::default(),
        Language::Spanish => SPANISH_READOUT,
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

impl Info<'_> {
    fn say(&self, words: Words) -> &'static str {
        words.within(self.settings.language)
    }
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
    pub ending: Option<Ending>,
    pub device: Device,
    pub readout: Option<&'a Readout>,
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
        View::End(outcome) => match info.ending {
            Some(ending) => last_picture(canvas, info, &metrics, ending, &mut hits),
            None => end(canvas, info, &metrics, outcome, &mut hits),
        },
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
        .map(|item| face.width(info.say(item.label()), tracking))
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
        shadowed(
            canvas,
            face,
            info.say(item.label()),
            (x, y),
            tracking,
            color,
        );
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
    if tickora_mine::trial::knocks() {
        trial_goal(canvas, info, metrics, (width * 60 / 100, height * 20 / 100));
        trial_keys(canvas, info, metrics, (width * 44 / 100, height * 52 / 100));
    }
}

fn trial_goal(canvas: &mut Canvas, info: &Info, metrics: &Metrics, (left, top): (i32, i32)) {
    let room = (canvas.width as i32 - left - metrics.margin / 2).max(1) as u32;
    for (index, line) in TRIAL_GOAL.iter().enumerate() {
        let line = info.say(*line);
        let face = font::fitted(metrics.small, line, 0, room);
        let y = top + index as i32 * metrics.small as i32 * 3 / 2;
        shadowed(canvas, face, line, (left, y), 0, TEXT);
    }
}

fn trial_keys(canvas: &mut Canvas, info: &Info, metrics: &Metrics, (left, top): (i32, i32)) {
    let face = font::face(metrics.small);
    let step = face.size as i32 * 3 / 2;
    let rows = TRIAL_KEYS.map(|(key, does)| (info.say(key), info.say(does)));
    let widest = rows
        .iter()
        .map(|(key, _)| face.width(key, 0))
        .max()
        .unwrap_or(0) as i32;
    let second = left + widest + face.size as i32;
    let room = (canvas.width as i32 - second - metrics.margin / 2).max(1) as u32;
    for (index, (key, does)) in rows.into_iter().enumerate() {
        let y = top + index as i32 * step;
        shadowed(canvas, face, key, (left, y), 0, DIM);
        let fitted = font::fitted(metrics.small, does, 0, room);
        shadowed(canvas, fitted, does, (second, y), 0, TEXT);
    }
}

fn pause(canvas: &mut Canvas, info: &Info, metrics: &Metrics, hits: &mut Vec<Hit>) {
    canvas.veil([0, 0, 0, 85]);
    canvas.shade_left(0.65, 200.0);
    let height = canvas.height as i32;
    heading(canvas, metrics, info.say(PAUSED), height * 19 / 100);
    column(
        canvas,
        info,
        metrics,
        info.view.items(),
        height * 35 / 100,
        hits,
    );
    hud::hint_lines(canvas, metrics, (info.settings.language, info.device), DIM);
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

fn turns_tabs(device: Device) -> [&'static str; 2] {
    match device {
        Device::Keys => ["Q", "E"],
        Device::Pad(names) => TAB_BUTTONS.map(|(button, _)| button.shown(names)),
    }
}

fn tabs(
    canvas: &mut Canvas,
    info: &Info,
    metrics: &Metrics,
    open: Tab,
    y: i32,
    hits: &mut Vec<Hit>,
) {
    let [before, after] = turns_tabs(info.device);
    let words = |face: &Face| -> u32 {
        Tab::ALL
            .iter()
            .map(|tab| info.say(tab.label()))
            .chain([before, after])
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
    face.draw(canvas, before, (x, y), 0, DIM);
    x += face.width(before, 0) as i32 + gap;
    for tab in Tab::ALL {
        let width = face.width(info.say(tab.label()), 0) as i32;
        let chosen = tab == open;
        let color = if chosen { AMBER } else { TEXT };
        shadowed(canvas, face, info.say(tab.label()), (x, y), 0, color);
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
    face.draw(canvas, after, (x, y), 0, DIM);
}

fn settings(canvas: &mut Canvas, info: &Info, metrics: &Metrics, tab: Tab, hits: &mut Vec<Hit>) {
    let (width, height) = (canvas.width as i32, canvas.height as i32);
    let face = font::face(metrics.small);
    let body = face.size as i32;
    let widest = Field::ALL
        .iter()
        .map(|field| face.width(info.say(field.label()), 0))
        .max()
        .unwrap_or(0) as i32;
    let label_x = metrics.margin;
    let value_x = label_x + widest + body * 2;
    let group = body * 10;
    if info.settings.view == ViewMode::Wireframe {
        canvas.shade_left(0.8, 230.0);
        canvas.outlined = true;
    }
    heading(
        canvas,
        metrics,
        info.say(Item::Settings.label()),
        height * 7 / 100,
    );
    tabs(canvas, info, metrics, tab, height * 18 / 100, hits);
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
        shadowed(
            canvas,
            face,
            info.say(field.label()),
            (label_x, y),
            0,
            color,
        );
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
        calibration_panel(canvas, info, metrics, panel);
    }
    if tab == Tab::Engine {
        let rows = info
            .readout
            .map(|readout| readout.rows(&readout_words(info.settings.language)))
            .unwrap_or_default();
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
        let line = font::fitted(metrics.small, info.say(field.help()), 0, room);
        let y = height - line.line as i32 - line.size as i32 / 4;
        shadowed(canvas, line, info.say(field.help()), (label_x, y), 0, DIM);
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
    info: &Info,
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
    for (index, (byte, caption)) in calibration(info.settings.gamma())
        .into_iter()
        .zip(MARKS.map(|mark| info.say(mark)))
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
    heading(
        canvas,
        metrics,
        info.say(Item::Controls.label()),
        height * 10 / 100,
    );
    if tickora_mine::trial::knocks() {
        trial_goal(canvas, info, metrics, (metrics.margin, height * 24 / 100));
        trial_keys(canvas, info, metrics, (metrics.margin, height * 38 / 100));
        back(canvas, info, metrics, height * 90 / 100, hits);
        return;
    }
    let face = font::face(metrics.small);
    let mut rows = CONTROLS;
    if info.settings.run_toggle {
        rows[2].1 = RUN_SWITCHES;
    }
    let mut keys = rows.map(|(key, _)| info.say(key).to_string());
    if let Device::Pad(names) = info.device {
        keys = PAD_NAMES.map(|name| name.shown(names, info.settings.language));
    }
    let rows: [(&str, &str); CONTROLS.len()] =
        std::array::from_fn(|row| (keys[row].as_str(), info.say(rows[row].1)));
    let step = (face.size as i32 * 17 / 10).min(height * 40 / 100 / rows.len() as i32);
    let end = table(canvas, metrics, &rows, height * 23 / 100, step);
    for (index, line) in RULES.iter().enumerate() {
        let line = info.say(*line);
        let y = end + face.size as i32 + index as i32 * face.size as i32 * 3 / 2;
        shadowed(canvas, face, line, (metrics.margin, y), 0, DIM);
    }
    back(canvas, info, metrics, height * 90 / 100, hits);
}

fn credits(canvas: &mut Canvas, info: &Info, metrics: &Metrics, hits: &mut Vec<Hit>) {
    let height = canvas.height as i32;
    heading(
        canvas,
        metrics,
        info.say(Item::Credits.label()),
        height * 10 / 100,
    );
    let face = font::face(metrics.small);
    let step = (face.size as i32 * 3 / 2).min(height * 60 / 100 / CREDITS.len() as i32);
    let rows = CREDITS.map(|(what, who)| (info.say(what), who));
    table(canvas, metrics, &rows, height * 23 / 100, step);
    back(canvas, info, metrics, height * 90 / 100, hits);
}

fn confirm(canvas: &mut Canvas, info: &Info, metrics: &Metrics, ask: Ask, hits: &mut Vec<Hit>) {
    let height = canvas.height as i32;
    let question = match ask {
        Ask::Restart => Words::new("RESTART THIS RUN?", "¿REINICIAR LA PARTIDA?"),
        Ask::Leave => Words::new("LEAVE FOR THE MENU?", "¿VOLVER AL MENÚ?"),
        Ask::Quit => Words::new("QUIT THE GAME?", "¿SALIR DEL JUEGO?"),
    };
    heading(canvas, metrics, info.say(question), height * 32 / 100);
    let face = font::face(metrics.small);
    let y = height * 43 / 100;
    shadowed(canvas, face, info.say(LOST), (metrics.margin, y), 0, DIM);
    column(
        canvas,
        info,
        metrics,
        info.view.items(),
        height * 55 / 100,
        hits,
    );
}

pub fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub fn ending(outcome: Outcome) -> (Words, Words) {
    match outcome {
        Outcome::Caught => (
            Words::new("IT FOUND YOU", "TE ENCONTRÓ"),
            Words::new("You did not leave the mine.", "No saliste de la mina."),
        ),
        Outcome::Crushed => (
            Words::new("THE ROOF CAME DOWN", "EL TECHO SE VINO ABAJO"),
            Words::new(
                "Cracked roof does not hold a run.",
                "Un techo agrietado no aguanta que corras.",
            ),
        ),
        Outcome::Fallen => (
            Words::new("THE GANGWAY GAVE WAY", "LA PASARELA CEDIÓ"),
            Words::new(
                "The black water closed over you.",
                "El agua negra se cerró sobre ti.",
            ),
        ),
        Outcome::ShutOut => (
            Words::new("THE WAY IN IS GONE", "YA NO HAY ENTRADA"),
            Words::new(
                "The bell called and you did not go down in time.",
                "La campana llamó y no bajaste a tiempo.",
            ),
        ),
        Outcome::Escaped | Outcome::Playing => (
            Words::new("YOU MADE IT OUT", "LOGRASTE SALIR"),
            Words::new(
                "The lift took you up into the air.",
                "La jaula te subió al aire libre.",
            ),
        ),
    }
}

pub fn choices_at(ending: Option<Ending>) -> u64 {
    ending.map_or(BLACKOUT_TICKS, |_| SUMMARY_AT)
}

fn last_picture(
    canvas: &mut Canvas,
    info: &Info,
    metrics: &Metrics,
    ending: Ending,
    hits: &mut Vec<Hit>,
) {
    let (age, height) = (info.end_age, canvas.height as i32);
    let since = |at: u64, length: u64| (age.saturating_sub(at) as f64 / length as f64).min(1.0);
    let dark = since(0, BLACKOUT_TICKS) - since(BLACKOUT_TICKS, DAWN_TICKS);
    canvas.veil(faded([0, 0, 0, 255], dark));
    let shade = since(TITLE_AT, DAWN_TICKS);
    if shade <= 0.0 {
        return;
    }
    let choosing = age >= SUMMARY_AT;
    let (width, depth) = if choosing {
        (0.72, 235.0)
    } else {
        (0.9, 200.0)
    };
    canvas.shade_left(width, depth * shade);
    let language = info.settings.language;
    let room = canvas.width - 2 * metrics.margin as u32;
    let title = ending.title.within(language);
    let wanted = metrics.title * 6 / 10;
    let face = font::fitted(wanted, title, wanted / 12, room);
    let top = height * 11 / 100;
    shadowed(
        canvas,
        face,
        title,
        (metrics.margin, top),
        face.size / 12,
        faded(TEXT, shade),
    );
    let small = font::face(metrics.small);
    let mut y = top + face.size as i32 * 3 / 2;
    for (line, at) in ending.lines.iter().zip(LINES_AT) {
        let color = faded(TEXT, since(at, DAWN_TICKS));
        for part in wrapped(small, line.within(language), room) {
            shadowed(canvas, small, &part, (metrics.margin, y), 0, color);
            y += small.size as i32 * 17 / 10;
        }
    }
    if !choosing {
        return;
    }
    let rows = summary_rows(info);
    let rows = rows.each_ref().map(|(name, value)| (*name, value.as_str()));
    let step = font::face(metrics.small).size as i32 * 17 / 10;
    table(canvas, metrics, &rows, height * 44 / 100, step);
    column(
        canvas,
        info,
        metrics,
        info.view.items(),
        height * 70 / 100,
        hits,
    );
}

fn wrapped(face: &Face, text: &str, room: u32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split(' ') {
        match lines.last_mut() {
            Some(line) if face.width(&format!("{line} {word}"), 0) <= room => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

fn summary_rows(info: &Info) -> [(&'static str, String); 3] {
    let summary = info.summary;
    [
        (
            info.say(Words::new("Time", "Tiempo")),
            clock(summary.seconds),
        ),
        (
            info.say(Words::new("Fuel cans", "Bidones")),
            format!(
                "{} {} {}",
                summary.found,
                info.say(Words::new("of", "de")),
                summary.total
            ),
        ),
        (
            info.say(Words::new("Seed", "Semilla")),
            summary.seed.to_string(),
        ),
    ]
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
    let (title, line) = (info.say(title), info.say(line));
    let color = if matches!(
        outcome,
        Outcome::Caught | Outcome::Crushed | Outcome::Fallen
    ) {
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
    let rows = summary_rows(info);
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
        let text_width = face.width(info.say(item.label()), tracking) as i32;
        let x = (width - text_width) / 2;
        let chosen = index == info.selected;
        if chosen {
            marker(canvas, metrics, (x, y), face.cap);
        }
        let color = if chosen { AMBER } else { TEXT };
        shadowed(
            canvas,
            face,
            info.say(item.label()),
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
    use tickora_mine::words::{SHE_FELL, SHE_FOLLOWED};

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
            View::End(Outcome::Crushed),
            View::End(Outcome::Fallen),
            View::End(Outcome::ShutOut),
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
        for language in Language::ALL {
            stays_inside(language);
        }
    }

    fn stays_inside(language: Language) {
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
            language,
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
        let devices = [
            Device::Keys,
            Device::Pad(Names::Xbox),
            Device::Pad(Names::PlayStation),
        ];
        for ((width, height), device) in SIZES
            .into_iter()
            .flat_map(|size| devices.map(|device| (size, device)))
        {
            let endings = [None, Some(SHE_FELL), Some(SHE_FOLLOWED)];
            for (view, ending) in views().into_iter().flat_map(|view| {
                let shown = if view == View::End(Outcome::Escaped) {
                    3
                } else {
                    1
                };
                endings
                    .into_iter()
                    .take(shown)
                    .map(move |ending| (view, ending))
            }) {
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
                        ending,
                        device,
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
    fn the_tabs_name_the_keys_or_the_buttons_that_turn_them() {
        assert_eq!(turns_tabs(Device::Keys), ["Q", "E"]);
        assert_eq!(turns_tabs(Device::Pad(Names::Xbox)), ["LB", "RB"]);
        assert_eq!(turns_tabs(Device::Pad(Names::PlayStation)), ["L1", "R1"]);
    }

    #[test]
    fn the_last_picture_is_seen_alone_before_words_and_choices() {
        let settings = Settings::default();
        let drawn = |end_age| {
            let mut canvas = Canvas::new(1280, 720);
            let info = Info {
                view: View::End(Outcome::Escaped),
                selected: 0,
                in_run: true,
                settings: &settings,
                summary: Summary {
                    seconds: 60,
                    found: 1,
                    total: 4,
                    seed: 1,
                },
                end_age,
                ending: Some(SHE_FELL),
                device: Device::Keys,
                readout: None,
            };
            let hits = draw(&mut canvas, &info);
            let dark = canvas.rects.first().map_or(0, |rect| rect.color[3]);
            (dark, canvas.rects.len(), hits.len())
        };
        assert_eq!(drawn(BLACKOUT_TICKS).0, 255);
        let (_, rects, hits) = drawn(BLACKOUT_TICKS + DAWN_TICKS);
        assert!(rects <= 1 && hits == 0, "{rects}");
        assert_eq!(drawn(SUMMARY_AT - 1).2, 0);
        assert_eq!(drawn(choices_at(Some(SHE_FELL))).2, 2);
    }

    fn every_word() -> Vec<Words> {
        let items = views().into_iter().flat_map(|view| view.items().to_vec());
        let outcomes = [
            Outcome::Caught,
            Outcome::Crushed,
            Outcome::Fallen,
            Outcome::ShutOut,
            Outcome::Escaped,
        ];
        let lines = tickora_mine::dream::words::Line::ALL;
        items
            .map(|item| item.label())
            .chain(Tab::ALL.map(Tab::label))
            .chain(Field::ALL.map(Field::label))
            .chain(Field::ALL.map(Field::help))
            .chain(CONTROLS.into_iter().flat_map(|(key, does)| [key, does]))
            .chain(CREDITS.map(|(what, who)| if who.is_empty() { PAUSED } else { what }))
            .chain(RULES)
            .chain(MARKS)
            .chain(hud::GOAL)
            .chain(hud::KEY_HINTS)
            .chain([RUN_SWITCHES, PAUSED, LOST])
            .chain(outcomes.map(ending).into_iter().flat_map(|(a, b)| [a, b]))
            .chain(lines.map(|line| line.words()))
            .chain([SHE_FELL, SHE_FOLLOWED].into_iter().flat_map(|ending| {
                let [first, second] = ending.lines;
                [ending.title, first, second]
            }))
            .collect()
    }

    #[test]
    fn the_typeface_has_every_letter_of_both_languages() {
        for size in [11, 24, 100] {
            let face = font::face(size);
            for words in every_word() {
                for language in Language::ALL {
                    for letter in words.within(language).chars() {
                        for shown in letter.to_lowercase().chain(letter.to_uppercase()) {
                            assert!(face.has(shown), "{shown} in {words:?}");
                        }
                    }
                }
            }
        }
        for name in SPANISH_READOUT.names {
            assert!(name.chars().all(|letter| font::face(24).has(letter)));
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
