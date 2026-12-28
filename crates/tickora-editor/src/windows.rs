use egui::{
    Align, ColorImage, Context, DragValue, Frame, Grid, Id, Image as Picture, Layout, Modal,
    RichText, ScrollArea, TextureHandle, TextureOptions, Ui, vec2,
};
use tickora_link::Rule;
use tickora_render::Image;

use crate::acts::{ACTS, Part};
use crate::app::EditorApp;
use crate::facts::{LICENCE, MAKER, REPORT, REPOSITORY, VERSION, libraries};
use crate::flight::KEYS;
use crate::look::{self, BUILT_IN};
use crate::moves::MouseStyle;
use crate::orders::Order;
use crate::view::MORE;

const LOGO: &[u8] = include_bytes!("../../../assets/brand/logo/horizontal-dark.png");
const LOGO_MADE_SMALLER: usize = 4;
const LOGO_HEIGHT: f32 = 56.0;
const ABOUT_WIDTH: f32 = 480.0;
const KEYS_WIDTH: f32 = 800.0;
const BACKUPS_WIDTH: f32 = 560.0;
const MOUSE_WIDTH: f32 = 480.0;
const MARGIN: i8 = 14;
const KEYS_COLUMN: f32 = 120.0;
const MOST_ABOVE: u32 = 10_000;
const AGENT_DELETES: [(Rule, &str, &str); 3] = [
    (Rule::Allow, "Allow", "It deletes them and you see one line"),
    (
        Rule::Ask,
        "Ask",
        "You say yes or no first. With no editor open it is refused",
    ),
    (Rule::Deny, "Deny", "It is refused"),
];
const COPIED: &str = "Copied";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    About,
    Keys,
    Preferences,
    Backups,
}

fn smaller(image: &Image) -> ColorImage {
    let by = LOGO_MADE_SMALLER;
    let size = [image.width as usize / by, image.height as usize / by];
    let mut pixels = Vec::with_capacity(size[0] * size[1] * 4);
    for (row, column) in (0..size[1]).flat_map(|row| (0..size[0]).map(move |it| (row, it))) {
        let mut sum = [0_u32; 4];
        for (y, x) in (0..by).flat_map(|y| (0..by).map(move |x| (y, x))) {
            let [r, g, b, a] = image
                .pixel((column * by + x) as u32, (row * by + y) as u32)
                .map(u32::from);
            for (sum, part) in sum.iter_mut().zip([r * a, g * a, b * a, a]) {
                *sum += part;
            }
        }
        let opaque = sum[3].max(1);
        let [r, g, b, a] = [
            sum[0] / opaque,
            sum[1] / opaque,
            sum[2] / opaque,
            sum[3] / (by * by) as u32,
        ];
        pixels.extend([r, g, b, a].map(|part| part as u8));
    }
    ColorImage::from_rgba_unmultiplied(size, &pixels)
}

pub(crate) fn logo(context: &Context) -> TextureHandle {
    let id = Id::unique("logo");
    if let Some(logo) = context.data(|data| data.get_temp::<TextureHandle>(id)) {
        return logo;
    }
    let image = Image::from_png(LOGO).expect("the logo is a PNG of ours");
    let logo = context.load_texture("logo", smaller(&image), TextureOptions::LINEAR);
    context.data_mut(|data| data.insert_temp(id, logo.clone()));
    logo
}

pub(crate) fn modal(context: &Context, name: impl std::hash::Hash + std::fmt::Debug) -> Modal {
    let frame = Frame::popup(&context.global_style()).inner_margin(MARGIN);
    Modal::new(Id::unique(name)).frame(frame)
}

