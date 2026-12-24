use std::fmt::Write;
use std::path::PathBuf;

use tickora_app::store::{self, Stored, flag, listed, turned, within};
use tickora_app::{Options, Preferences, data, report};
use tickora_render::{ShadowQuality, ViewMode, tone};

use crate::graphics::{self, FILTERING, Graphics, Preset};

pub const FILE: &str = "settings.txt";
pub const BRIGHTNESS: (i32, i32) = (-5, 5);
pub const VOLUME_STEPS: u32 = 10;
pub const HEAD_BOB_STEPS: u32 = 10;
pub const SENSITIVITY: (f64, f64) = (0.1, 5.0);
const SENSITIVITY_STEP: f64 = 0.1;
const GAMMA_STEP: f64 = 0.1;
pub const FRAME_LIMITS: [u32; 5] = [0, 30, 60, 120, 144];
const SHADOW_FILTERS: [ShadowQuality; 3] = [
    ShadowQuality::Low,
    ShadowQuality::Medium,
    ShadowQuality::High,
];
const VIEW_MODES: [ViewMode; 3] = [ViewMode::Lit, ViewMode::Unlit, ViewMode::Wireframe];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Quality,
    Shadows,
    ShadowFilter,
    ContactShadows,
    NormalMaps,
    Specular,
    Filtering,
    Fog,
    Haze,
    Bloom,
    Grain,
    Vignette,
    ColourGrade,
    BeamPattern,
    Fullscreen,
    Brightness,
    VSync,
    FrameLimit,
    Volume,
    Sensitivity,
    InvertY,
    Run,
    View,
    Stats,
}

impl Field {
    pub const ALL: [Field; 24] = [
        Field::Quality,
        Field::Shadows,
        Field::ShadowFilter,
        Field::ContactShadows,
        Field::NormalMaps,
        Field::Specular,
        Field::Filtering,
        Field::Fog,
        Field::Haze,
        Field::Bloom,
        Field::Grain,
        Field::Vignette,
        Field::ColourGrade,
        Field::BeamPattern,
        Field::Fullscreen,
        Field::Brightness,
        Field::VSync,
        Field::FrameLimit,
        Field::Volume,
        Field::Sensitivity,
        Field::InvertY,
        Field::Run,
        Field::View,
        Field::Stats,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Field::Quality => "Quality",
            Field::Shadows => "Shadows",
            Field::ShadowFilter => "Shadow edges",
            Field::ContactShadows => "Contact shadows",
            Field::NormalMaps => "Normal maps",
            Field::Specular => "Specular",
            Field::Filtering => "Texture filtering",
            Field::Fog => "Fog",
            Field::Haze => "Light haze",
            Field::Bloom => "Bloom",
            Field::Grain => "Film grain",
            Field::Vignette => "Vignette",
            Field::ColourGrade => "Colour grade",
            Field::BeamPattern => "Beam pattern",
            Field::Fullscreen => "Fullscreen",
            Field::Brightness => "Brightness",
            Field::VSync => "VSync",
            Field::FrameLimit => "Frame limit",
            Field::Volume => "Volume",
            Field::Sensitivity => "Mouse sensitivity",
            Field::InvertY => "Invert Y",
            Field::Run => "Run",
            Field::View => "View",
            Field::Stats => "Stats overlay",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Field::Quality => "Sets every graphics switch at once.",
            Field::Shadows => "Shadow maps from the lantern and the nearest lamp.",
            Field::ShadowFilter => "How many shadow samples soften the edges.",
            Field::ContactShadows => "Darker corners and edges where things touch.",
            Field::NormalMaps => "Relief on rock, timber, gravel and metal.",
            Field::Specular => "Shine where light glances off a surface.",
            Field::Filtering => "How surfaces are sampled at a slant and far off.",
            Field::Fog => "Distance and height fog.",
            Field::Haze => "Light scattered in the air inside the beams.",
            Field::Bloom => "Glow around the brightest lamps.",
            Field::Grain => "Noise that changes every tick.",
            Field::Vignette => "Darker corners.",
            Field::ColourGrade => "Takes some of the colour out.",
            Field::BeamPattern => "Rings and a ragged rim in the lantern beam.",
            Field::Fullscreen => "Fill the screen.",
            Field::Brightness => "Left mark barely there, right mark clear.",
            Field::VSync => "Wait for the screen before showing a frame.",
            Field::FrameLimit => "Most frames drawn in a second.",
            Field::Volume => "Listen for it. It listens for you.",
            Field::Sensitivity => "How far the view turns with the mouse.",
            Field::InvertY => "Push the mouse away to look down.",
            Field::Run => "Hold Shift, or press it to switch.",
            Field::View => "Lit, unlit or wireframe.",
            Field::Stats => "Keep the engine readout on screen while you play.",
        }
    }

    pub fn is_switch(self) -> bool {
        !matches!(self, Field::Brightness | Field::Volume | Field::Sensitivity)
    }
}

