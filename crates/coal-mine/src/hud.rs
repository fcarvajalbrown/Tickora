use tickora_app::canvas::Canvas;
use tickora_app::font;
use tickora_app::paint::{DIM, Metrics, TEXT, faded, shadowed};
use tickora_app::{Device, Names, PadButton};
use tickora_mine::component::Player;
use tickora_mine::{Language, Mine, Words};

use crate::screens::AMBER;

pub const GOAL: [Words; 2] = [
    Words::new(
        "Power the lift and get out.",
        "Dale energía a la jaula y sal de aquí.",
    ),
    Words::new(
        "Something is down here with you.",
        "Hay algo aquí abajo contigo.",
    ),
];
pub const KEY_HINTS: [Words; 2] = [
    Words::new(
        "WASD walk    Shift run    Mouse look    E use    Esc pause",
        "WASD andar    Shift correr    Mouse mirar    E usar    Esc pausa",
    ),
    Words::new(
        "F lamp    Q glow or beam    Hold R to wind    Hold E to crank the lift",
        "F lámpara    Q halo o haz    Mantén R, cuerda    Mantén E, jaula",
    ),
];
pub const PAD_HINTS: [Words; 2] = [
    Words::new(
        "Left stick walk    {LT} run    {RB} use    {Menu} pause",
        "Palanca izq. andar    {LT} correr    {RB} usar    {Menu} pausa",
    ),
    Words::new(
        "{X} lamp    {LB} glow or beam    Hold {Y} to wind    Hold {RB} to crank the lift",
        "{X} lámpara    {LB} halo o haz    Mantén {Y}, cuerda    Mantén {RB}, jaula",
    ),
];
const PROMPT_KEY: &str = "E";
const FUEL_CANS: Words = Words::new("Fuel cans", "Bidones");
pub const CARD_TICKS: u64 = 6 * 60;
pub const HINT_TICKS: u64 = 13 * 60;
pub const CANS_TICKS: u64 = 3 * 60;
const CARD_FADE: u64 = 75;
const PROMPT_FADE: u32 = 12;
const CANS_FADE: u64 = 30;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hud {
    language: Language,
    device: Device,
    prompt: Option<&'static str>,
    level: u32,
    cans: u32,
    since_cans: Option<u64>,
    since_lamp: Option<u64>,
    working: Option<(u32, u32)>,
}

fn remaining(age: u64, length: u64, fade: u64) -> f64 {
    (length.saturating_sub(age) as f64 / fade as f64).min(1.0)
}

fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(|c| c.to_uppercase().next().unwrap_or(c));
    first
        .into_iter()
        .chain(letters.flat_map(char::to_lowercase))
        .collect()
}

fn working(mine: &Mine) -> Option<(u32, u32)> {
    if mine.cage_is_coming() && mine.by_the_lift() {
        Some(mine.cage_fraction())
    } else if mine.get::<Player>(mine.player()).winding {
        Some(mine.lamp_charge())
    } else {
        None
    }
}

fn said(mine: &Mine, language: Language) -> Option<&'static str> {
    mine.words().map(|words| words.within(language))
}

impl Hud {
    pub fn of(mine: &Mine, language: Language) -> Self {
        Hud {
            language,
            device: Device::Keys,
            prompt: said(mine, language),
            level: PROMPT_FADE,
            cans: mine.get::<Player>(mine.player()).cans,
            since_lamp: mine.has_lamp().then_some(HINT_TICKS),
            working: working(mine),
            since_cans: None,
        }
    }

    pub fn speaking(language: Language) -> Self {
        Hud {
            language,
            ..Hud::default()
        }
    }

    pub fn speak(&mut self, language: Language) {
        self.language = language;
    }

    pub fn held(&mut self, device: Device) {
        self.device = device;
    }

    pub fn follow(&mut self, mine: &Mine, language: Language) {
        self.speak(language);
        self.tick(said(mine, language), mine.get::<Player>(mine.player()).cans);
        self.lamp(mine.has_lamp());
        self.work(working(mine));
    }

