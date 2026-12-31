use std::borrow::Cow;
use std::cell::Cell;
use std::path::{Path, PathBuf};

use tickora_audio::{LEVEL_STEPS, Levels};
use tickora_render::{ColourBlind, Display, ParticleCount, tone};

use crate::canvas::Canvas;
use crate::font::{Face, Font, Letters};
use crate::game::Preferences;
use crate::options::Options;
use crate::report;
use crate::screens::{Columns, Hit, Knob, Look, rows_in_sight};
use crate::store::{self, Stored, flag, listed, turned, within};
use crate::words::{Language, Words};

pub const FILE: &str = "settings.txt";
pub const BRIGHTNESS: (i32, i32) = (-5, 5);
pub const VOLUME_STEPS: u32 = LEVEL_STEPS;
pub const HEAD_STEPS: u32 = 10;
pub const SENSITIVITY: (f64, f64) = (0.1, 5.0);
pub const FRAME_LIMITS: [u32; 5] = [0, 30, 60, 120, 144];
const SENSITIVITY_STEP: f64 = 0.1;
const GAMMA_STEP: f64 = 0.1;
const VIEW_WIDTH_STEP: i32 = 2;
const LEAST_PANEL: i32 = 5;
const LONGEST_CODE: usize = 40;
pub const TEXT_SIZES: [u32; 4] = [100, 120, 140, 160];
const MARKS: [&str; 2] = ["faint", "clear"];

pub fn gamma(brightness: i32) -> f32 {
    (tone::DEFAULT_GAMMA + GAMMA_STEP * f64::from(brightness)) as f32
}

pub fn gain(volume: u32) -> f32 {
    let fraction = volume as f32 / VOLUME_STEPS as f32;
    fraction * fraction
}

pub fn head_movement(steps: u32) -> f64 {
    f64::from(steps) / f64::from(HEAD_STEPS)
}

pub fn next_view_width(now: i32, direction: i32, (least, most): (i32, i32)) -> i32 {
    (now + direction * VIEW_WIDTH_STEP).clamp(least, most)
}

pub fn next_sensitivity(now: f64, direction: i32) -> f64 {
    let steps = (now / SENSITIVITY_STEP).round() + f64::from(direction);
    ((steps * SENSITIVITY_STEP * 10.0).round() / 10.0).clamp(SENSITIVITY.0, SENSITIVITY.1)
}

pub fn share_of(now: f64, (least, most): (f64, f64)) -> f64 {
    ((now - least) / (most - least)).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Volume,
    Brightness,
    ViewWidth,
    Fullscreen,
    VSync,
    FrameLimit,
    Particles,
    Mirrors,
    Sensitivity,
    InvertY,
    HoldToCrouch,
    HeadMovement,
    ColourBlind,
    Subtitles,
    TextSize,
    Language,
    MusicVolume,
    EffectsVolume,
    VoiceVolume,
    Headphones,
}

impl Field {
    pub const ALL: [Field; 20] = [
        Field::Volume,
        Field::Brightness,
        Field::ViewWidth,
        Field::Fullscreen,
        Field::VSync,
        Field::FrameLimit,
        Field::Particles,
        Field::Mirrors,
        Field::Sensitivity,
        Field::InvertY,
        Field::HoldToCrouch,
        Field::HeadMovement,
        Field::ColourBlind,
        Field::Subtitles,
        Field::TextSize,
        Field::Language,
        Field::MusicVolume,
        Field::EffectsVolume,
        Field::VoiceVolume,
        Field::Headphones,
    ];

