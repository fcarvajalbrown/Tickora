use std::path::{Path, PathBuf};

use egui::{Align, Atom, Button, Image, Layout, RichText, Ui, Vec2, vec2};

use crate::acts::Act;
use crate::orders::Order;
use crate::panel::Panel;
use crate::windows::logo;
use crate::{icons, look};

const LOGO_HEIGHT: f32 = 64.0;
const WIDTH: f32 = 480.0;
const PLACE_LETTERS: usize = 48;

pub(crate) fn show(ui: &mut Ui, recent: &[PathBuf]) -> Option<Order> {
    let look = look::of(ui.ctx());
    let room = ui.available_size();
    let mut chosen = None;
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.add_space((room.y * 0.12).min(90.0));
            ui.vertical_centered(|ui| {
                ui.set_max_width(WIDTH.min(room.x));
                let logo = logo(ui.ctx());
                ui.add(
                    Image::new(&logo).fit_to_exact_size(Vec2::new(
                        LOGO_HEIGHT * logo.aspect_ratio(),
                        LOGO_HEIGHT,
                    )),
                );
                ui.add_space(16.0);
                ui.label(Panel::Viewport.empty_text());
                ui.add_space(12.0);
                for act in [Act::NewProject, Act::OpenProject] {
                    let known = act.known();
                    let keys = known.keys_text(ui.ctx());
                    let keys = RichText::new(keys).color(look.colors.text);
                    let button = Button::new((known.name, Atom::grow(), keys))
                        .min_size(vec2(ui.available_width(), look.sizes.row * 1.4));
                    if ui.add(button).on_hover_text(known.about).clicked() {
                        chosen = Some(Order::Act(act));
                    }
                }
                ui.add_space(16.0);
                if recent.is_empty() {
                    ui.weak("Projects you open are listed here");
                    return;
                }
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.set_max_width(WIDTH.min(room.x));
                    ui.strong("Recent projects");
                    for project in recent {
                        chosen = line(ui, project).or(chosen.take());
                    }
                });
            });
        });
    chosen
}

fn end_of(path: &str, letters: usize) -> String {
    let count = path.chars().count();
    if count <= letters {
        return path.to_string();
    }
    let end: String = path.chars().skip(count - letters).collect();
    format!("\u{2026}{end}")
}

fn line(ui: &mut Ui, project: &Path) -> Option<Order> {
    let look = look::of(ui.ctx());
    let path = project.display().to_string();
    let name = project.file_name();
    let name = name.map_or(path.clone(), |name| name.to_string_lossy().into_owned());
    let mut chosen = None;
    ui.horizontal(|ui| {
        let sign = icons::text(icons::FOLDER, look.sizes.icon);
        let place = RichText::new(end_of(&path, PLACE_LETTERS.saturating_sub(name.len())));
        let place = place.color(look.colors.text);
        let open = Button::new((sign, name.as_str(), Atom::grow(), place));
        let width = WIDTH - look.sizes.row * 1.6;
        let open = ui.add(open.min_size(vec2(width, look.sizes.row)));
        icons::name(ui, &open, &name);
        if open.on_hover_text(format!("Open {path}")).clicked() {
            chosen = Some(Order::Open(project.to_path_buf()));
        }
        let forget = ui.add(Button::new(icons::text(
            icons::REMOVE,
            look.sizes.small_icon,
        )));
        icons::name(ui, &forget, &format!("Forget {name}"));
        let about = "Take it off this list; the project stays where it is";
        if forget.on_hover_text(about).clicked() {
            chosen = Some(Order::Forget(project.to_path_buf()));
        }
    });
    chosen
}