fn view_name(view: ViewMode) -> &'static str {
    match view {
        ViewMode::Lit => "Lit",
        ViewMode::Unlit => "Unlit",
        ViewMode::Wireframe => "Wireframe",
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub brightness: i32,
    pub volume: u32,
    pub sensitivity: f64,
    pub invert_y: bool,
    pub run_toggle: bool,
    pub head_bob: u32,
    pub fullscreen: bool,
    pub vsync: bool,
    pub frame_limit: u32,
    pub graphics: Graphics,
    pub view: ViewMode,
    pub stats: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            brightness: 0,
            volume: VOLUME_STEPS,
            sensitivity: 1.0,
            invert_y: false,
            run_toggle: false,
            head_bob: HEAD_BOB_STEPS,
            fullscreen: false,
            vsync: true,
            frame_limit: 0,
            graphics: Graphics::default(),
            view: ViewMode::Lit,
            stats: false,
        }
    }
}

impl Settings {
    pub fn gamma(&self) -> f32 {
        (tone::DEFAULT_GAMMA + GAMMA_STEP * f64::from(self.brightness)) as f32
    }

    pub fn gain(&self) -> f32 {
        let fraction = self.volume as f32 / VOLUME_STEPS as f32;
        fraction * fraction
    }

    pub fn head_bob_strength(&self) -> f64 {
        f64::from(self.head_bob) / f64::from(HEAD_BOB_STEPS)
    }

    pub fn preferences(&self) -> Preferences {
        Preferences {
            fullscreen: self.fullscreen,
            vsync: self.vsync,
            frame_limit: self.frame_limit,
            gain: self.gain(),
        }
    }

    pub fn adjust(&mut self, field: Field, direction: i32) {
        match field {
            Field::Brightness => {
                self.brightness = (self.brightness + direction).clamp(BRIGHTNESS.0, BRIGHTNESS.1);
            }
            Field::Volume => {
                self.volume = self
                    .volume
                    .saturating_add_signed(direction)
                    .min(VOLUME_STEPS);
            }
            Field::Sensitivity => {
                let steps = (self.sensitivity / SENSITIVITY_STEP).round() + f64::from(direction);
                self.sensitivity = ((steps * SENSITIVITY_STEP * 10.0).round() / 10.0)
                    .clamp(SENSITIVITY.0, SENSITIVITY.1);
            }
            Field::InvertY => self.invert_y = !self.invert_y,
            Field::Run => self.run_toggle = !self.run_toggle,
            Field::Fullscreen => self.fullscreen = !self.fullscreen,
            Field::VSync => self.vsync = !self.vsync,
            Field::FrameLimit => {
                self.frame_limit = turned(&FRAME_LIMITS, self.frame_limit, direction);
            }
            Field::Quality => {
                let next = match self.graphics.preset() {
                    Some(preset) => turned(&Preset::ALL, preset, direction),
                    None if direction < 0 => Preset::Low,
                    None => Preset::Epic,
                };
                self.graphics = next.graphics();
            }
            Field::Shadows => self.graphics.shadows = !self.graphics.shadows,
            Field::ShadowFilter => {
                self.graphics.shadow_filter =
                    turned(&SHADOW_FILTERS, self.graphics.shadow_filter, direction);
            }
            Field::ContactShadows => {
                self.graphics.contact_shadows = !self.graphics.contact_shadows;
            }
            Field::NormalMaps => self.graphics.normal_maps = !self.graphics.normal_maps,
            Field::Specular => self.graphics.specular = !self.graphics.specular,
            Field::Filtering => {
                self.graphics.filtering = turned(&FILTERING, self.graphics.filtering, direction);
            }
            Field::Fog => self.graphics.fog = !self.graphics.fog,
            Field::Haze => self.graphics.haze = !self.graphics.haze,
            Field::Bloom => self.graphics.bloom = !self.graphics.bloom,
            Field::Grain => self.graphics.grain = !self.graphics.grain,
            Field::Vignette => self.graphics.vignette = !self.graphics.vignette,
            Field::ColourGrade => self.graphics.colour_grade = !self.graphics.colour_grade,
            Field::BeamPattern => self.graphics.beam_pattern = !self.graphics.beam_pattern,
            Field::View => self.view = turned(&VIEW_MODES, self.view, direction),
            Field::Stats => self.stats = !self.stats,
        }
    }