    pub fn work(&mut self, done_of_total: Option<(u32, u32)>) {
        self.working = done_of_total;
    }

    pub fn lamp(&mut self, held: bool) {
        self.since_lamp = held.then(|| self.since_lamp.map_or(0, |age| age + 1));
    }

    pub fn tick(&mut self, prompt: Option<&'static str>, cans: u32) {
        match prompt {
            Some(_) => {
                if self.prompt != prompt {
                    self.level = 0;
                    self.prompt = prompt;
                }
                self.level = (self.level + 1).min(PROMPT_FADE);
            }
            None => self.level = self.level.saturating_sub(1),
        }
        self.since_cans = self.since_cans.map(|age| age + 1);
        if cans != self.cans {
            self.cans = cans;
            self.since_cans = Some(0);
        }
    }

    pub fn draw(&self, canvas: &mut Canvas, run_ticks: u64) {
        self.draw_below(canvas, run_ticks, 0);
    }

    pub fn draw_below(&self, canvas: &mut Canvas, run_ticks: u64, taken: i32) {
        let metrics = Metrics::new(canvas.width, canvas.height);
        let (width, height) = (canvas.width as i32, canvas.height as i32);
        let card = remaining(run_ticks, CARD_TICKS, CARD_FADE);
        if card > 0.0 {
            let top = (height * 22 / 100).max(taken + metrics.small as i32);
            for (index, (line, color)) in GOAL.iter().zip([TEXT, DIM]).enumerate() {
                let line = line.within(self.language);
                let wanted = [metrics.body, metrics.small][index];
                let face = font::fitted(wanted, line, 0, canvas.width * 9 / 10);
                let x = (width - face.width(line, 0) as i32) / 2;
                let y = top + index as i32 * metrics.body as i32 * 3 / 2;
                shadowed(canvas, face, line, (x, y), 0, faded(color, card));
            }
        }
        for (line, age) in [Some(run_ticks), self.since_lamp].into_iter().enumerate() {
            let left = age.map_or(0.0, |age| remaining(age, HINT_TICKS, CARD_FADE));
            if left > 0.0 {
                hint_line(
                    canvas,
                    &metrics,
                    line,
                    (self.language, self.device),
                    faded(DIM, left),
                );
            }
        }
        if let Some(prompt) = self.prompt
            && self.level > 0
        {
            let alpha = f64::from(self.level) / f64::from(PROMPT_FADE);
            let key = match self.device {
                Device::Keys => PROMPT_KEY,
                Device::Pad(names) => PadButton::RightShoulder.shown(names),
            };
            draw_prompt(canvas, &metrics, (key, prompt), alpha);
        }
        if let Some((done, total)) = self.working {
            draw_bar(canvas, &metrics, done, total);
        }
        if let Some(age) = self.since_cans {
            let alpha = remaining(age, CANS_TICKS, CANS_FADE);
            let text = format!("{}  {}", FUEL_CANS.within(self.language), self.cans);
            let face = font::face(metrics.small);
            let x = width - metrics.margin - face.width(&text, 0) as i32;
            let y = height * 82 / 100;
            shadowed(canvas, face, &text, (x, y), 0, faded(TEXT, alpha));
        }
    }
}

pub fn hint_lines(
    canvas: &mut Canvas,
    metrics: &Metrics,
    read: (Language, Device),
    color: [u8; 4],
) {
    for index in 0..KEY_HINTS.len() {
        hint_line(canvas, metrics, index, read, color);
    }
}

fn hint(index: usize, language: Language, device: Device) -> String {
    match device {
        Device::Keys => KEY_HINTS[index].within(language).to_string(),
        Device::Pad(names) => PadButton::ALL.into_iter().fold(
            PAD_HINTS[index].within(language).to_string(),
            |line, button| {
                let place = format!("{{{}}}", button.shown(Names::Xbox));
                line.replace(&place, button.shown(names))
            },
        ),
    }
}

