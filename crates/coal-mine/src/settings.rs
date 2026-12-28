use std::fmt::Write;
use std::path::PathBuf;

pub use tickora_app::settings::{
    BRIGHTNESS, FILE, FRAME_LIMITS, RESOLUTION_SCALE, SENSITIVITY, VOLUME_STEPS,
};
use tickora_app::settings::{
    gain, gamma, next_resolution_scale, next_sensitivity, next_view_width, resolution_filled,
    share_of,
};
use tickora_app::store::{self, Stored, flag, listed, turned, within};
use tickora_app::{Options, Preferences, data, report};
use tickora_mine::{Language, Words, look};
use tickora_render::{AdapterInfo, Relief, ShadowQuality, ViewMode};

use crate::graphics::{self, FILTERING, Graphics, Preset};

pub const HEAD_BOB_STEPS: u32 = 10;
pub const VIEW_WIDTH: (i32, i32) = (60, look::FOV as i32);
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
    Relief,
    Specular,
    RealSurfaces,
    SmoothEdges,
    Filtering,
    Fog,
    Haze,
    Bloom,
    Grain,
    Vignette,
    ColourGrade,
    BeamPattern,
    Language,
    Fullscreen,
    ResolutionScale,
    ViewWidth,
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
    pub const ALL: [Field; 30] = [
        Field::Quality,
        Field::Shadows,
        Field::ShadowFilter,
        Field::ContactShadows,
        Field::NormalMaps,
        Field::Relief,
        Field::Specular,
        Field::RealSurfaces,
        Field::SmoothEdges,
        Field::Filtering,
        Field::Fog,
        Field::Haze,
        Field::Bloom,
        Field::Grain,
        Field::Vignette,
        Field::ColourGrade,
        Field::BeamPattern,
        Field::Language,
        Field::Fullscreen,
        Field::ResolutionScale,
        Field::ViewWidth,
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

    pub fn label(self) -> Words {
        match self {
            Field::Quality => Words::new("Quality", "Calidad"),
            Field::Shadows => Words::new("Shadows", "Sombras"),
            Field::ShadowFilter => Words::new("Shadow edges", "Bordes de sombra"),
            Field::ContactShadows => Words::new("Contact shadows", "Sombras de contacto"),
            Field::NormalMaps => Words::new("Normal maps", "Mapas de normales"),
            Field::Relief => Words::new("Depth in walls", "Profundidad en muros"),
            Field::Specular => Words::new("Specular", "Reflejos"),
            Field::RealSurfaces => Words::new("Real surfaces", "Superficies reales"),
            Field::SmoothEdges => Words::new("Smooth edges", "Bordes suaves"),
            Field::Filtering => Words::new("Texture filtering", "Filtro de texturas"),
            Field::Fog => Words::new("Fog", "Niebla"),
            Field::Haze => Words::new("Light haze", "Bruma de luz"),
            Field::Bloom => Words::new("Bloom", "Resplandor"),
            Field::Grain => Words::new("Film grain", "Grano de película"),
            Field::Vignette => Words::new("Vignette", "Viñeta"),
            Field::ColourGrade => Words::new("Colour grade", "Tono de color"),
            Field::BeamPattern => Words::new("Beam pattern", "Dibujo del haz"),
            Field::Language => Words::new("Language", "Idioma"),
            Field::Fullscreen => Words::new("Fullscreen", "Pantalla completa"),
            Field::ResolutionScale => Words::new("Resolution scale", "Escala de resolución"),
            Field::ViewWidth => Words::new("Width of the view", "Ancho de la vista"),
            Field::Brightness => Words::new("Brightness", "Brillo"),
            Field::VSync => Words::same("VSync"),
            Field::FrameLimit => Words::new("Frame limit", "Límite de cuadros"),
            Field::Volume => Words::new("Volume", "Volumen"),
            Field::Sensitivity => Words::new("Mouse sensitivity", "Sensibilidad"),
            Field::InvertY => Words::new("Invert Y", "Invertir Y"),
            Field::Run => Words::new("Run", "Correr"),
            Field::View => Words::new("View", "Vista"),
            Field::Stats => Words::new("Stats overlay", "Datos en pantalla"),
        }
    }

    pub fn help(self) -> Words {
        match self {
            Field::Quality => Words::new(
                "Sets every graphics switch at once.",
                "Cambia todos los gráficos a la vez.",
            ),
            Field::Shadows => Words::new(
                "Shadow maps from the lantern and the nearest lamp.",
                "Sombras de tu lámpara y la luz cercana.",
            ),
            Field::ShadowFilter => Words::new(
                "How many shadow samples soften the edges.",
                "Cuán suaves son los bordes.",
            ),
            Field::ContactShadows => Words::new(
                "Darker corners and edges where things touch.",
                "Más oscuro donde las cosas se tocan.",
            ),
            Field::NormalMaps => Words::new(
                "Relief on rock, timber, gravel and metal.",
                "Relieve en roca, madera, grava y metal.",
            ),
            Field::Relief => Words::new(
                "Joints that move as you do. Needs Normal maps.",
                "Juntas que se mueven. Pide Mapas de normales.",
            ),
            Field::Specular => Words::new(
                "Shine where light glances off a surface.",
                "Brillo donde la luz roza una superficie.",
            ),
            Field::RealSurfaces => Words::new(
                "How metal, wet rock, brass and skin shine.",
                "Cómo brillan metal, roca mojada, bronce y piel.",
            ),
            Field::SmoothEdges => Words::new(
                "Takes the stair steps off slanted edges (FXAA).",
                "Suaviza los bordes inclinados (FXAA).",
            ),
            Field::Filtering => Words::new(
                "How surfaces are sampled at a slant and far off.",
                "Cómo se ven las superficies a lo lejos.",
            ),
            Field::Fog => Words::new(
                "Distance and height fog.",
                "Niebla según la distancia y la altura.",
            ),
            Field::Haze => Words::new(
                "Light scattered in the air inside the beams.",
                "Luz dispersa en el aire de los haces.",
            ),
            Field::Bloom => Words::new(
                "Glow around the brightest lamps.",
                "Halo alrededor de las luces más fuertes.",
            ),
            Field::Grain => Words::new(
                "Noise that changes every tick.",
                "Ruido que cambia en cada instante.",
            ),
            Field::Vignette => Words::new("Darker corners.", "Esquinas más oscuras."),
            Field::ColourGrade => Words::new(
                "Shade a little purple, flames more amber.",
                "Sombra algo violeta, llamas más ámbar.",
            ),
            Field::BeamPattern => Words::new(
                "Rings and a ragged rim in the lantern beam.",
                "Anillos y borde irregular en el haz.",
            ),
            Field::Language => {
                Words::new("Menus, prompts and endings.", "Menús, avisos y finales.")
            }
            Field::Fullscreen => Words::new("Fill the screen.", "Ocupa toda la pantalla."),
            Field::ResolutionScale => Words::new(
                "Percent of the screen. Lower is faster, softer.",
                "Porcentaje de la pantalla. Más bajo: más rápido.",
            ),
            Field::ViewWidth => Words::new(
                "Degrees you see from left to right.",
                "Grados que ves de izquierda a derecha.",
            ),
            Field::Brightness => Words::new(
                "Left mark barely there, right mark clear.",
                "Izquierda apenas visible, derecha clara.",
            ),
            Field::VSync => Words::new(
                "Wait for the screen before showing a frame.",
                "Espera a la pantalla en cada cuadro.",
            ),
            Field::FrameLimit => Words::new(
                "Most frames drawn in a second.",
                "Máximo de cuadros dibujados por segundo.",
            ),
            Field::Volume => Words::new(
                "Listen for it. It listens for you.",
                "Escúchalo. Él te escucha a ti.",
            ),
            Field::Sensitivity => Words::new(
                "How far the view turns with the mouse.",
                "Cuánto gira la vista con el mouse.",
            ),
            Field::InvertY => Words::new(
                "Push the mouse away to look down.",
                "Aleja el mouse para mirar hacia abajo.",
            ),
            Field::Run => Words::new(
                "Hold Shift, or press it to switch.",
                "Mantén Shift, o presiónalo para alternar.",
            ),
            Field::View => Words::new(
                "Lit, unlit or wireframe.",
                "Con luz, sin luz o solo alambre.",
            ),
            Field::Stats => Words::new(
                "Keep the engine readout on screen while you play.",
                "Datos del motor en pantalla al jugar.",
            ),
        }
    }

    pub fn is_switch(self) -> bool {
        !matches!(
            self,
            Field::ResolutionScale
                | Field::ViewWidth
                | Field::Brightness
                | Field::Volume
                | Field::Sensitivity
        )
    }
}

