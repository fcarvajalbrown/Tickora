use egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, Style, TextStyle,
    Theme, Vec2, Visuals,
};
use egui_dock::TabInteractionStyle;

pub const ACCENT: Color32 = Color32::from_rgb(0, 112, 224);
pub const TEXT: Color32 = Color32::from_rgb(200, 200, 200);
pub const BRIGHT_TEXT: Color32 = Color32::from_rgb(255, 255, 255);
pub const QUIET_TEXT: Color32 = Color32::from_rgb(145, 145, 145);
pub const GAP: Color32 = Color32::from_rgb(12, 12, 12);
pub const RECESS: Color32 = Color32::from_rgb(21, 21, 21);
pub const PANEL: Color32 = Color32::from_rgb(36, 36, 36);
pub const RAISED: Color32 = Color32::from_rgb(56, 56, 56);
pub const HOVERED: Color32 = Color32::from_rgb(74, 74, 74);

pub const MENU_HEIGHT: f32 = 26.0;
pub const TOOLBAR_HEIGHT: f32 = 40.0;
pub const STATUS_HEIGHT: f32 = 24.0;
const TAB_HEIGHT: f32 = 28.0;
const TAB_WIDTH: f32 = 96.0;
const SEAM: f32 = 3.0;
const TEXT_SIZE: f32 = 13.0;
const ROUND: CornerRadius = CornerRadius::same(3);
const ROUND_ABOVE: CornerRadius = CornerRadius {
    nw: 3,
    ne: 3,
    sw: 0,
    se: 0,
};

pub fn apply(context: &Context) {
    context.set_theme(Theme::Dark);
    context.style_mut_of(Theme::Dark, restyle);
}

pub fn bar(fill: Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .inner_margin(Margin::symmetric(8, 0))
}

fn restyle(style: &mut Style) {
    let small = FontId::new(TEXT_SIZE - 2.0, FontFamily::Proportional);
    let body = FontId::new(TEXT_SIZE, FontFamily::Proportional);
    style.text_styles.insert(TextStyle::Small, small);
    style.text_styles.insert(TextStyle::Body, body.clone());
    style.text_styles.insert(TextStyle::Button, body);
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    style.spacing.item_spacing = Vec2::new(6.0, 4.0);
    style.visuals = visuals();
}

fn visuals() -> Visuals {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.window_stroke = Stroke::new(1.0, GAP);
    visuals.window_corner_radius = ROUND;
    visuals.window_shadow = Shadow::NONE;
    visuals.popup_shadow = Shadow::NONE;
    visuals.menu_corner_radius = ROUND;
    visuals.extreme_bg_color = RECESS;
    visuals.faint_bg_color = RECESS;
    visuals.weak_text_color = Some(QUIET_TEXT);
    visuals.hyperlink_color = ACCENT;
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = Stroke::new(1.0, BRIGHT_TEXT);
    let widgets = &mut visuals.widgets;
    for (widget, fill, text) in [
        (&mut widgets.noninteractive, PANEL, TEXT),
        (&mut widgets.inactive, RAISED, TEXT),
        (&mut widgets.hovered, HOVERED, BRIGHT_TEXT),
        (&mut widgets.active, ACCENT, BRIGHT_TEXT),
        (&mut widgets.open, RAISED, BRIGHT_TEXT),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::NONE;
        widget.fg_stroke = Stroke::new(1.0, text);
        widget.corner_radius = ROUND;
        widget.expansion = 0.0;
    }
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, RAISED);
    visuals
}

pub fn dock(style: &Style) -> egui_dock::Style {
    let mut dock = egui_dock::Style::from_egui(style);
    dock.separator.width = SEAM;
    dock.separator.color_idle = GAP;
    dock.separator.color_hovered = ACCENT;
    dock.separator.color_dragged = ACCENT;
    dock.tab_bar.height = TAB_HEIGHT;
    dock.tab_bar.bg_fill = RECESS;
    dock.tab_bar.hline_color = PANEL;
    dock.tab_bar.corner_radius = CornerRadius::ZERO;
    dock.tab.minimum_width = Some(TAB_WIDTH);
    dock.tab.tab_body.bg_fill = PANEL;
    dock.tab.tab_body.stroke = Stroke::NONE;
    dock.tab.tab_body.corner_radius = CornerRadius::ZERO;
    let tab = |fill, text| TabInteractionStyle {
        outline_color: Color32::TRANSPARENT,
        corner_radius: ROUND_ABOVE,
        bg_fill: fill,
        text_color: text,
    };
    dock.tab.active = tab(PANEL, TEXT);
    dock.tab.active_with_kb_focus = tab(PANEL, BRIGHT_TEXT);
    dock.tab.focused = tab(PANEL, BRIGHT_TEXT);
    dock.tab.focused_with_kb_focus = tab(PANEL, BRIGHT_TEXT);
    dock.tab.inactive = tab(RECESS, QUIET_TEXT);
    dock.tab.inactive_with_kb_focus = tab(RAISED, BRIGHT_TEXT);
    dock.tab.hovered = tab(RAISED, BRIGHT_TEXT);
    dock.overlay.selection_color = ACCENT.gamma_multiply(0.4);
    dock
}