fn hint_line(
    canvas: &mut Canvas,
    metrics: &Metrics,
    index: usize,
    (language, device): (Language, Device),
    color: [u8; 4],
) {
    let line = &hint(index, language, device);
    let room = canvas.width * 19 / 20;
    let mut face = font::fitted(metrics.small, line, 0, room);
    let mut line = line.to_string();
    if face.width(&line, 0) > room {
        line = line.replace("    ", "  ");
        let room = canvas.width - 2 * face.size / 5;
        face = font::fitted(metrics.small, &line, 0, room);
    }
    let x = (canvas.width as i32 - face.width(&line, 0) as i32) / 2;
    let size = face.size as i32;
    let first = (canvas.height as i32 * 89 / 100).min(canvas.height as i32 - size * 3);
    let y = first + index as i32 * size * 3 / 2;
    shadowed(canvas, face, &line, (x, y), 0, color);
}

fn draw_bar(canvas: &mut Canvas, metrics: &Metrics, done: u32, total: u32) {
    let width = canvas.width as i32 / 6;
    let thick = (metrics.height as i32 / 216).max(3);
    let x = (canvas.width as i32 - width) / 2;
    let y = canvas.height as i32 * 74 / 100 + metrics.body as i32 * 2;
    let filled = (i64::from(width) * i64::from(done.min(total)) / i64::from(total.max(1))) as i32;
    canvas.fill((x, y), (x + width, y + thick), [0, 0, 0, 150]);
    canvas.fill((x, y), (x + filled, y + thick), faded(AMBER, 0.9));
}