fn view_name(view: ViewMode) -> Words {
    match view {
        ViewMode::Lit => Words::new("Lit", "Con luz"),
        ViewMode::Unlit => Words::new("Unlit", "Sin luz"),
        ViewMode::Wireframe => Words::new("Wireframe", "Alambre"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub language: Language,
    pub brightness: i32,
    pub volume: u32,
    pub sensitivity: f64,
    pub invert_y: bool,
    pub run_toggle: bool,
    pub head_bob: u32,
    pub fullscreen: bool,
    pub resolution_scale: u32,
    pub view_width: i32,
    pub vsync: bool,
    pub frame_limit: u32,
    pub graphics: Graphics,
    pub view: ViewMode,
    pub stats: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: Language::English,
            brightness: 0,
            volume: VOLUME_STEPS,
            sensitivity: 1.0,
            invert_y: false,
            run_toggle: false,
            head_bob: HEAD_BOB_STEPS,
            fullscreen: false,
            resolution_scale: RESOLUTION_SCALE.1,
            view_width: VIEW_WIDTH.1,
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
        gamma(self.brightness)
    }

    pub fn gain(&self) -> f32 {
        gain(self.volume)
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
            Field::ViewWidth => {
                self.view_width = next_view_width(self.view_width, direction, VIEW_WIDTH);
            }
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
                self.sensitivity = next_sensitivity(self.sensitivity, direction);
            }
            Field::InvertY => self.invert_y = !self.invert_y,
            Field::Run => self.run_toggle = !self.run_toggle,
            Field::Language => {
                self.language = turned(&Language::ALL, self.language, direction);
            }
            Field::Fullscreen => self.fullscreen = !self.fullscreen,
            Field::ResolutionScale => {
                self.resolution_scale = next_resolution_scale(self.resolution_scale, direction);
            }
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
            Field::Relief => {
                self.graphics.relief = turned(&Relief::ALL, self.graphics.relief, direction);
            }
            Field::Specular => self.graphics.specular = !self.graphics.specular,
            Field::RealSurfaces => self.graphics.real_surfaces = !self.graphics.real_surfaces,
            Field::SmoothEdges => self.graphics.smooth_edges = !self.graphics.smooth_edges,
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
        let say = |words: Words| words.within(self.language).to_string();
        let off = Words::new("Off", "No");
        let switch = |on: bool| say(if on { Words::new("On", "Sí") } else { off });
        match field {
            Field::ViewWidth => self.view_width.to_string(),
            Field::Brightness => format!("{:+}", self.brightness).replace("+0", "0"),
            Field::Volume => self.volume.to_string(),
            Field::Sensitivity => format!("{:.1}", self.sensitivity),
            Field::InvertY => switch(self.invert_y),
            Field::Run => say(if self.run_toggle {
                Words::new("Toggle", "Alternar")
            } else {
                Words::new("Hold", "Mantener")
            }),
            Field::Language => self.language.name().to_string(),
            Field::Fullscreen => switch(self.fullscreen),
            Field::ResolutionScale => self.resolution_scale.to_string(),
            Field::VSync => switch(self.vsync),
            Field::FrameLimit => match self.frame_limit {
                0 => say(off),
                limit => limit.to_string(),
            },
            Field::Quality => {
                let preset = self.graphics.preset();
                say(preset.map_or(Words::new("Custom", "Propia"), Preset::words))
            }
            Field::Shadows => switch(self.graphics.shadows),
            Field::ShadowFilter => say(graphics::shadow_filter_name(self.graphics.shadow_filter)),
            Field::ContactShadows => switch(self.graphics.contact_shadows),
            Field::NormalMaps => switch(self.graphics.normal_maps),
            Field::Relief => say(graphics::relief_name(self.graphics.relief)),
            Field::Specular => switch(self.graphics.specular),
            Field::RealSurfaces => switch(self.graphics.real_surfaces),
            Field::SmoothEdges => switch(self.graphics.smooth_edges),
            Field::Filtering => graphics::filtering_name(self.graphics.filtering, self.language),
            Field::Fog => switch(self.graphics.fog),
            Field::Haze => switch(self.graphics.haze),
            Field::Bloom => switch(self.graphics.bloom),
            Field::Grain => switch(self.graphics.grain),
            Field::Vignette => switch(self.graphics.vignette),
            Field::ColourGrade => switch(self.graphics.colour_grade),
            Field::BeamPattern => switch(self.graphics.beam_pattern),
            Field::View => say(view_name(self.view)),
            Field::Stats => switch(self.stats),
        }
    }

    pub fn filled(&self, field: Field) -> Option<f64> {
        match field {
            Field::ViewWidth => Some(
                f64::from(self.view_width - VIEW_WIDTH.0) / f64::from(VIEW_WIDTH.1 - VIEW_WIDTH.0),
            ),
            Field::Brightness => Some(
                f64::from(self.brightness - BRIGHTNESS.0) / f64::from(BRIGHTNESS.1 - BRIGHTNESS.0),
            ),
            Field::Volume => Some(f64::from(self.volume) / f64::from(VOLUME_STEPS)),
            Field::ResolutionScale => Some(resolution_filled(self.resolution_scale)),
            Field::Sensitivity => Some(share_of(self.sensitivity, SENSITIVITY)),
            _ => None,
        }
    }
}

