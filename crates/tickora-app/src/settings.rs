use std::path::{Path, PathBuf};

use tickora_render::tone::{self, LEAST_RESOLUTION, WHOLE_RESOLUTION};
use tickora_render::{Display, Relief};

use crate::canvas::Canvas;
use crate::font;
use crate::game::Preferences;
use crate::options::Options;
use crate::paint::Metrics;
use crate::report;
use crate::screens::{Columns, Hit, Knob, Look};
use crate::store::{self, Stored, flag, listed, turned, within};
use crate::words::{Language, Words};

pub const FILE: &str = "settings.txt";
pub const BRIGHTNESS: (i32, i32) = (-5, 5);
pub const VOLUME_STEPS: u32 = 10;
pub const SENSITIVITY: (f64, f64) = (0.1, 5.0);
pub const FRAME_LIMITS: [u32; 5] = [0, 30, 60, 120, 144];
const SENSITIVITY_STEP: f64 = 0.1;
const GAMMA_STEP: f64 = 0.1;
pub const RESOLUTION_SCALE: (u32, u32) = (LEAST_RESOLUTION, WHOLE_RESOLUTION);
const RESOLUTION_STEP: i32 = 5;
const VIEW_WIDTH_STEP: i32 = 2;
const LONGEST_CODE: usize = 40;
const MARKS: [&str; 2] = ["faint", "clear"];

pub fn relief_name(relief: Relief) -> &'static str {
    match relief {
        Relief::Off => "Off",
        Relief::Simple => "Simple",
        Relief::Full => "Full",
    }
}

pub fn gamma(brightness: i32) -> f32 {
    (tone::DEFAULT_GAMMA + GAMMA_STEP * f64::from(brightness)) as f32
}

pub fn gain(volume: u32) -> f32 {
    let fraction = volume as f32 / VOLUME_STEPS as f32;
    fraction * fraction
}

pub fn next_view_width(now: i32, direction: i32, (least, most): (i32, i32)) -> i32 {
    (now + direction * VIEW_WIDTH_STEP).clamp(least, most)
}

pub fn next_resolution_scale(now: u32, direction: i32) -> u32 {
    let next = now.saturating_add_signed(direction * RESOLUTION_STEP);
    next.clamp(RESOLUTION_SCALE.0, RESOLUTION_SCALE.1)
}

pub fn next_sensitivity(now: f64, direction: i32) -> f64 {
    let steps = (now / SENSITIVITY_STEP).round() + f64::from(direction);
    ((steps * SENSITIVITY_STEP * 10.0).round() / 10.0).clamp(SENSITIVITY.0, SENSITIVITY.1)
}

pub fn share_of(now: f64, (least, most): (f64, f64)) -> f64 {
    ((now - least) / (most - least)).clamp(0.0, 1.0)
}

