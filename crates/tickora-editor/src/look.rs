use egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, Style, TextStyle,
    Theme, Vec2, Visuals, vec2,
};
use egui_dock::TabInteractionStyle;
use tickora_render::Ground;

pub const ACCENT: Color32 = Color32::from_rgb(0, 112, 224);
pub const TEXT: Color32 = Color32::from_rgb(200, 200, 200);
pub const BRIGHT_TEXT: Color32 = Color32::from_rgb(255, 255, 255);
pub const QUIET_TEXT: Color32 = Color32::from_rgb(145, 145, 145);
pub const GAP: Color32 = Color32::from_rgb(12, 12, 12);
pub const RECESS: Color32 = Color32::from_rgb(21, 21, 21);
pub const PANEL: Color32 = Color32::from_rgb(36, 36, 36);
pub const RAISED: Color32 = Color32::from_rgb(56, 56, 56);
pub const HOVERED: Color32 = Color32::from_rgb(74, 74, 74);
pub const FIRST_AXIS: Color32 = Color32::from_rgb(196, 58, 48);
pub const SECOND_AXIS: Color32 = Color32::from_rgb(92, 150, 46);
pub const THIRD_AXIS: Color32 = Color32::from_rgb(48, 106, 200);
pub const FIRST_HANDLE: Color32 = Color32::from_rgb(222, 66, 54);
pub const SECOND_HANDLE: Color32 = Color32::from_rgb(112, 184, 56);
pub const THIRD_HANDLE: Color32 = Color32::from_rgb(64, 132, 240);
pub const HELD_HANDLE: Color32 = Color32::from_rgb(250, 206, 56);
pub const HANDLE_EDGE: Color32 = Color32::from_black_alpha(150);
pub const CHOSEN: Color32 = Color32::from_rgb(240, 140, 30);
pub const ICON: Color32 = Color32::from_rgb(214, 214, 214);

pub const GRID: Ground = Ground {
    step_cm: 100.0,
    steps_between_strong_lines: 10,
    reach_cm: 6000.0,
    line: [150, 150, 150, 110],
    x_axis: [196, 58, 48, 220],
    y_axis: [92, 150, 46, 220],
};
pub const LEAST_NUMBER_WIDTH: f32 = 62.0;
pub const HANDLE_LINE: f32 = 2.5;
pub const STEP_WIDTH: f32 = 58.0;
pub const MENU_HEIGHT: f32 = 26.0;
pub const TOOLBAR_HEIGHT: f32 = 40.0;
pub const BETWEEN_TRAYS: f32 = 13.0;
pub const STATUS_HEIGHT: f32 = 24.0;
pub const FIELD_HEIGHT: f32 = 22.0;
pub const ROW_HEIGHT: f32 = 22.0;
pub const QUESTION_WIDTH: f32 = 320.0;
pub const INDENT: f32 = 14.0;
const TAB_HEIGHT: f32 = 28.0;
const TAB_WIDTH: f32 = 96.0;
const SEAM: f32 = 3.0;
const TEXT_SIZE: f32 = 13.0;
pub const ROUND: CornerRadius = CornerRadius::same(3);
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

pub fn arrow(ui: &egui::Ui, center: egui::Pos2, open: bool) {
    let points = if open {
        [vec2(-4.0, -2.0), vec2(4.0, -2.0), vec2(0.0, 3.0)]
    } else {
        [vec2(-2.0, -4.0), vec2(3.0, 0.0), vec2(-2.0, 4.0)]
    };
    let points = points.map(|point| center + point).to_vec();
    ui.painter()
        .add(egui::Shape::convex_polygon(points, TEXT, Stroke::NONE));
}

pub fn back_arrow(ui: &egui::Ui, center: egui::Pos2, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let curve = [
        vec2(-4.0, -2.0),
        vec2(1.5, -2.0),
        vec2(4.0, 0.0),
        vec2(4.0, 2.0),
        vec2(1.5, 4.0),
        vec2(-2.0, 4.0),
    ];
    let curve = curve.map(|point| center + point).to_vec();
    ui.painter().add(egui::Shape::line(curve, stroke));
    let head = [vec2(-1.5, -5.0), vec2(-4.5, -2.0), vec2(-1.5, 1.0)];
    let head = head.map(|point| center + point).to_vec();
    ui.painter().add(egui::Shape::line(head, stroke));
}