impl Stored for Settings {
    fn to_text(&self) -> String {
        let mut text = String::new();
        let _ = write!(
            text,
            "language={}\nbrightness={}\nvolume={}\nsensitivity={}\ninvert_y={}\nrun_toggle={}\nhead_bob={}\nfullscreen={}\nresolution_scale={}\nview_width={}\n",
            self.language.code(),
            self.brightness,
            self.volume,
            self.sensitivity,
            self.invert_y,
            self.run_toggle,
            self.head_bob,
            self.fullscreen,
            self.resolution_scale,
            self.view_width,
        );
        let graphics = self.graphics;
        let _ = write!(
            text,
            "vsync={}\nframe_limit={}\nstats={}\nshadows={}\nshadow_filter={}\ncontact_shadows={}\nnormal_maps={}\ndepth_in_walls={}\nspecular={}\nreal_surfaces={}\nsmooth_edges={}\ntexture_filtering={}\nfog={}\nlight_haze={}\nbloom={}\ngrain={}\nvignette={}\ncolour_grade={}\nbeam_pattern={}\n",
            self.vsync,
            self.frame_limit,
            self.stats,
            graphics.shadows,
            graphics.shadow_filter.name(),
            graphics.contact_shadows,
            graphics.normal_maps,
            graphics.relief.name(),
            graphics.specular,
            graphics.real_surfaces,
            graphics.smooth_edges,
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
            "language" => Language::from_code(value)
                .map(|language| self.language = language)
                .is_some(),
            "brightness" => within(value, BRIGHTNESS.0, BRIGHTNESS.1, &mut self.brightness),
            "volume" => within(value, 0, VOLUME_STEPS, &mut self.volume),
            "sensitivity" => within(value, f64::MIN_POSITIVE, 86_400.0, &mut self.sensitivity),
            "invert_y" => flag(value, &mut self.invert_y),
            "run_toggle" => flag(value, &mut self.run_toggle),
            "head_bob" => within(value, 0, HEAD_BOB_STEPS, &mut self.head_bob),
            "fullscreen" => flag(value, &mut self.fullscreen),
            "resolution_scale" => within(
                value,
                RESOLUTION_SCALE.0,
                RESOLUTION_SCALE.1,
                &mut self.resolution_scale,
            ),
            "view_width" => within(value, VIEW_WIDTH.0, VIEW_WIDTH.1, &mut self.view_width),
            "vsync" => flag(value, &mut self.vsync),
            "frame_limit" => listed(value, &FRAME_LIMITS, &mut self.frame_limit),
            "stats" => flag(value, &mut self.stats),
            "shadows" => flag(value, &mut self.graphics.shadows),
            "shadow_filter" => ShadowQuality::parse(value)
                .map(|filter| self.graphics.shadow_filter = filter)
                .is_some(),
            "contact_shadows" => flag(value, &mut self.graphics.contact_shadows),
            "normal_maps" => flag(value, &mut self.graphics.normal_maps),
            "depth_in_walls" => Relief::parse(value)
                .map(|relief| self.graphics.relief = relief)
                .is_some(),
            "specular" => flag(value, &mut self.graphics.specular),
            "real_surfaces" => flag(value, &mut self.graphics.real_surfaces),
            "smooth_edges" => flag(value, &mut self.graphics.smooth_edges),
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

    fn fill_in(&mut self, was_read: &[&str]) {
        if !was_read.contains(&"depth_in_walls") {
            self.graphics = self.graphics.with_the_relief_of_its_preset();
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
    is_new: bool,
}

impl Config {
    pub fn new(stored: Settings, overrides: Overrides, path: Option<PathBuf>) -> Self {
        Config {
            stored,
            overrides,
            path,
            is_new: false,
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
        let is_new = !found.exists();
        let (mut stored, messages) = store::load::<Settings>(&found);
        stored.fullscreen |= is_new;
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
        Config {
            is_new,
            ..Config::new(stored, overrides, Some(path))
        }
    }

    pub fn is_new(&self) -> bool {
        self.is_new
    }

    pub fn fit(&mut self, card: &AdapterInfo, screen: (u32, u32)) {
        if self.is_new {
            self.stored.graphics = Preset::fitting(card).graphics();
            self.stored.resolution_scale = graphics::fitting_scale(card, screen);
        }
    }

    pub fn speak(&mut self, language: Language) {
        self.stored.language = language;
        self.keep();
    }

    fn keep(&self) {
        if let Some(path) = &self.path
            && let Err(error) = store::save(path, &self.stored)
        {
            report::tell(format!("settings not saved: {error}"));
        }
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
        self.keep();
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

    #[test]
    fn a_first_start_fills_the_screen_and_fits_the_card_and_later_ones_keep_what_was_chosen() {
        let folder = scratch("first");
        let options = Options {
            data: Some(folder.clone()),
            ..Options::default()
        };
        let card = |name: &str, device_type: &str| AdapterInfo {
            name: name.to_string(),
            backend: "dx12".to_string(),
            device_type: device_type.to_string(),
        };
        let (full, wide, large) = ((1920, 1080), (2560, 1440), (3840, 2160));
        let gtx = "NVIDIA GeForce GTX 1080";
        for (name, kind, screen, preset, scale) in [
            (gtx, "discrete_gpu", full, Preset::Epic, 100),
            (gtx, "discrete_gpu", wide, Preset::Epic, 100),
            (gtx, "discrete_gpu", large, Preset::Epic, 75),
            ("GeForce RTX 3060", "discrete_gpu", large, Preset::Epic, 100),
            ("UHD Graphics 630", "integrated_gpu", full, Preset::Low, 100),
            ("Some card", "other", full, Preset::Medium, 100),
        ] {
            let mut config = Config::open(&options);
            assert!(config.is_new());
            config.fit(&card(name, kind), screen);
            let first = config.effective();
            assert!(first.fullscreen);
            assert_eq!(first.graphics.preset(), Some(preset), "{name}");
            assert_eq!(first.resolution_scale, scale, "{name} {screen:?}");
        }
        let windowed = Options {
            size: Some((800, 600)),
            ..options.clone()
        };
        assert!(!Config::open(&windowed).effective().fullscreen);
        let mut config = Config::open(&options);
        config.adjust(Field::Fullscreen, 1);
        config.speak(Language::Spanish);
        let mut config = Config::open(&options);
        config.fit(&card("UHD Graphics 630", "integrated_gpu"), full);
        let kept = config.effective();
        assert!(!config.is_new() && !kept.fullscreen);
        assert_eq!(kept.language, Language::Spanish);
        assert_eq!(kept.graphics.preset(), Some(Preset::Epic));
        fs::remove_dir_all(&folder).unwrap();
        assert!(!Config::open(&Options::default()).is_new());
    }

    fn changed() -> Settings {
        Settings {
            language: Language::Spanish,
            brightness: -3,
            volume: 4,
            sensitivity: 1.7,
            invert_y: true,
            run_toggle: true,
            head_bob: 2,
            fullscreen: true,
            resolution_scale: 65,
            view_width: 66,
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
        assert_eq!(f64::from(settings.view_width), look::FOV);
    }

    #[test]
    fn a_file_from_before_depth_in_walls_keeps_its_preset() {
        for preset in Preset::ALL {
            let kept = Settings {
                graphics: preset.graphics(),
                ..Settings::default()
            };
            let text = kept.to_text();
            let lines = text.lines().filter(|line| !line.starts_with("depth_in"));
            let old: Vec<&str> = lines.collect();
            let (read, messages) = Settings::parse(&old.join("\n"));
            assert_eq!((read, messages.len()), (kept, 0), "{preset:?}");
        }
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