pub fn resolution_filled(now: u32) -> f64 {
    let (least, most) = RESOLUTION_SCALE;
    share_of(now.into(), (least.into(), most.into()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Volume,
    Brightness,
    ViewWidth,
    Fullscreen,
    ResolutionScale,
    VSync,
    FrameLimit,
    Relief,
    Sensitivity,
    InvertY,
    Language,
}

impl Field {
    pub const ALL: [Field; 10] = [
        Field::Volume,
        Field::Brightness,
        Field::ViewWidth,
        Field::Fullscreen,
        Field::ResolutionScale,
        Field::VSync,
        Field::FrameLimit,
        Field::Relief,
        Field::Sensitivity,
        Field::InvertY,
        Field::Language,
    ];

    pub fn is_slider(self) -> bool {
        matches!(
            self,
            Field::Volume
                | Field::Brightness
                | Field::ViewWidth
                | Field::ResolutionScale
                | Field::Sensitivity
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Field::Volume => "Volume",
            Field::Brightness => "Brightness",
            Field::ViewWidth => "Width of the view",
            Field::Fullscreen => "Fullscreen",
            Field::ResolutionScale => "Resolution scale",
            Field::VSync => "VSync",
            Field::FrameLimit => "Frame limit",
            Field::Relief => "Depth in walls",
            Field::Sensitivity => "Mouse sensitivity",
            Field::InvertY => "Invert Y",
            Field::Language => "Language",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub volume: u32,
    pub brightness: i32,
    pub view_width: Option<i32>,
    pub fullscreen: bool,
    pub resolution_scale: u32,
    pub vsync: bool,
    pub frame_limit: u32,
    pub relief: Relief,
    pub sensitivity: f64,
    pub invert_y: bool,
    pub language: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            volume: VOLUME_STEPS,
            brightness: 0,
            view_width: None,
            fullscreen: false,
            resolution_scale: RESOLUTION_SCALE.1,
            vsync: true,
            frame_limit: 0,
            relief: Relief::default(),
            sensitivity: 1.0,
            invert_y: false,
            language: None,
        }
    }
}

impl Stored for Settings {
    fn to_text(&self) -> String {
        let mut text = format!(
            "volume={}\nbrightness={}\nfullscreen={}\nresolution_scale={}\nvsync={}\nframe_limit={}\ndepth_in_walls={}\nsensitivity={}\ninvert_y={}\n",
            self.volume,
            self.brightness,
            self.fullscreen,
            self.resolution_scale,
            self.vsync,
            self.frame_limit,
            self.relief.name(),
            self.sensitivity,
            self.invert_y,
        );
        if let Some(width) = self.view_width {
            text += &format!("view_width={width}\n");
        }
        if let Some(language) = &self.language {
            text += &format!("language={language}\n");
        }
        text
    }

    fn read(&mut self, name: &str, value: &str) -> bool {
        match name {
            "volume" => within(value, 0, VOLUME_STEPS, &mut self.volume),
            "brightness" => within(value, BRIGHTNESS.0, BRIGHTNESS.1, &mut self.brightness),
            "fullscreen" => flag(value, &mut self.fullscreen),
            "resolution_scale" => within(
                value,
                RESOLUTION_SCALE.0,
                RESOLUTION_SCALE.1,
                &mut self.resolution_scale,
            ),
            "vsync" => flag(value, &mut self.vsync),
            "frame_limit" => listed(value, &FRAME_LIMITS, &mut self.frame_limit),
            "depth_in_walls" => Relief::parse(value)
                .map(|relief| self.relief = relief)
                .is_some(),
            "sensitivity" => within(value, SENSITIVITY.0, SENSITIVITY.1, &mut self.sensitivity),
            "invert_y" => flag(value, &mut self.invert_y),
            "view_width" => {
                let mut width = 0;
                let is_read = within(value, 1, 179, &mut width);
                self.view_width = is_read.then_some(width).or(self.view_width);
                is_read
            }
            "language" => {
                let is_read = is_a_code(value);
                self.language = is_read.then(|| value.to_string()).or(self.language.take());
                is_read
            }
            _ => false,
        }
    }
}

fn is_a_code(text: &str) -> bool {
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
    !text.is_empty() && text.len() <= LONGEST_CODE && text.chars().all(is_plain)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewWidths {
    pub least: i32,
    pub usual: i32,
    pub most: i32,
}

#[derive(Clone, Debug)]
pub struct Chosen {
    kept: Settings,
    widths: ViewWidths,
    file: Option<PathBuf>,
    sensitivity_of_the_start: Option<f64>,
    is_windowed: bool,
    languages: Vec<Language>,
    words: Words,
}

impl Chosen {
    pub fn open(options: &Options, widths: ViewWidths) -> Chosen {
        let folder = options
            .data
            .as_deref()
            .filter(|_| options.measure.is_none());
        let file = folder.map(|folder: &Path| folder.join(FILE));
        let (kept, messages) = file.as_deref().map(store::load).unwrap_or_default();
        for message in messages {
            report::note(message);
        }
        Chosen {
            kept,
            widths,
            file,
            sensitivity_of_the_start: options.sensitivity,
            is_windowed: options.size.is_some(),
            languages: Vec::new(),
            words: Words::default(),
        }
    }

    pub fn with_languages(mut self, languages: Vec<Language>) -> Chosen {
        self.languages = languages;
        self.speak();
        self
    }

    fn speak(&mut self) {
        self.words = Words::new(&self.languages, self.language());
    }

    fn language(&self) -> usize {
        let code = self.kept.language.as_ref();
        let mut languages = self.languages.iter();
        languages
            .position(|language| Some(&language.code) == code)
            .unwrap_or(0)
    }

    pub fn words(&self) -> &Words {
        &self.words
    }

    pub fn offers(&self, field: Field) -> bool {
        field != Field::Language || self.languages.len() > 1
    }

    pub fn now(&self) -> Settings {
        let kept = self.kept.clone();
        Settings {
            sensitivity: self.sensitivity_of_the_start.unwrap_or(kept.sensitivity),
            fullscreen: kept.fullscreen && !self.is_windowed,
            ..kept
        }
    }

    pub fn view_width(&self) -> i32 {
        let ViewWidths { least, usual, most } = self.widths;
        self.kept.view_width.unwrap_or(usual).clamp(least, most)
    }

    pub fn display(&self) -> Display {
        Display {
            gamma: gamma(self.kept.brightness),
            relief: self.kept.relief,
            resolution_scale: self.kept.resolution_scale,
            ..Display::default()
        }
    }

    pub fn shaders(&self) -> u64 {
        self.kept.relief as u64
    }

    pub fn preferences(&self) -> Preferences {
        let now = self.now();
        Preferences {
            fullscreen: now.fullscreen,
            vsync: now.vsync,
            frame_limit: now.frame_limit,
            gain: gain(now.volume),
        }
    }

    pub fn turn(&mut self, field: Field, direction: i32) {
        let now = self.now();
        let codes: Vec<&String> = self.languages.iter().map(|it| &it.code).collect();
        let language = codes.get(self.language()).copied();
        let language = language.map(|language| turned(&codes, language, direction).clone());
        let kept = &mut self.kept;
        match field {
            Field::Volume => {
                let next = kept.volume.saturating_add_signed(direction);
                kept.volume = next.min(VOLUME_STEPS);
            }
            Field::Brightness => {
                kept.brightness = (kept.brightness + direction).clamp(BRIGHTNESS.0, BRIGHTNESS.1);
            }
            Field::ViewWidth => {
                let ViewWidths { least, usual, most } = self.widths;
                let width = kept.view_width.unwrap_or(usual);
                kept.view_width = Some(next_view_width(width, direction, (least, most)));
            }
            Field::Fullscreen => {
                kept.fullscreen = !now.fullscreen;
                self.is_windowed = false;
            }
            Field::ResolutionScale => {
                kept.resolution_scale = next_resolution_scale(kept.resolution_scale, direction);
            }
            Field::VSync => kept.vsync = !kept.vsync,
            Field::FrameLimit => {
                kept.frame_limit = turned(&FRAME_LIMITS, kept.frame_limit, direction);
            }
            Field::Relief => kept.relief = turned(&Relief::ALL, kept.relief, direction),
            Field::Sensitivity => {
                kept.sensitivity = next_sensitivity(now.sensitivity, direction);
                self.sensitivity_of_the_start = None;
            }
            Field::InvertY => kept.invert_y = !kept.invert_y,
            Field::Language => kept.language = language.or(kept.language.take()),
        }
        if field == Field::Language {
            self.speak();
        }
        if let Some(file) = &self.file
            && let Err(error) = store::save(file, &self.kept)
        {
            report::note(format!("settings not saved: {error}"));
        }
    }

    pub fn shown(&self, field: Field) -> String {
        let now = self.now();
        let switch = |on: bool| {
            let word = if on { "On" } else { "Off" };
            self.words.of(word).into_owned()
        };
        match field {
            Field::Volume => now.volume.to_string(),
            Field::Brightness => format!("{:+}", now.brightness).replace("+0", "0"),
            Field::ViewWidth => self.view_width().to_string(),
            Field::Fullscreen => switch(now.fullscreen),
            Field::ResolutionScale => now.resolution_scale.to_string(),
            Field::VSync => switch(now.vsync),
            Field::FrameLimit if now.frame_limit == 0 => switch(false),
            Field::FrameLimit => now.frame_limit.to_string(),
            Field::Relief => self.words.of(relief_name(now.relief)).into_owned(),
            Field::Sensitivity => format!("{:.1}", now.sensitivity),
            Field::InvertY => switch(now.invert_y),
            Field::Language => {
                let language = self.languages.get(self.language());
                language.map_or(String::new(), |language| language.name.clone())
            }
        }
    }

    fn filled(&self, field: Field) -> Option<f64> {
        let now = self.now();
        let whole = |(least, most): (i32, i32)| (f64::from(least), f64::from(most));
        match field {
            Field::Volume => Some(f64::from(now.volume) / f64::from(VOLUME_STEPS)),
            Field::Brightness => Some(share_of(now.brightness.into(), whole(BRIGHTNESS))),
            Field::ViewWidth => {
                let range = whole((self.widths.least, self.widths.most));
                Some(share_of(self.view_width().into(), range))
            }
            Field::ResolutionScale => Some(resolution_filled(now.resolution_scale)),
            Field::Sensitivity => Some(share_of(now.sensitivity, SENSITIVITY)),
            _ => None,
        }
    }

    pub fn draw(
        &self,
        canvas: &mut Canvas,
        look: &Look,
        fields: &[Field],
        selected: usize,
    ) -> Vec<Hit> {
        let metrics = Metrics::new(canvas.width, canvas.height);
        let (width, height) = (canvas.width as i32, canvas.height as i32);
        let face = font::face(metrics.small);
        let small = face.size as i32;
        let room = width - metrics.margin * 3 / 2 - small * 12;
        let room = u32::try_from(room).unwrap_or(0);
        let labels = fields.iter().map(|field| self.words.of(field.label()));
        let labels: Vec<String> = labels.map(|label| face.shortened(&label, room)).collect();
        let widths = labels.iter().map(|label| face.width(label, 0));
        let widest = widths.max().unwrap_or(0) as i32;
        let columns = Columns {
            label: metrics.margin,
            value: metrics.margin + widest + small * 2,
            group: small * 10,
        };
        let top = height * 24 / 100;
        let step = (small * 7 / 4).min(height * 46 / 100 / fields.len().max(1) as i32);
        let mut hits = Vec::new();
        for (index, (field, label)) in fields.iter().zip(&labels).enumerate() {
            let value = self.shown(*field);
            let knob = Knob {
                label,
                value: &value,
                filled: self.filled(*field),
            };
            let y = top + index as i32 * step;
            let row = (index, index == selected);
            look.knob(canvas, &metrics, columns, (y, step), row, &knob, &mut hits);
        }
        let is_brightness = fields.get(selected) == Some(&Field::Brightness);
        let left = columns.value + columns.group + small * 2;
        let room = width - metrics.margin / 2 - left;
        if is_brightness && room > small * 5 {
            let panel = (left, top, room.min(small * 12), small * 7);
            let [dark, light] = MARKS.map(|mark| self.words.of(mark));
            let shown = (gamma(self.kept.brightness), [&*dark, &*light]);
            look.calibration_panel(canvas, &metrics, shown, panel);
        }
        let back = top + fields.len() as i32 * step + metrics.body as i32 / 2;
        let is_back = (selected == fields.len()).then_some(0);
        let word = self.words.of("Back");
        look.column(canvas, &metrics, &[&*word], is_back, back, &mut hits);
        if let Some(hit) = hits.last_mut() {
            hit.index = fields.len();
        }
        hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::an_empty_and_a_long_language;

    const WIDTHS: ViewWidths = ViewWidths {
        least: 60,
        usual: 78,
        most: 100,
    };

    #[test]
    fn every_setting_is_changed_kept_and_read_again() {
        let data = std::env::temp_dir().join(format!("tickora-chosen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let options = Options {
            data: Some(data.clone()),
            sensitivity: Some(3.0),
            size: Some((640, 360)),
            ..Options::default()
        };
        let open = |options: &Options| {
            Chosen::open(options, WIDTHS).with_languages(an_empty_and_a_long_language())
        };
        let mut chosen = open(&options);
        let before = Field::ALL.map(|field| chosen.shown(field));
        for field in Field::ALL {
            chosen.turn(field, -1);
        }
        let after = Field::ALL.map(|field| chosen.shown(field));
        assert!(
            before
                .iter()
                .zip(&after)
                .all(|(before, after)| before != after)
        );
        let again = Options {
            data: Some(data.clone()),
            ..Options::default()
        };
        let again = open(&again);
        assert_eq!(Field::ALL.map(|field| again.shown(field)), after);
        assert_eq!(again.shown(Field::Language), "The language long");
        assert_eq!(again.words().of("Volume"), "Volume Volume");
        assert_eq!(again.shown(Field::Sensitivity), "2.9");
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn a_slider_stops_at_its_ends_and_shows_its_number() {
        let mut chosen = Chosen::open(&Options::default(), WIDTHS);
        for (field, ends) in [
            (Field::Volume, ["0", "10"]),
            (Field::Brightness, ["-5", "+5"]),
            (Field::ViewWidth, ["60", "100"]),
            (Field::ResolutionScale, ["25", "100"]),
            (Field::Sensitivity, ["0.1", "5.0"]),
        ] {
            for (direction, end) in [-1, 1].into_iter().zip(ends) {
                (0..80).for_each(|_| chosen.turn(field, direction));
                assert_eq!(chosen.shown(field), end);
                let filled = chosen.filled(field).unwrap();
                assert_eq!(filled, f64::from(direction.max(0)));
            }
        }
    }

    #[test]
    fn the_depth_in_walls_reaches_the_picture_and_asks_for_its_shaders() {
        let mut chosen = Chosen::open(&Options::default(), WIDTHS);
        let mut shaders = Vec::new();
        for (shown, relief) in [
            ("Full", Relief::Full),
            ("Simple", Relief::Simple),
            ("Off", Relief::Off),
        ] {
            assert_eq!(chosen.shown(Field::Relief), shown);
            assert_eq!(chosen.display().relief, relief);
            assert!(!shaders.contains(&chosen.shaders()));
            shaders.push(chosen.shaders());
            chosen.turn(Field::Relief, -1);
        }
    }

    #[test]
    fn a_language_that_is_gone_gives_the_first_one_and_is_not_forgotten() {
        let mut chosen = Chosen::open(&Options::default(), WIDTHS);
        assert!(chosen.kept.read("language", "elvish"));
        assert!(!chosen.kept.read("language", "../elvish"));
        let chosen = chosen.with_languages(an_empty_and_a_long_language());
        assert_eq!(chosen.shown(Field::Language), "The language en");
        assert!(chosen.kept.to_text().contains("language=elvish\n"));
        assert!(chosen.offers(Field::Language));
        assert!(!Chosen::open(&Options::default(), WIDTHS).offers(Field::Language));
    }

    #[test]
    fn every_row_stays_in_the_picture() {
        let chosen = Chosen::open(&Options::default(), WIDTHS);
        let mut chosen = chosen.with_languages(an_empty_and_a_long_language());
        chosen.turn(Field::Language, -1);
        for (width, height) in [
            (320, 240),
            (640, 360),
            (1280, 720),
            (720, 1280),
            (3840, 2160),
        ] {
            for selected in 0..=Field::ALL.len() {
                let mut canvas = Canvas::new(width, height);
                let hits = chosen.draw(&mut canvas, &Look::PLAIN, &Field::ALL, selected);
                assert_eq!(canvas.spilled, 0, "{width}x{height} {selected}");
                assert_eq!(hits.last().unwrap().index, Field::ALL.len());
            }
        }
    }
}
