use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use egui::{
    Color32, Context, CornerRadius, FontData, FontFamily, FontId, FontTweak, Id, Margin, Shadow,
    Stroke, Style, TextStyle, Theme, Vec2, Visuals,
};
use egui_dock::TabInteractionStyle;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use tickora_render::Ground;

use crate::icons;

const FORMAT: &str = "tickora-theme 0";
const BASED_ON: &str = "based_on";
const TEXT_FONT: &str = "Inter";
const TEXT_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/inter/Inter-Medium.ttf");
const TERMINAL_FONT_BYTES: &[u8] =
    include_bytes!("../../../assets/fonts/jetbrains-mono/JetBrainsMonoNL-Regular.ttf");
const TERMINAL_BOLD_FONT_BYTES: &[u8] =
    include_bytes!("../../../assets/fonts/jetbrains-mono/JetBrainsMonoNL-Bold.ttf");
pub const TERMINAL_FONT: &str = "Terminal";
pub const TERMINAL_BOLD_FONT: &str = "Terminal Bold";
const TEXT_SIZES: std::ops::RangeInclusive<f32> = 8.0..=40.0;
const SMALLEST_SIZE: f32 = 1.0;
const LARGEST_SIZE: f32 = 400.0;
const LEAST_FADED: f32 = 0.2;
const MOST_ROUND: f32 = 20.0;

pub const DEFAULT: &str = "canary";
pub const BUILT_IN: [(&str, &str); 3] = [
    ("canary", include_str!("../themes/canary.json")),
    ("ash", include_str!("../themes/ash.json")),
    ("iron", include_str!("../themes/iron.json")),
];

static DEFAULT_LOOK: LazyLock<Look> =
    LazyLock::new(|| Look::built_in(DEFAULT).expect("the default theme is one of the built in"));

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    format: String,
    pub name: String,
    pub faded: f32,
    pub colors: Colors,
    pub sizes: Sizes,
    pub handles: HandleSizes,
    pub terminal: TerminalColors,
}

macro_rules! colors {
    ($kind:ident: $($name:ident),* $(,)?) => {
        #[derive(Clone, Debug, PartialEq, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $kind {
            $(#[serde(deserialize_with = "color")] pub $name: Color32,)*
        }
    };
}

macro_rules! sizes {
    ($kind:ident: $($name:ident),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $kind {
            $(pub $name: f32,)*
        }

        impl $kind {
            fn named(&self) -> Vec<(&'static str, f32)> {
                vec![$((stringify!($name), self.$name),)*]
            }
        }
    };
}

colors!(
    Colors: accent,
    on_accent,
    switched_on,
    chosen_row,
    on_chosen_row,
    text,
    bright_text,
    quiet_text,
    warning,
    gap,
    bar,
    panel,
    heading,
    raised,
    hovered,
    field,
    line,
    first_axis,
    second_axis,
    third_axis,
    first_handle,
    second_handle,
    third_handle,
    held_handle,
    handle_edge,
    outline,
    icon,
    icon_back,
    grid_line,
    grid_first,
    grid_second,
);

colors!(
    TerminalColors: background,
    text,
    cursor,
    selected,
    black,
    red,
    green,
    yellow,
    blue,
    magenta,
    cyan,
    white,
    bright_black,
    bright_red,
    bright_green,
    bright_yellow,
    bright_blue,
    bright_magenta,
    bright_cyan,
    bright_white,
);

sizes!(
    Sizes: text,
    icon,
    small_icon,
    menu,
    toolbar,
    status,
    tab,
    tab_width,
    row,
    field,
    indent,
    seam,
    round,
    button_wide,
    button_high,
    between_wide,
    between_high,
    between_trays,
    step_width,
    least_number,
    least_label,
    swatch,
    mark,
    reset,
    question,
    tile,
    tree,
    view_line,
    view_axes,
    view_letter,
);

sizes!(HandleSizes: length, line, tip, middle, reach);

fn color<'de, D: Deserializer<'de>>(from: D) -> Result<Color32, D::Error> {
    let text = String::deserialize(from)?;
    Color32::from_hex(&text).map_err(|_| {
        serde::de::Error::custom(format!("{text:?} is not a colour such as \"#1C1B1A\""))
    })
}

fn put_over(under: &mut Value, over: Value) {
    match (under, over) {
        (Value::Object(under), Value::Object(over)) => {
            for (name, value) in over {
                match under.get_mut(&name) {
                    Some(old) => put_over(old, value),
                    None => {
                        under.insert(name, value);
                    }
                }
            }
        }
        (under, over) => *under = over,
    }
}

fn whole(name: &str) -> Result<Value, String> {
    let found = BUILT_IN.iter().find(|(known, _)| *known == name);
    let (_, text) = found.ok_or_else(|| {
        let names = BUILT_IN.map(|(name, _)| name).join(", ");
        format!("there is no theme {name:?}, only {names}")
    })?;
    serde_json::from_str(text).map_err(|error| error.to_string())
}