    pub fn is_slider(self) -> bool {
        matches!(
            self,
            Field::Volume
                | Field::MusicVolume
                | Field::EffectsVolume
                | Field::VoiceVolume
                | Field::Brightness
                | Field::ViewWidth
                | Field::Sensitivity
                | Field::HeadMovement
                | Field::TextSize
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Field::Volume => "Volume",
            Field::MusicVolume => "Music",
            Field::EffectsVolume => "Effects",
            Field::VoiceVolume => "Voices",
            Field::Headphones => "Headphones",
            Field::Brightness => "Brightness",
            Field::ViewWidth => "Width of the view",
            Field::Fullscreen => "Fullscreen",
            Field::VSync => "VSync",
            Field::FrameLimit => "Frame limit",
            Field::Particles => "Particles",
            Field::Mirrors => "Mirrors",
            Field::Sensitivity => "Mouse sensitivity",
            Field::InvertY => "Invert Y",
            Field::HoldToCrouch => "Hold to crouch",
            Field::HeadMovement => "Head movement",
            Field::ColourBlind => "Colour-blind mode",
            Field::Subtitles => "Subtitles",
            Field::TextSize => "Text size",
            Field::Language => "Language",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Subtitles {
    Off,
    #[default]
    Speech,
    SpeechAndSounds,
}

impl Subtitles {
    pub const ALL: [Subtitles; 3] = [
        Subtitles::Off,
        Subtitles::Speech,
        Subtitles::SpeechAndSounds,
    ];

    fn name(self) -> &'static str {
        match self {
            Subtitles::Off => "off",
            Subtitles::Speech => "speech",
            Subtitles::SpeechAndSounds => "speech_and_sounds",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Subtitles::Off => "Off",
            Subtitles::Speech => "Speech",
            Subtitles::SpeechAndSounds => "Speech and sounds",
        }
    }

    pub fn shows(self, is_speech: bool) -> bool {
        match self {
            Subtitles::Off => false,
            Subtitles::Speech => is_speech,
            Subtitles::SpeechAndSounds => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub volume: u32,
    pub levels: Levels,
    pub brightness: i32,
    pub view_width: Option<i32>,
    pub fullscreen: bool,
    pub vsync: bool,
    pub frame_limit: u32,
    pub particles: ParticleCount,
    pub mirrors: bool,
    pub sensitivity: f64,
    pub invert_y: bool,
    pub hold_to_crouch: bool,
    pub head_movement: u32,
    pub colour_blind: ColourBlind,
    pub subtitles: Subtitles,
    pub text_size: u32,
    pub language: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            volume: VOLUME_STEPS,
            levels: Levels::FULL,
            brightness: 0,
            view_width: None,
            fullscreen: false,
            vsync: true,
            frame_limit: 0,
            particles: ParticleCount::default(),
            mirrors: true,
            sensitivity: 1.0,
            invert_y: false,
            hold_to_crouch: false,
            head_movement: HEAD_STEPS,
            colour_blind: ColourBlind::default(),
            subtitles: Subtitles::default(),
            text_size: TEXT_SIZES[0],
            language: None,
        }
    }
}

impl Stored for Settings {
    fn to_text(&self) -> String {
        let mut text = format!(
            "volume={}\nbrightness={}\nfullscreen={}\nvsync={}\nframe_limit={}\nparticles={}\nmirrors={}\nsensitivity={}\ninvert_y={}\nhold_to_crouch={}\nhead_bob={}\ncolour_blind={}\nsubtitles={}\ntext_size={}\n",
            self.volume,
            self.brightness,
            self.fullscreen,
            self.vsync,
            self.frame_limit,
            self.particles.name(),
            self.mirrors,
            self.sensitivity,
            self.invert_y,
            self.hold_to_crouch,
            self.head_movement,
            colour_blind_name(self.colour_blind),
            self.subtitles.name(),
            self.text_size,
        );
        let Levels {
            music,
            effects,
            voices,
            headphones,
        } = self.levels;
        text += &format!("music={music}\neffects={effects}\nvoices={voices}\n");
        text += &format!("headphones={headphones}\n");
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
            "music" => within(value, 0, VOLUME_STEPS, &mut self.levels.music),
            "effects" => within(value, 0, VOLUME_STEPS, &mut self.levels.effects),
            "voices" => within(value, 0, VOLUME_STEPS, &mut self.levels.voices),
            "headphones" => flag(value, &mut self.levels.headphones),
            "brightness" => within(value, BRIGHTNESS.0, BRIGHTNESS.1, &mut self.brightness),
            "fullscreen" => flag(value, &mut self.fullscreen),
            "vsync" => flag(value, &mut self.vsync),
            "frame_limit" => listed(value, &FRAME_LIMITS, &mut self.frame_limit),
            "particles" => {
                let known = ParticleCount::parse(value);
                self.particles = known.unwrap_or(self.particles);
                known.is_some()
            }
            "mirrors" => flag(value, &mut self.mirrors),
            "sensitivity" => within(value, SENSITIVITY.0, SENSITIVITY.1, &mut self.sensitivity),
            "invert_y" => flag(value, &mut self.invert_y),
            "hold_to_crouch" => flag(value, &mut self.hold_to_crouch),
            "head_bob" => within(value, 0, HEAD_STEPS, &mut self.head_movement),
            "colour_blind" => {
                let mut kinds = ColourBlind::ALL.into_iter();
                let known = kinds.find(|it| colour_blind_name(*it) == value);
                self.colour_blind = known.unwrap_or(self.colour_blind);
                known.is_some()
            }
            "subtitles" => {
                let known = Subtitles::ALL.into_iter().find(|it| it.name() == value);
                self.subtitles = known.unwrap_or(self.subtitles);
                known.is_some()
            }
            "text_size" => listed(value, &TEXT_SIZES, &mut self.text_size),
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

fn turn_steps(steps: &mut u32, direction: i32) {
    let next = steps.saturating_add_signed(direction);
    *steps = next.min(VOLUME_STEPS);
}

fn steps_filled(steps: u32) -> f64 {
    f64::from(steps) / f64::from(VOLUME_STEPS)
}

fn colour_blind_name(kind: ColourBlind) -> &'static str {
    match kind {
        ColourBlind::Off => "off",
        ColourBlind::Protanopia => "protanopia",
        ColourBlind::Deuteranopia => "deuteranopia",
        ColourBlind::Tritanopia => "tritanopia",
    }
}

fn colour_blind_label(kind: ColourBlind) -> &'static str {
    match kind {
        ColourBlind::Off => "Off",
        ColourBlind::Protanopia => "Protanopia",
        ColourBlind::Deuteranopia => "Deuteranopia",
        ColourBlind::Tritanopia => "Tritanopia",
    }
}

fn size_step(size: u32) -> usize {
    let known = TEXT_SIZES.iter().position(|it| *it == size);
    known.unwrap_or(0)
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
    font: &'static Font,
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
            font: Font::built_in(),
        }
    }

