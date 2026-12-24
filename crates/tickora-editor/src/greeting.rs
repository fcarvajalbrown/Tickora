use std::path::PathBuf;

use egui::{Align, Button, Image, Layout, Ui, Vec2, vec2};

use crate::acts::Act;
use crate::orders::Order;
use crate::panel::Panel;
use crate::windows::logo;
use crate::{icons, look};

const LOGO_HEIGHT: f32 = 64.0;
const WIDTH: f32 = 420.0;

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
                    let button = Button::new(known.name)
                        .shortcut_text(keys)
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
                    ui.strong("Recent projects");
                    for project in recent {
                        chosen = line(ui, project).or(chosen.take());
                    }
                });
            });
        });
    chosen
}

fn line(ui: &mut Ui, project: &PathBuf) -> Option<Order> {
    let look = look::of(ui.ctx());
    let path = project.display().to_string();
    let name = project.file_name();
    let name = name.map_or(path.clone(), |name| name.to_string_lossy().into_owned());
    let mut chosen = None;
    ui.horizontal(|ui| {
        let sign = icons::text(icons::FOLDER, look.sizes.icon);
        let width = ui.available_width() - look.sizes.row * 1.6;
        let open = Button::new((sign, name.as_str(), egui::RichText::new(&path).weak()))
            .truncate()
            .min_size(vec2(width, look.sizes.row));
        let open = ui.add_sized(vec2(width, look.sizes.row), open);
        icons::name(ui, &open, &name);
        if open.on_hover_text(format!("Open {path}")).clicked() {
            chosen = Some(Order::Open(project.clone()));
        }
        let forget = ui.add(Button::new(icons::text(
            icons::REMOVE,
            look.sizes.small_icon,
        )));
        icons::name(ui, &forget, &format!("Forget {name}"));
        let about = "Take it off this list; the project stays where it is";
        if forget.on_hover_text(about).clicked() {
            chosen = Some(Order::Forget(project.clone()));
        }
    });
    chosen
}