fn draw_prompt(canvas: &mut Canvas, metrics: &Metrics, (shown, prompt): (&str, &str), alpha: f64) {
    let (key, action) = match prompt.split_once("  ") {
        Some((PROMPT_KEY, action)) => (Some(shown), sentence(action)),
        Some((key, action)) => (Some(key), sentence(action)),
        None => (None, sentence(prompt)),
    };
    let face = font::fitted(metrics.body, &action, 0, canvas.width * 3 / 4);
    let pad = face.cap as i32 * 3 / 5;
    let key_width = key.map_or(0, |key| face.width(key, 0) as i32 + 2 * pad);
    let gap = key.map_or(0, |_| pad * 2);
    let total = key_width + gap + face.width(&action, 0) as i32;
    let x = (canvas.width as i32 - total) / 2;
    let y = canvas.height as i32 * 74 / 100;
    canvas.fill(
        (x - pad, y - 2 * pad),
        (x + total + pad, y + face.cap as i32 + 2 * pad),
        faded([0, 0, 0, 150], alpha),
    );
    if let Some(key) = key {
        let line = (metrics.height / 540).max(1) as i32;
        let (top, bottom) = (y - pad, y + face.cap as i32 + pad);
        let color = faded(AMBER, alpha * 0.8);
        canvas.fill(
            (x, top),
            (x + key_width, bottom),
            faded([0, 0, 0, 150], alpha),
        );
        canvas.fill((x, top), (x + key_width, top + line), color);
        canvas.fill((x, bottom - line), (x + key_width, bottom), color);
        canvas.fill((x, top + line), (x + line, bottom - line), color);
        canvas.fill(
            (x + key_width - line, top + line),
            (x + key_width, bottom - line),
            color,
        );
        shadowed(canvas, face, key, (x + pad, y), 0, faded(AMBER, alpha));
    }
    shadowed(
        canvas,
        face,
        &action,
        (x + key_width + gap, y),
        0,
        faded(TEXT, alpha),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(hud: &Hud, ticks: u64) -> usize {
        let mut canvas = Canvas::new(1280, 720);
        hud.draw(&mut canvas, ticks);
        canvas.rects.len()
    }

    #[test]
    fn the_card_and_hints_fade_and_then_nothing_is_left() {
        let hud = Hud::default();
        assert!(drawn(&hud, 0) > drawn(&hud, CARD_TICKS));
        assert!(drawn(&hud, CARD_TICKS) > 0);
        assert_eq!(drawn(&hud, HINT_TICKS), 0);
    }

    #[test]
    fn the_lamp_keys_show_for_a_while_from_the_moment_the_lamp_is_taken() {
        let mut hud = Hud::default();
        hud.lamp(false);
        assert_eq!(drawn(&hud, HINT_TICKS), 0);
        hud.lamp(true);
        assert!(drawn(&hud, HINT_TICKS) > 0);
        for _ in 0..HINT_TICKS {
            hud.lamp(true);
        }
        assert_eq!(drawn(&hud, HINT_TICKS), 0);
    }

    #[test]
    fn a_prompt_fades_in_and_out() {
        let mut hud = Hud::default();
        let level = |hud: &Hud| hud.level;
        hud.tick(Some("E  POUR FUEL"), 0);
        assert_eq!(level(&hud), 1);
        for _ in 0..40 {
            hud.tick(Some("E  POUR FUEL"), 0);
        }
        assert_eq!(level(&hud), PROMPT_FADE);
        assert!(drawn(&hud, HINT_TICKS) > 0);
        hud.tick(None, 0);
        assert_eq!(level(&hud), PROMPT_FADE - 1);
        for _ in 0..40 {
            hud.tick(None, 0);
        }
        assert_eq!(drawn(&hud, HINT_TICKS), 0);
    }

    #[test]
    fn the_work_bar_grows_with_the_work_and_fits_every_frame() {
        for (width, height) in [(320, 240), (1280, 720), (2048, 1152), (720, 1280)] {
            let widest = |done| {
                let mut hud = Hud::default();
                hud.work(Some((done, 10)));
                let mut canvas = Canvas::new(width, height);
                hud.draw(&mut canvas, HINT_TICKS);
                assert_eq!(canvas.spilled, 0, "{width}x{height}");
                canvas.rects.len()
            };
            assert!(widest(5) > widest(0));
        }
        let mut hud = Hud::default();
        hud.work(Some((3, 10)));
        hud.work(None);
        assert_eq!(drawn(&hud, HINT_TICKS), 0);
    }

    #[test]
    fn the_can_count_shows_only_after_it_changes() {
        let mut hud = Hud::default();
        hud.tick(None, 0);
        assert_eq!(drawn(&hud, HINT_TICKS), 0);
        hud.tick(None, 1);
        assert!(drawn(&hud, HINT_TICKS) > 0);
        for _ in 0..CANS_TICKS {
            hud.tick(None, 1);
        }
        assert_eq!(drawn(&hud, HINT_TICKS), 0);
        hud.tick(None, 0);
        assert!(drawn(&hud, HINT_TICKS) > 0);
    }

    #[test]
    fn the_card_prompt_and_count_fit_every_frame() {
        for (width, height) in [(320, 240), (1280, 720), (2048, 1152), (720, 1280)] {
            for prompt in [
                "E  PICK UP FUEL",
                "E  START GENERATOR",
                "E  STOP GENERATOR",
                "NO FUEL",
                "HOLD E  NO POWER, CRANK IT BY HAND",
                "E  TAKE THE PROP",
                "E  PROP THE ROOF",
                "E  KNOCK THE PROP OUT, THE ROOF FALLS",
            ] {
                let mut hud = Hud::default();
                for _ in 0..PROMPT_FADE {
                    hud.tick(Some(prompt), 4);
                }
                let mut canvas = Canvas::new(width, height);
                hud.draw(&mut canvas, 0);
                assert_eq!(canvas.spilled, 0, "{prompt} {width}x{height}");
            }
        }
    }

    #[test]
    fn prompts_read_as_sentences() {
        assert_eq!(sentence("PICK UP FUEL"), "Pick up fuel");
        assert_eq!(sentence("ÉL ESTÁ AQUÍ"), "Él está aquí");
        assert_eq!(sentence(""), "");
    }
}
