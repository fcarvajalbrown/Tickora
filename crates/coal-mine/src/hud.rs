use tickora_app::canvas::Canvas;
use tickora_app::font;
use tickora_app::paint::{BEHIND_WORDS, DIM, Metrics, TEXT, faded, plate, shadowed};
use tickora_app::{Device, Names, PadButton};
use tickora_mine::component::Player;
use tickora_mine::{Language, Mine, Outcome, Words};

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
        "F lamp    Q glow or beam    Hold R to wind    Hold E to crank",
        "F luz    Q halo o haz    Mantén R, cuerda    Mantén E, jaula",
    ),
];
pub const PAD_HINTS: [Words; 2] = [
    Words::new(
        "Left stick walk    {LT} run    {RB} use    {Menu} pause",
        "Palanca izq. andar    {LT} correr    {RB} usar    {Menu} pausa",
    ),
    Words::new(
        "{X} lamp    {LB} shutter    Hold {Y} wind, {RB} crank",
        "{X} luz    {LB} haz    Mantén {Y} cuerda, {RB} jaula",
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
    let (charge, full) = mine.lamp_charge();
    if let Some(dream) = mine.dream() {
        let winding = dream.get::<Player>(dream.player()).winding;
        return winding.then(|| (dream.lamp().charge, full));
    }
    if mine.cage_is_coming() && mine.by_the_lift() {
        return Some(mine.cage_fraction());
    }
    let winding = mine.get::<Player>(mine.player()).winding;
    (winding && mine.outcome() == Outcome::Playing).then_some((charge, full))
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
        self.draw_goal(canvas, run_ticks, 0);
        self.draw_help(canvas, run_ticks);
    }

    pub fn draw_in(&self, canvas: &mut Canvas, mine: &Mine, run_ticks: u64, taken: i32) {
        if mine.dream().is_none() {
            self.draw_goal(canvas, run_ticks, taken);
        }
        self.draw_help(canvas, run_ticks);
    }

    fn draw_goal(&self, canvas: &mut Canvas, run_ticks: u64, taken: i32) {
        let metrics = Metrics::new(canvas.width, canvas.height);
        let (width, height) = (canvas.width as i32, canvas.height as i32);
        let card = remaining(run_ticks, CARD_TICKS, CARD_FADE);
        if card > 0.0 {
            let top = (height * 22 / 100).max(taken + metrics.small as i32);
            for (index, (line, color)) in GOAL.iter().zip([TEXT, DIM]).enumerate() {
                let line = line.within(self.language);
                let wanted = [metrics.body, metrics.small][index];
                let face = font::fitted(wanted, line, 0, canvas.width * 9 / 10);
                let long = face.width(line, 0);
                let x = (width - long as i32) / 2;
                let y = top + index as i32 * metrics.body as i32 * 3 / 2;
                plate(canvas, face, (x, y), (long, 1), card);
                shadowed(canvas, face, line, (x, y), 0, faded(color, card));
            }
        }
    }

    fn draw_help(&self, canvas: &mut Canvas, run_ticks: u64) {
        let metrics = Metrics::new(canvas.width, canvas.height);
        let (width, height) = (canvas.width as i32, canvas.height as i32);
        for (line, age) in [Some(run_ticks), self.since_lamp].into_iter().enumerate() {
            let left = age.map_or(0.0, |age| remaining(age, HINT_TICKS, CARD_FADE));
            if left > 0.0 {
                hint_line(
                    canvas,
                    &metrics,
                    line,
                    (self.language, self.device),
                    faded(DIM, left),
                    true,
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
            let long = face.width(&text, 0);
            let x = width - metrics.margin - long as i32;
            let y = height * 82 / 100;
            plate(canvas, face, (x, y), (long, 1), alpha);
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
        hint_line(canvas, metrics, index, read, color, false);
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
    has_a_plate: bool,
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
    let long = face.width(&line, 0);
    let x = (canvas.width as i32 - long as i32) / 2;
    let size = face.size as i32;
    let first = (canvas.height as i32 * 89 / 100).min(canvas.height as i32 - size * 3);
    let y = first + index as i32 * size * 3 / 2;
    if has_a_plate {
        let opacity = f64::from(color[3]) / 255.0;
        plate(canvas, face, (x, y), (long, 1), opacity);
    }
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

fn key_and_action(shown: &str, prompt: &str) -> (Option<String>, String) {
    let Some((key, action)) = prompt.split_once("  ") else {
        return (None, sentence(prompt));
    };
    let key = key
        .strip_suffix(PROMPT_KEY)
        .map_or_else(|| key.to_string(), |before| format!("{before}{shown}"));
    (Some(key), sentence(action))
}

fn draw_prompt(canvas: &mut Canvas, metrics: &Metrics, (shown, prompt): (&str, &str), alpha: f64) {
    let (key, action) = key_and_action(shown, prompt);
    let key = key.as_deref();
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
        faded(BEHIND_WORDS, alpha),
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
    use tickora_core::input::InputEvent;
    use tickora_core::rng::Rng;
    use tickora_core::sim::Sim;
    use tickora_mine::dream::words::Line;
    use tickora_mine::sim::DREAM_AFTER_TICKS;
    use tickora_mine::{Command, Start};

    use super::*;

    const DEVICES: [Device; 3] = [
        Device::Keys,
        Device::Pad(Names::Xbox),
        Device::Pad(Names::PlayStation),
    ];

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
                Line::TurnTheCrank.words().english,
                Line::TurnTheCrank.words().spanish,
            ] {
                for device in DEVICES {
                    let mut hud = Hud::default();
                    hud.held(device);
                    for _ in 0..PROMPT_FADE {
                        hud.tick(Some(prompt), 4);
                    }
                    let mut canvas = Canvas::new(width, height);
                    hud.draw(&mut canvas, 0);
                    assert_eq!(canvas.spilled, 0, "{prompt} {width}x{height}");
                }
            }
        }
    }

    #[test]
    fn a_crank_prompt_names_the_button_of_the_controller() {
        let key = |shown, language| {
            let prompt = Line::TurnTheCrank.words().within(language);
            key_and_action(shown, prompt).0.unwrap()
        };
        assert_eq!(key("E", Language::English), "HOLD E");
        assert_eq!(key("RB", Language::English), "HOLD RB");
        assert_eq!(key("R1", Language::Spanish), "MANT\u{c9}N R1");
        let (key, action) = key_and_action("RB", "E  POUR FUEL");
        assert_eq!((key.as_deref(), action.as_str()), (Some("RB"), "Pour fuel"));
        assert_eq!(key_and_action("RB", "NO FUEL").0, None);
    }

    #[test]
    fn the_winding_bar_follows_the_lamp_he_holds_in_the_dream() {
        let mut rng = Rng::new(1, 1);
        let mut step = |mine: &mut Mine, tick, inputs: &[Command]| {
            let events: Vec<_> = inputs
                .iter()
                .map(|&input| InputEvent { tick, input })
                .collect();
            mine.step(tick, &events, &mut rng);
        };
        let mut mine = Mine::starting(1, Start::Underground);
        step(&mut mine, 0, &[Command::Wind(true)]);
        assert_eq!(working(&mine), Some(mine.lamp_charge()));
        let mut mine = mine.escaped();
        assert_eq!(working(&mine), None);
        for tick in 1..=DREAM_AFTER_TICKS + 1 {
            step(&mut mine, tick, &[]);
        }
        assert!(mine.dream().is_some());
        assert_eq!(working(&mine), None);
        step(&mut mine, DREAM_AFTER_TICKS + 2, &[Command::Wind(true)]);
        let charge = mine.dream().unwrap().lamp().charge;
        assert_eq!(working(&mine), Some((charge, mine.lamp_charge().1)));
    }

    #[test]
    fn prompts_read_as_sentences() {
        assert_eq!(sentence("PICK UP FUEL"), "Pick up fuel");
        assert_eq!(sentence("ÉL ESTÁ AQUÍ"), "Él está aquí");
        assert_eq!(sentence(""), "");
    }
}