    pub fn value_text(&self, field: Field) -> String {
        let switch = |on: bool| if on { "On" } else { "Off" }.to_string();
        match field {
            Field::Brightness => format!("{:+}", self.brightness).replace("+0", "0"),
            Field::Volume => self.volume.to_string(),
            Field::Sensitivity => format!("{:.1}", self.sensitivity),
            Field::InvertY => switch(self.invert_y),
            Field::Run => if self.run_toggle { "Toggle" } else { "Hold" }.to_string(),
            Field::Fullscreen => switch(self.fullscreen),
            Field::VSync => switch(self.vsync),
            Field::FrameLimit => match self.frame_limit {
                0 => "Off".to_string(),
                limit => limit.to_string(),
            },
            Field::Quality => self
                .graphics
                .preset()
                .map_or("Custom", Preset::name)
                .to_string(),
            Field::Shadows => switch(self.graphics.shadows),
            Field::ShadowFilter => {
                graphics::shadow_filter_name(self.graphics.shadow_filter).to_string()
            }
            Field::ContactShadows => switch(self.graphics.contact_shadows),
            Field::NormalMaps => switch(self.graphics.normal_maps),
            Field::Specular => switch(self.graphics.specular),
            Field::Filtering => graphics::filtering_name(self.graphics.filtering),
            Field::Fog => switch(self.graphics.fog),
            Field::Haze => switch(self.graphics.haze),
            Field::Bloom => switch(self.graphics.bloom),
            Field::Grain => switch(self.graphics.grain),
            Field::Vignette => switch(self.graphics.vignette),
            Field::ColourGrade => switch(self.graphics.colour_grade),
            Field::BeamPattern => switch(self.graphics.beam_pattern),
            Field::View => view_name(self.view).to_string(),
            Field::Stats => switch(self.stats),
        }
    }

    pub fn filled(&self, field: Field) -> Option<f64> {
        match field {
            Field::Brightness => Some(
                f64::from(self.brightness - BRIGHTNESS.0) / f64::from(BRIGHTNESS.1 - BRIGHTNESS.0),
            ),
            Field::Volume => Some(f64::from(self.volume) / f64::from(VOLUME_STEPS)),
            Field::Sensitivity => Some(
                ((self.sensitivity - SENSITIVITY.0) / (SENSITIVITY.1 - SENSITIVITY.0))
                    .clamp(0.0, 1.0),
            ),
            _ => None,
        }
    }
}

impl Stored for Settings {
    fn to_text(&self) -> String {
        let mut text = String::new();
        let _ = write!(
            text,
            "brightness={}\nvolume={}\nsensitivity={}\ninvert_y={}\nrun_toggle={}\nhead_bob={}\nfullscreen={}\n",
            self.brightness,
            self.volume,
            self.sensitivity,
            self.invert_y,
            self.run_toggle,
            self.head_bob,
            self.fullscreen,
        );
        let graphics = self.graphics;
        let _ = write!(
            text,
            "vsync={}\nframe_limit={}\nstats={}\nshadows={}\nshadow_filter={}\ncontact_shadows={}\nnormal_maps={}\nspecular={}\ntexture_filtering={}\nfog={}\nlight_haze={}\nbloom={}\ngrain={}\nvignette={}\ncolour_grade={}\nbeam_pattern={}\n",
            self.vsync,
            self.frame_limit,
            self.stats,
            graphics.shadows,
            graphics.shadow_filter.name(),
            graphics.contact_shadows,
            graphics.normal_maps,
            graphics.specular,
            graphics.filtering,
            graphics.fog,
            graphics.haze,
            graphics.bloom,
            graphics.grain,
            graphics.vignette,
            graphics.colour_grade,
            graphics.beam_pattern,
        );
        text
    }