fn corners(size: f32) -> CornerRadius {
    CornerRadius::same(size as u8)
}

impl Default for Look {
    fn default() -> Look {
        DEFAULT_LOOK.clone()
    }
}

impl Look {
    pub fn built_in(name: &str) -> Result<Look, String> {
        Look::checked(whole(name)?)
    }

    pub fn read(text: &str) -> Result<Look, String> {
        let mut own: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
        let Some(fields) = own.as_object_mut() else {
            return Err("it is not a list of names and values".to_string());
        };
        if fields.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return Err(format!("its format is not {FORMAT:?}"));
        }
        let mut all = match fields.remove(BASED_ON) {
            Some(Value::String(name)) => whole(&name)?,
            Some(other) => return Err(format!("{BASED_ON} is {other}, not the name of a theme")),
            None => whole(DEFAULT)?,
        };
        put_over(&mut all, own);
        Look::checked(all)
    }

    fn checked(value: Value) -> Result<Look, String> {
        let look: Look = serde_json::from_value(value).map_err(|error| error.to_string())?;
        let mut limits = vec![("faded", look.faded, LEAST_FADED..=1.0)];
        for (name, size) in look.sizes.named().into_iter().chain(look.handles.named()) {
            let limit = match name {
                "text" => TEXT_SIZES,
                "round" => 0.0..=MOST_ROUND,
                _ => SMALLEST_SIZE..=LARGEST_SIZE,
            };
            limits.push((name, size, limit));
        }
        for (name, size, limit) in limits {
            if !limit.contains(&size) {
                let (least, most) = limit.into_inner();
                return Err(format!("{name} is {size}, not from {least} to {most}"));
            }
        }
        Ok(look)
    }

    pub fn round(&self) -> CornerRadius {
        corners(self.sizes.round)
    }

    pub fn axes(&self) -> [Color32; 3] {
        let colors = &self.colors;
        [colors.first_axis, colors.second_axis, colors.third_axis]
    }

    pub fn handle_colors(&self) -> [Color32; 3] {
        let colors = &self.colors;
        [
            colors.first_handle,
            colors.second_handle,
            colors.third_handle,
        ]
    }

    pub fn ground(&self) -> Ground {
        let straight = |color: Color32| color.to_srgba_unmultiplied();
        Ground {
            step_cm: 100.0,
            steps_between_strong_lines: 10,
            reach_cm: 6000.0,
            line: straight(self.colors.grid_line),
            x_axis: straight(self.colors.grid_first),
            y_axis: straight(self.colors.grid_second),
        }
    }

    pub fn bar(&self, fill: Color32) -> egui::Frame {
        egui::Frame::new()
            .fill(fill)
            .inner_margin(Margin::symmetric(8, 0))
    }

    fn restyle(&self, style: &mut Style) {
        let sizes = &self.sizes;
        let small = FontId::new(sizes.text - 2.0, FontFamily::Proportional);
        let body = FontId::new(sizes.text, FontFamily::Proportional);
        style.text_styles.insert(TextStyle::Small, small);
        style.text_styles.insert(TextStyle::Body, body.clone());
        style.text_styles.insert(TextStyle::Button, body);
        style.spacing.button_padding = Vec2::new(sizes.button_wide, sizes.button_high);
        style.spacing.item_spacing = Vec2::new(sizes.between_wide, sizes.between_high);
        style.visuals = self.visuals();
    }

    fn visuals(&self) -> Visuals {
        let colors = &self.colors;
        let round = self.round();
        let mut visuals = Visuals::dark();
        visuals.panel_fill = colors.panel;
        visuals.window_fill = colors.panel;
        visuals.window_stroke = Stroke::new(1.0, colors.line);
        visuals.window_corner_radius = round;
        visuals.window_shadow = Shadow::NONE;
        visuals.popup_shadow = Shadow::NONE;
        visuals.menu_corner_radius = round;
        visuals.extreme_bg_color = colors.field;
        visuals.faint_bg_color = colors.bar;
        visuals.weak_text_color = Some(colors.quiet_text);
        visuals.warn_fg_color = colors.warning;
        visuals.hyperlink_color = colors.accent;
        visuals.disabled_alpha = self.faded;
        visuals.selection.bg_fill = colors.accent;
        visuals.selection.stroke = Stroke::new(1.0, colors.on_accent);
        let widgets = &mut visuals.widgets;
        for (widget, fill, text) in [
            (&mut widgets.noninteractive, colors.panel, colors.text),
            (&mut widgets.inactive, colors.raised, colors.text),
            (&mut widgets.hovered, colors.hovered, colors.bright_text),
            (&mut widgets.active, colors.chosen_row, colors.on_chosen_row),
            (&mut widgets.open, colors.raised, colors.bright_text),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::NONE;
            widget.fg_stroke = Stroke::new(1.0, text);
            widget.corner_radius = round;
            widget.expansion = 0.0;
        }
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, colors.line);
        visuals
    }

    pub fn dock(&self, style: &Style) -> egui_dock::Style {
        let (colors, sizes) = (&self.colors, &self.sizes);
        let mut dock = egui_dock::Style::from_egui(style);
        dock.separator.width = sizes.seam;
        dock.separator.color_idle = colors.gap;
        dock.separator.color_hovered = colors.accent;
        dock.separator.color_dragged = colors.accent;
        dock.tab_bar.height = sizes.tab;
        dock.tab_bar.bg_fill = colors.bar;
        dock.tab_bar.hline_color = colors.panel;
        dock.tab_bar.corner_radius = CornerRadius::ZERO;
        dock.tab.minimum_width = Some(sizes.tab_width);
        dock.tab.tab_body.bg_fill = colors.panel;
        dock.tab.tab_body.stroke = Stroke::NONE;
        dock.tab.tab_body.corner_radius = CornerRadius::ZERO;
        let above = CornerRadius {
            sw: 0,
            se: 0,
            ..self.round()
        };
        let tab = |fill, text| TabInteractionStyle {
            outline_color: Color32::TRANSPARENT,
            corner_radius: above,
            bg_fill: fill,
            text_color: text,
        };
        dock.tab.active = tab(colors.panel, colors.text);
        dock.tab.active_with_kb_focus = tab(colors.panel, colors.bright_text);
        dock.tab.focused = tab(colors.panel, colors.bright_text);
        dock.tab.focused_with_kb_focus = tab(colors.panel, colors.bright_text);
        dock.tab.inactive = tab(colors.bar, colors.quiet_text);
        dock.tab.inactive_with_kb_focus = tab(colors.raised, colors.bright_text);
        dock.tab.hovered = tab(colors.raised, colors.bright_text);
        dock.overlay.selection_color = colors.accent.gamma_multiply(0.4);
        dock
    }

    pub fn apply(self, context: &Context) {
        let mut fonts = egui::FontDefinitions::default();
        let text = FontData::from_static(TEXT_FONT_BYTES).tweak(FontTweak {
            hinting: Some(false),
            ..FontTweak::default()
        });
        fonts.font_data.insert(TEXT_FONT.to_string(), text.into());
        let family = fonts.families.entry(FontFamily::Proportional).or_default();
        family.insert(0, TEXT_FONT.to_string());
        let signs = FontData::from_static(egui_phosphor::Variant::Regular.font_bytes());
        let signs = signs.tweak(FontTweak {
            hinting: Some(false),
            ..FontTweak::default()
        });
        fonts
            .font_data
            .insert(icons::FONT.to_string(), signs.into());
        fonts
            .families
            .insert(icons::family(), vec![icons::FONT.to_string()]);
        let others = fonts.families.get(&FontFamily::Monospace).cloned();
        for (name, bytes) in [
            (TERMINAL_FONT, TERMINAL_FONT_BYTES),
            (TERMINAL_BOLD_FONT, TERMINAL_BOLD_FONT_BYTES),
        ] {
            let data = FontData::from_static(bytes);
            fonts.font_data.insert(name.to_string(), data.into());
            let mut family = vec![name.to_string()];
            family.extend(others.iter().flatten().cloned());
            fonts.families.insert(FontFamily::Name(name.into()), family);
        }
        context.set_fonts(fonts);
        context.set_theme(Theme::Dark);
        context.style_mut_of(Theme::Dark, |style| self.restyle(style));
        context.data_mut(|data| data.insert_temp(kept_under(), Arc::new(self)));
    }
}