impl EditorApp {
    pub(crate) fn show_window(&mut self, context: &Context) -> Option<Order> {
        let window = self.dialog?;
        let mut chosen = None;
        let mut closed = false;
        let shown = modal(context, ("window", window as u8)).show(context, |ui| {
            let room = ui.ctx().content_rect().size() - vec2(60.0, 60.0);
            match window {
                Window::About => {
                    ui.set_width(ABOUT_WIDTH.min(room.x));
                    chosen = self.about(ui, room.y);
                }
                Window::Keys => {
                    ui.set_width(KEYS_WIDTH.min(room.x));
                    keys(ui, self.tools.mouse, room.y);
                }
                Window::Preferences => {
                    ui.set_width(look::of(ui.ctx()).sizes.question);
                    chosen = self.preferences(ui);
                }
                Window::Backups => {
                    ui.set_width(BACKUPS_WIDTH.min(room.x));
                    chosen = self.backup_list(ui);
                }
            }
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                closed = ui.button("Close").on_hover_text("Close (Esc)").clicked();
            });
        });
        if closed || shown.should_close() {
            self.dialog = None;
        }
        chosen
    }

    fn about(&self, ui: &mut Ui, room: f32) -> Option<Order> {
        let mut chosen = None;
        let logo = logo(ui.ctx());
        let size = vec2(LOGO_HEIGHT * logo.aspect_ratio(), LOGO_HEIGHT);
        ui.add_space(4.0);
        ui.add(Picture::new(&logo).fit_to_exact_size(size));
        ui.add_space(8.0);
        ui.strong(format!("Tickora Editor {VERSION}"));
        ui.label(format!("Made by {MAKER}"));
        ui.add_space(8.0);
        Grid::new("facts").num_columns(2).show(ui, |ui| {
            for (name, value) in self.facts.lines().into_iter().skip(1) {
                ui.weak(name);
                ui.add(egui::Label::new(value).wrap());
                ui.end_row();
            }
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            let text = self.facts.text();
            let copied = ui
                .ctx()
                .data(|data| data.get_temp::<bool>(Id::unique(COPIED)));
            let words = if copied == Some(true) {
                COPIED
            } else {
                "Copy for a Bug Report"
            };
            let about = "Put the lines above on the clipboard";
            if ui.button(words).on_hover_text(about).clicked() {
                ui.ctx()
                    .data_mut(|data| data.insert_temp(Id::unique(COPIED), true));
                chosen = Some(Order::CopyText(text));
            }
            for (name, address) in [("Repository", REPOSITORY), ("Report a Bug", REPORT)] {
                let about = format!("Open {address} in the browser");
                if ui.button(name).on_hover_text(about).clicked() {
                    chosen = Some(Order::Visit(address));
                }
            }
        });
        ui.add_space(8.0);
        ui.strong("Licences");
        ui.label(LICENCE);
        ui.weak("Tickora is built with these libraries:");
        ScrollArea::vertical()
            .max_height((room - 420.0).clamp(60.0, 180.0))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                Grid::new("libraries")
                    .num_columns(2)
                    .striped(true)
                    .show(ui, |ui| {
                        for (name, licence) in libraries() {
                            ui.label(name);
                            ui.weak(licence);
                            ui.end_row();
                        }
                    });
            });
        chosen
    }

    fn preferences(&self, ui: &mut Ui) -> Option<Order> {
        let mut chosen = None;
        ui.strong("Preferences");
        ui.add_space(8.0);
        ui.label("The mouse in the 3D view");
        for style in MouseStyle::ALL {
            let is_on = self.tools.mouse == style;
            if ui.radio(is_on, style.name()).clicked() {
                chosen = Some(Order::Mouse(style));
            }
            ui.indent(style.name(), |ui| ui.weak(style.about()));
        }
        ui.add_space(8.0);
        ui.label("The look of the editor");
        let now = look::of(ui.ctx()).name.to_lowercase();
        for (name, _) in BUILT_IN {
            if ui.radio(now == name, crate::fields::title(name)).clicked() {
                chosen = Some(Order::Look(name.to_string()));
            }
        }
        ui.add_space(8.0);
        chosen.or(self.agent_deletes(ui))
    }

    fn agent_deletes(&self, ui: &mut Ui) -> Option<Order> {
        let mut many = self.settings.get().agent_deletes;
        let before = many;
        ui.label("When an agent deletes many objects of a level");
        for (rule, name, about) in AGENT_DELETES {
            ui.radio_value(&mut many.rule, rule, name);
            ui.indent(name, |ui| ui.weak(about));
        }
        ui.add_enabled_ui(many.rule != Rule::Allow, |ui| {
            ui.horizontal(|ui| {
                let label = ui.label("Many is more than");
                let number = DragValue::new(&mut many.above).range(0..=MOST_ABOVE);
                ui.add(number).labelled_by(label.id);
                ui.label("objects");
            });
        });
        ui.weak("Smaller deletes within five minutes count together. The tools of an agent cannot change this; a program it runs by itself could.");
        (many != before).then_some(Order::AgentDeletes(many))
    }
}

fn table(ui: &mut Ui, title: &str, rows: impl Iterator<Item = (String, String)>) {
    ui.strong(title);
    Grid::new(title)
        .num_columns(2)
        .min_col_width(KEYS_COLUMN)
        .show(ui, |ui| {
            for (keys, does) in rows {
                ui.label(RichText::new(keys).color(look::of(ui.ctx()).colors.bright_text));
                ui.weak(does);
                ui.end_row();
            }
        });
    ui.add_space(10.0);
}

fn mouse(ui: &mut Ui, style: MouseStyle) {
    let title = format!("Mouse in the 3D view, as in {}", style.name());
    let moves = style.moves();
    table(
        ui,
        &title,
        moves.map(|it| (it.mouse(), it.does().to_string())),
    );
    let flying = KEYS.iter();
    let flying = flying.map(|(key, _, does)| (key.name().to_string(), does.to_string()));
    table(ui, "While the right button is held", flying);
    let more = MORE.into_iter();
    let more = more.map(|(mouse, does)| (mouse.to_string(), does.to_string()));
    table(ui, "Also with the mouse", more);
}

fn keyboard(ui: &mut Ui) {
    let context = ui.ctx().clone();
    for (title, part) in [
        ("File", Part::File),
        ("Edit", Part::Edit),
        ("Select", Part::Select),
        ("View", Part::View),
        ("Play", Part::Play),
        ("Help", Part::Help),
    ] {
        let known = ACTS.iter().filter(|known| known.part == part);
        let known = known.filter(|known| known.keys.is_some());
        let rows = known.map(|known| (known.keys_text(&context), known.plain_name().to_string()));
        table(ui, title, rows);
    }
}

fn keys(ui: &mut Ui, style: MouseStyle, room: f32) {
    let tallest = (room - 60.0).max(100.0);
    let width = ui.available_width();
    ScrollArea::vertical()
        .max_height(tallest)
        .min_scrolled_height(tallest)
        .show(ui, |ui| {
            if width < KEYS_WIDTH {
                mouse(ui, style);
                keyboard(ui);
                return;
            }
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(MOUSE_WIDTH);
                    mouse(ui, style);
                });
                ui.vertical(keyboard);
            });
        });
}