    pub fn with_font(self, font: &'static Font) -> Chosen {
        Chosen { font, ..self }
    }

    pub fn letters(&self) -> Letters {
        Letters::new(self.font, size_step(self.kept.text_size))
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
            colour_blind: self.kept.colour_blind,
            particles: self.kept.particles,
            mirrors: self.kept.mirrors,
            ..Display::default()
        }
    }

    pub fn head_movement(&self) -> f64 {
        head_movement(self.kept.head_movement)
    }

    pub fn preferences(&self) -> Preferences {
        let now = self.now();
        Preferences {
            fullscreen: now.fullscreen,
            vsync: now.vsync,
            frame_limit: now.frame_limit,
            gain: gain(now.volume),
            levels: now.levels,
        }
    }

    pub fn turn(&mut self, field: Field, direction: i32) {
        let now = self.now();
        let codes: Vec<&String> = self.languages.iter().map(|it| &it.code).collect();
        let language = codes.get(self.language()).copied();
        let language = language.map(|language| turned(&codes, language, direction).clone());
        let kept = &mut self.kept;
        match field {
            Field::Volume => turn_steps(&mut kept.volume, direction),
            Field::MusicVolume => turn_steps(&mut kept.levels.music, direction),
            Field::EffectsVolume => turn_steps(&mut kept.levels.effects, direction),
            Field::VoiceVolume => turn_steps(&mut kept.levels.voices, direction),
            Field::Headphones => kept.levels.headphones = !kept.levels.headphones,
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
            Field::VSync => kept.vsync = !kept.vsync,
            Field::FrameLimit => {
                kept.frame_limit = turned(&FRAME_LIMITS, kept.frame_limit, direction);
            }
            Field::Particles => {
                kept.particles = turned(&ParticleCount::ALL, kept.particles, direction);
            }
            Field::Mirrors => kept.mirrors = !kept.mirrors,
            Field::Sensitivity => {
                kept.sensitivity = next_sensitivity(now.sensitivity, direction);
                self.sensitivity_of_the_start = None;
            }
            Field::InvertY => kept.invert_y = !kept.invert_y,
            Field::HoldToCrouch => kept.hold_to_crouch = !kept.hold_to_crouch,
            Field::HeadMovement => {
                let next = kept.head_movement.saturating_add_signed(direction);
                kept.head_movement = next.min(HEAD_STEPS);
            }
            Field::ColourBlind => {
                kept.colour_blind = turned(&ColourBlind::ALL, kept.colour_blind, direction);
            }
            Field::Subtitles => {
                kept.subtitles = turned(&Subtitles::ALL, kept.subtitles, direction);
            }
            Field::TextSize => {
                let next = size_step(kept.text_size).saturating_add_signed(direction as isize);
                kept.text_size = TEXT_SIZES[next.min(TEXT_SIZES.len() - 1)];
            }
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
            Field::MusicVolume => now.levels.music.to_string(),
            Field::EffectsVolume => now.levels.effects.to_string(),
            Field::VoiceVolume => now.levels.voices.to_string(),
            Field::Headphones => switch(now.levels.headphones),
            Field::Brightness => format!("{:+}", now.brightness).replace("+0", "0"),
            Field::ViewWidth => self.view_width().to_string(),
            Field::Fullscreen => switch(now.fullscreen),
            Field::VSync => switch(now.vsync),
            Field::FrameLimit if now.frame_limit == 0 => switch(false),
            Field::FrameLimit => now.frame_limit.to_string(),
            Field::Particles => {
                let label = match now.particles {
                    ParticleCount::Half => "Half",
                    ParticleCount::All => "All",
                };
                self.words.of(label).into_owned()
            }
            Field::Mirrors => switch(now.mirrors),
            Field::Sensitivity => format!("{:.1}", now.sensitivity),
            Field::InvertY => switch(now.invert_y),
            Field::HoldToCrouch => switch(now.hold_to_crouch),
            Field::HeadMovement => now.head_movement.to_string(),
            Field::ColourBlind => {
                let label = colour_blind_label(now.colour_blind);
                self.words.of(label).into_owned()
            }
            Field::Subtitles => self.words.of(now.subtitles.label()).into_owned(),
            Field::TextSize => format!("{}%", now.text_size),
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
            Field::Volume => Some(steps_filled(now.volume)),
            Field::MusicVolume => Some(steps_filled(now.levels.music)),
            Field::EffectsVolume => Some(steps_filled(now.levels.effects)),
            Field::VoiceVolume => Some(steps_filled(now.levels.voices)),
            Field::Brightness => Some(share_of(now.brightness.into(), whole(BRIGHTNESS))),
            Field::ViewWidth => {
                let range = whole((self.widths.least, self.widths.most));
                Some(share_of(self.view_width().into(), range))
            }
            Field::Sensitivity => Some(share_of(now.sensitivity, SENSITIVITY)),
            Field::HeadMovement => Some(head_movement(now.head_movement)),
            Field::TextSize => {
                Some(size_step(now.text_size) as f64 / (TEXT_SIZES.len() - 1) as f64)
            }
            _ => None,
        }
    }

    pub fn draw(
        &self,
        canvas: &mut Canvas,
        look: &Look,
        fields: &[Field],
        selected: usize,
        scrolled: &Cell<usize>,
    ) -> Vec<Hit> {
        let metrics = canvas.metrics();
        let (width, height) = (canvas.width as i32, canvas.height as i32);
        let labels = fields.iter().map(|field| self.words.of(field.label()));
        let labels: Vec<Cow<str>> = labels.collect();
        let widest = |face: &Face| {
            let widths = labels.iter().map(|label| face.width(label, 0) as i32);
            widths.max().unwrap_or(0)
        };
        let face = metrics.between((metrics.usual().small, metrics.small), |face| {
            let small = face.size as i32;
            let taken = metrics.margin + widest(face) + small * 14 + metrics.margin / 2;
            width - taken > small * LEAST_PANEL
        });
        let metrics = metrics.with_small(face);
        let small = face.size as i32;
        let room = width - metrics.margin * 3 / 2 - small * 12;
        let room = u32::try_from(room).unwrap_or(0);
        let columns = Columns {
            label: metrics.margin,
            value: metrics.margin + widest(face).min(room as i32) + small * 2,
            group: small * 10,
        };
        let top = height * 24 / 100;
        let usual_step = |share: i32| {
            let share = height * share / 100 / fields.len().max(1) as i32;
            (small * 7 / 4).min(share)
        };
        let crowded = usual_step(56).min(face.cap as i32 + 2);
        let (step, seen) = if metrics.letters.is_larger() {
            let step = usual_step(56).max(small * 5 / 4);
            let fits = usize::try_from(height * 56 / 100 / step).unwrap_or(0);
            (step, rows_in_sight(fields.len(), fits, selected, scrolled))
        } else {
            (usual_step(46).max(crowded), 0..fields.len())
        };
        let rows = seen.len() as i32;
        let mut hits = Vec::new();
        look.scroll_bar(canvas, &metrics, (top, step), fields.len(), &seen);
        for (place, index) in (0..).zip(seen) {
            let field = &fields[index];
            let label = face.shortened(&labels[index], room);
            canvas.cut += usize::from(label != labels[index]);
            let value = self.shown(*field);
            let knob = Knob {
                label: &label,
                value: &value,
                filled: self.filled(*field),
            };
            let y = top + place * step;
            let row = (index, index == selected);
            look.knob(canvas, &metrics, columns, (y, step), row, &knob, &mut hits);
        }
        let is_brightness = fields.get(selected) == Some(&Field::Brightness);
        let left = columns.value + columns.group + small * 2;
        let room = width - metrics.margin / 2 - left;
        if is_brightness && room > small * LEAST_PANEL {
            let panel = (left, top, room.min(small * 12), small * 7);
            let [dark, light] = MARKS.map(|mark| self.words.of(mark));
            let shown = (gamma(self.kept.brightness), [&*dark, &*light]);
            look.calibration_panel(canvas, &metrics, shown, panel);
        }
        let back = top + rows * step + metrics.body as i32 / 2;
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
            chosen.turn(field, if field == Field::TextSize { 1 } else { -1 });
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
            (Field::MusicVolume, ["0", "10"]),
            (Field::EffectsVolume, ["0", "10"]),
            (Field::VoiceVolume, ["0", "10"]),
            (Field::Brightness, ["-5", "+5"]),
            (Field::ViewWidth, ["60", "100"]),
            (Field::Sensitivity, ["0.1", "5.0"]),
            (Field::HeadMovement, ["0", "10"]),
            (Field::TextSize, ["100%", "160%"]),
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
    fn a_settings_file_without_the_mixer_sliders_means_full_volume() {
        let mut settings = Settings::default();
        assert!(settings.read("volume", "4"));
        assert_eq!(settings.levels, Levels::FULL);
        assert!(!settings.read("music", "11"));
        assert_eq!(settings.levels, Levels::FULL);
    }

    #[test]
    fn each_mixer_slider_reaches_its_own_group_and_leaves_the_volume_alone() {
        let mut chosen = Chosen::open(&Options::default(), WIDTHS);
        assert_eq!(chosen.preferences().levels, Levels::FULL);
        chosen.turn(Field::MusicVolume, -1);
        (0..2).for_each(|_| chosen.turn(Field::EffectsVolume, -1));
        (0..3).for_each(|_| chosen.turn(Field::VoiceVolume, -1));
        let wanted = Levels {
            music: 9,
            effects: 8,
            voices: 7,
            headphones: false,
        };
        assert_eq!(chosen.preferences().levels, wanted);
        assert_eq!(chosen.preferences().gain, 1.0);
    }

    #[test]
    fn headphones_are_off_until_a_player_turns_them_on() {
        let mut chosen = Chosen::open(&Options::default(), WIDTHS);
        assert!(!chosen.preferences().levels.headphones);
        assert_eq!(chosen.shown(Field::Headphones), "Off");
        chosen.turn(Field::Headphones, 1);
        assert!(chosen.preferences().levels.headphones);
        assert_eq!(chosen.shown(Field::Headphones), "On");
        assert!(chosen.kept.to_text().contains("headphones=true\n"));
        assert!(!chosen.kept.read("headphones", "loud"));
        assert!(chosen.kept.levels.headphones);
    }

    #[test]
    fn head_movement_and_the_colour_blind_mode_reach_the_picture_and_the_view() {
        let mut chosen = Chosen::open(&Options::default(), WIDTHS);
        assert_eq!(chosen.head_movement(), 1.0);
        assert_eq!(chosen.display(), Display::default());
        assert!(chosen.kept.read("head_bob", "0"));
        assert!(!chosen.kept.read("head_bob", "11"));
        assert_eq!(chosen.head_movement(), 0.0);
        for kind in ColourBlind::ALL {
            assert_eq!(chosen.display().colour_blind, kind);
            chosen.turn(Field::ColourBlind, 1);
        }
        assert!(!chosen.kept.read("colour_blind", "none of them"));
        assert_eq!(chosen.shown(Field::ColourBlind), "Off");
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
                let hits = chosen.draw(
                    &mut canvas,
                    &Look::PLAIN,
                    &Field::ALL,
                    selected,
                    &Cell::default(),
                );
                assert_eq!(canvas.spilled, 0, "{width}x{height} {selected}");
                assert_eq!(hits.last().unwrap().index, Field::ALL.len());
            }
        }
    }
}