fn kept_under() -> Id {
    Id::unique("look")
}

pub fn of(context: &Context) -> Arc<Look> {
    context
        .data(|data| data.get_temp(kept_under()))
        .unwrap_or_else(|| Arc::new(Look::default()))
}

#[derive(Clone, Debug, Default)]
pub struct ThemeFile {
    look: Look,
    problem: Option<String>,
}

impl ThemeFile {
    pub fn open(path: &Path) -> ThemeFile {
        let read = match std::fs::read_to_string(path) {
            Ok(text) => Look::read(&text),
            Err(error) => Err(error.to_string()),
        };
        match read {
            Ok(look) => ThemeFile {
                look,
                problem: None,
            },
            Err(reason) => ThemeFile {
                look: Look::default(),
                problem: Some(format!(
                    "The theme {} was not used: {reason}",
                    path.display()
                )),
            },
        }
    }

    pub fn open_if_there(path: &Path) -> ThemeFile {
        match std::fs::exists(path) {
            Ok(false) => ThemeFile::default(),
            _ => ThemeFile::open(path),
        }
    }

    pub fn named(name: &str) -> Result<ThemeFile, String> {
        if PathBuf::from(name).extension().is_some() {
            return Ok(ThemeFile::open(Path::new(name)));
        }
        Ok(ThemeFile {
            look: Look::built_in(name)?,
            problem: None,
        })
    }

    pub fn look(&self) -> &Look {
        &self.look
    }

    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }
}