    fn read(&mut self, name: &str, value: &str) -> bool {
        match name {
            "brightness" => within(value, BRIGHTNESS.0, BRIGHTNESS.1, &mut self.brightness),
            "volume" => within(value, 0, VOLUME_STEPS, &mut self.volume),
            "sensitivity" => within(value, f64::MIN_POSITIVE, 86_400.0, &mut self.sensitivity),
            "invert_y" => flag(value, &mut self.invert_y),
            "run_toggle" => flag(value, &mut self.run_toggle),
            "head_bob" => within(value, 0, HEAD_BOB_STEPS, &mut self.head_bob),
            "fullscreen" => flag(value, &mut self.fullscreen),
            "vsync" => flag(value, &mut self.vsync),
            "frame_limit" => listed(value, &FRAME_LIMITS, &mut self.frame_limit),
            "stats" => flag(value, &mut self.stats),
            "shadows" => flag(value, &mut self.graphics.shadows),
            "shadow_filter" => ShadowQuality::parse(value)
                .map(|filter| self.graphics.shadow_filter = filter)
                .is_some(),
            "contact_shadows" => flag(value, &mut self.graphics.contact_shadows),
            "normal_maps" => flag(value, &mut self.graphics.normal_maps),
            "specular" => flag(value, &mut self.graphics.specular),
            "texture_filtering" => listed(value, &FILTERING, &mut self.graphics.filtering),
            "fog" => flag(value, &mut self.graphics.fog),
            "light_haze" => flag(value, &mut self.graphics.haze),
            "bloom" => flag(value, &mut self.graphics.bloom),
            "grain" => flag(value, &mut self.graphics.grain),
            "vignette" => flag(value, &mut self.graphics.vignette),
            "colour_grade" => flag(value, &mut self.graphics.colour_grade),
            "beam_pattern" => flag(value, &mut self.graphics.beam_pattern),
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Overrides {
    pub sensitivity: Option<f64>,
    pub mute: bool,
    pub windowed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Config {
    stored: Settings,
    overrides: Overrides,
    path: Option<PathBuf>,
}

impl Config {
    pub fn new(stored: Settings, overrides: Overrides, path: Option<PathBuf>) -> Self {
        Config {
            stored,
            overrides,
            path,
        }
    }

    pub fn open(options: &Options) -> Self {
        let overrides = Overrides {
            sensitivity: options.sensitivity,
            mute: options.mute,
            windowed: options.size.is_some(),
        };
        let folder = match (&options.data, options.measure) {
            (Some(folder), None) => folder,
            _ => return Config::new(Settings::default(), overrides, None),
        };
        let path = folder.join(FILE);
        let found = data::existing(folder, FILE);
        let (stored, messages) = store::load(&found);
        for message in messages {
            report::tell(message);
        }
        if found != path {
            report::tell(format!(
                "settings: read from {}; changes are saved in {}",
                found.display(),
                path.display()
            ));
        }
        Config::new(stored, overrides, Some(path))
    }

    pub fn effective(&self) -> Settings {
        let mut settings = self.stored;
        if let Some(sensitivity) = self.overrides.sensitivity {
            settings.sensitivity = sensitivity;
        }
        if self.overrides.mute {
            settings.volume = 0;
        }
        if self.overrides.windowed {
            settings.fullscreen = false;
        }
        settings
    }

    pub fn adjust(&mut self, field: Field, direction: i32) {
        let mut changed = self.effective();
        changed.adjust(field, direction);
        match field {
            Field::Volume => {
                self.stored.volume = changed.volume;
                self.overrides.mute = false;
            }
            Field::Sensitivity => {
                self.stored.sensitivity = changed.sensitivity;
                self.overrides.sensitivity = None;
            }
            Field::Fullscreen => {
                self.stored.fullscreen = changed.fullscreen;
                self.overrides.windowed = false;
            }
            _ => self.stored.adjust(field, direction),
        }
        if let Some(path) = &self.path
            && let Err(error) = store::save(path, &self.stored)
        {
            report::tell(format!("settings not saved: {error}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tickora_app::store::{load, save};

    use super::*;

    #[test]
    fn settings_are_kept_in_the_data_folder_and_nowhere_without_one() {
        let folder = std::env::temp_dir().join(format!("coal-mine-kept-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let options = Options {
            data: Some(folder.clone()),
            ..Options::default()
        };
        Config::open(&options).adjust(Field::Volume, -1);
        let kept = Config::open(&options).effective();
        assert_eq!(kept.volume, VOLUME_STEPS - 1);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(Config::open(&Options::default()).path, None);
    }

    fn changed() -> Settings {
        Settings {
            brightness: -3,
            volume: 4,
            sensitivity: 1.7,
            invert_y: true,
            run_toggle: true,
            head_bob: 2,
            fullscreen: true,
            vsync: false,
            frame_limit: 120,
            graphics: Preset::Low.graphics(),
            view: ViewMode::Lit,
            stats: true,
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("coal-mine-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        directory
    }

    #[test]
    fn settings_round_trip_through_the_file() {
        let directory = scratch("settings");
        let path = directory.join("work").join("settings.txt");
        save(&path, &changed()).unwrap();
        save(&path, &changed()).unwrap();
        assert_eq!(load(&path), (changed(), Vec::new()));
        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn missing_and_bad_files_fall_back_to_defaults_with_a_message() {
        let directory = scratch("settings-bad");
        let path = directory.join("settings.txt");
        let (settings, messages) = load::<Settings>(&path);
        assert_eq!(settings, Settings::default());
        assert_eq!(messages.len(), 1);
        fs::create_dir_all(&directory).unwrap();
        fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        let (settings, messages) = load::<Settings>(&path);
        assert_eq!(settings, Settings::default());
        assert_eq!(messages.len(), 1);
        fs::write(
            &path,
            "volume=3\nbrightness=99\nsensitivity=nan\ninvert_y=yes\nnonsense\nfov=90\n",
        )
        .unwrap();
        let (settings, messages) = load::<Settings>(&path);
        assert_eq!(
            settings,
            Settings {
                volume: 3,
                ..Settings::default()
            }
        );
        assert_eq!(messages.len(), 5);
        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn adjusting_stays_in_range() {
        for field in Field::ALL {
            let mut settings = Settings::default();
            for direction in [-1, 1] {
                for _ in 0..100 {
                    settings.adjust(field, direction);
                    let (mut read, messages) = Settings::parse(&settings.to_text());
                    read.view = settings.view;
                    assert_eq!((read, messages.len()), (settings, 0), "{field:?}");
                }
            }
        }
    }

    #[test]
    fn an_old_file_loads_and_keeps_todays_look() {
        let old = "brightness=2\nvolume=7\nsensitivity=1.5\ninvert_y=true\nrun_toggle=false\nhead_bob=10\nfullscreen=true\n";
        let (settings, messages) = Settings::parse(old);
        assert!(messages.is_empty(), "{messages:?}");
        assert_eq!((settings.brightness, settings.volume), (2, 7));
        assert_eq!(settings.graphics.preset(), Some(Preset::Epic));
        assert_eq!(
            (settings.vsync, settings.frame_limit, settings.view),
            (true, 0, ViewMode::Lit)
        );
    }

    #[test]
    fn one_changed_switch_is_custom_and_the_preset_row_leaves_custom() {
        let mut settings = Settings::default();
        assert_eq!(settings.value_text(Field::Quality), "Epic");
        settings.adjust(Field::Fog, 1);
        assert_eq!(settings.value_text(Field::Quality), "Custom");
        settings.adjust(Field::Quality, -1);
        assert_eq!(settings.value_text(Field::Quality), "Low");
        settings.adjust(Field::Quality, -1);
        assert_eq!(settings.value_text(Field::Quality), "Epic");
    }

    #[test]
    fn command_line_wins_until_the_player_changes_that_setting() {
        let overrides = Overrides {
            sensitivity: Some(3.0),
            mute: true,
            windowed: true,
        };
        let mut config = Config::new(changed(), overrides, None);
        let effective = config.effective();
        assert_eq!(
            (
                effective.sensitivity,
                effective.volume,
                effective.fullscreen
            ),
            (3.0, 0, false)
        );
        config.adjust(Field::InvertY, 1);
        assert_eq!(config.stored.sensitivity, 1.7);
        assert_eq!(config.stored.volume, 4);
        config.adjust(Field::Sensitivity, 1);
        config.adjust(Field::Volume, 1);
        assert_eq!(config.effective().sensitivity, 3.1);
        assert_eq!(config.effective().volume, 1);
    }
}
