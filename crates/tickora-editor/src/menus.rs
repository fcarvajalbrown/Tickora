use egui::{
    Atom, Button, Checkbox, Context, Id, LayerId, Order as Layer, Popup, PopupCloseBehavior,
    PopupKind,
};
use egui::{Pos2, RadioButton, RectAlign, RichText, ScrollArea, Ui, vec2};
use tickora_core::path::AssetPath;
use tickora_level::Surface;
use tickora_project::{Kind, ObjectId, PARTICLES};

use crate::acts::Act;
use crate::app::EditorApp;
use crate::fields::{is_offered, title};
use crate::icons;
use crate::look;
use crate::moves::MouseStyle;
use crate::orders::Order;
use crate::placing;

const TALLEST_LIST: f32 = 420.0;
const ROPES_AND_CARTS: &str = "Ropes and Carts";
const RIGGING: [&str; 4] = ["rope", "rail", "cart", "trolley"];
const STICK_AND_ZOOM: &str = "Stick and Zoom";
const AREAS: [&str; 2] = ["stick_area", "zoom_area"];
const OBJECT: [&[Act]; 6] = [
    &[Act::GoTo],
    &[
        Act::Cut,
        Act::Copy,
        Act::PasteHere,
        Act::Duplicate,
        Act::Delete,
        Act::Rename,
    ],
    &[Act::SelectKind, Act::SelectMesh],
    &[Act::Hide, Act::ShowAll],
    &[Act::Drop, Act::SnapToGrid, Act::ResetShape],
    &[Act::Browse],
];
const GROUND: [&[Act]; 4] = [
    &[Act::PasteHere, Act::SelectAll],
    &[Act::GoTo, Act::ShowAll],
    &[Act::BakeLight],
    &[Act::Lit, Act::Unlit, Act::Grid, Act::Icons],
];
const EDIT: [&[Act]; 5] = [
    &[Act::Undo, Act::Redo],
    &[
        Act::Cut,
        Act::Copy,
        Act::Paste,
        Act::Duplicate,
        Act::Delete,
        Act::Rename,
    ],
    &[
        Act::SelectAll,
        Act::SelectNothing,
        Act::SelectKind,
        Act::SelectMesh,
    ],
    &[Act::Drop, Act::SnapToGrid, Act::ResetShape],
    &[Act::BakeLight],
];
const VIEW: [&[Act]; 6] = [
    &[Act::GoTo, Act::Browse],
    &[Act::Hide, Act::ShowAll],
    &[
        Act::Lit,
        Act::Unlit,
        Act::Wireframe,
        Act::LitWireframe,
        Act::Triangles,
        Act::LightOnly,
        Act::Culling,
        Act::Cost,
    ],
    &Act::MARKS,
    &[Act::Grid, Act::Icons],
    &[Act::MoveTool, Act::TurnTool, Act::SizeTool],
];

pub(crate) struct OpenMenu {
    pub at: Pos2,
    pub surface: Option<Surface>,
    pub on: Option<ObjectId>,
    pub fresh: bool,
}

impl EditorApp {
    fn item(&self, ui: &mut Ui, act: Act) -> Option<Order> {
        let known = act.known();
        let keys = known.keys_text(ui.ctx());
        let can = self.can(act);
        let words = |keys: &str| (known.name, Atom::grow(), RichText::new(keys).weak());
        let response = ui.add_enabled_ui(can.is_ok(), |ui| match self.is_on(act) {
            Some(mut on) if act.is_a_switch() => ui.add(Checkbox::new(&mut on, words(&keys))),
            Some(on) => ui.add(RadioButton::new(on, words(&keys))),
            None => ui.add(Button::new(known.name).shortcut_text(keys.clone())),
        });
        let response = response.inner;
        icons::name(ui, &response, known.name);
        let response = match can {
            Ok(about) if keys.is_empty() => response.on_hover_text(about),
            Ok(about) => response.on_hover_text(format!("{about} ({keys})")),
            Err(reason) => response.on_disabled_hover_text(reason),
        };
        if response.clicked() {
            ui.close();
            return Some(Order::Act(act));
        }
        None
    }

    fn items(&self, ui: &mut Ui, parts: &[&[Act]]) -> Option<Order> {
        let mut chosen = None;
        for (at, part) in parts.iter().enumerate() {
            if at > 0 {
                ui.separator();
            }
            for act in part.iter().filter(|act| act.is_offered()) {
                chosen = self.item(ui, *act).or(chosen);
            }
        }
        chosen
    }

    pub(crate) fn file_menu(&self, ui: &mut Ui) -> Option<Order> {
        let mut chosen = self.items(ui, &[&[Act::NewProject, Act::OpenProject]]);
        let recent = self.settings.recent();
        let menu = ui.add_enabled_ui(!recent.is_empty(), |ui| {
            ui.menu_button("Open Recent", |ui| {
                for project in recent {
                    let path = project.display().to_string();
                    let name = project
                        .file_name()
                        .map_or(path.clone(), |name| name.to_string_lossy().into_owned());
                    if ui.button(name).on_hover_text(path).clicked() {
                        chosen = Some(Order::Open(project.clone()));
                    }
                }
            })
        });
        menu.response
            .on_disabled_hover_text("No project was opened before");
        ui.separator();
        chosen = self.item(ui, Act::NewLevel).or(chosen);
        if let Some(project) = &self.project {
            ui.menu_button("Open Level", |ui| {
                scrolled(ui, |ui| {
                    for (file, _) in project.project().levels() {
                        let is_here = file == project.file();
                        let button = RadioButton::new(is_here, file.as_str());
                        if ui.add(button).on_hover_text("Show this level").clicked() {
                            ui.close();
                            chosen = Some(Order::Level(file.clone()));
                        }
                    }
                });
            });
        }
        chosen = self
            .items(ui, &[&[Act::Save, Act::SaveAs, Act::Backups]])
            .or(chosen);
        ui.separator();
        self.item(ui, Act::Exit).or(chosen)
    }

    pub(crate) fn edit_menu(&self, ui: &mut Ui) -> Option<Order> {
        let mut chosen = self.items(ui, &EDIT);
        ui.separator();
        ui.menu_button("Mouse", |ui| {
            for style in MouseStyle::ALL {
                let button = RadioButton::new(self.tools.mouse == style, style.name());
                if ui.add(button).on_hover_text(style.about()).clicked() {
                    ui.close();
                    chosen = Some(Order::Mouse(style));
                }
            }
        });
        self.item(ui, Act::Preferences).or(chosen)
    }

    pub(crate) fn view_menu(&self, ui: &mut Ui) -> Option<Order> {
        self.items(ui, &VIEW)
    }

    pub(crate) fn help_menu(&self, ui: &mut Ui) -> Option<Order> {
        self.items(ui, &[&[Act::Keys, Act::About]])
    }

    pub(crate) fn add_menu(&self, ui: &mut Ui) -> Option<Order> {
        let Some(project) = &self.project else {
            ui.weak("No project is open");
            return None;
        };
        let mut chosen = None;
        let kinds = project.project().kinds().iter();
        let (airborne, others): (Vec<&Kind>, Vec<&Kind>) = kinds
            .filter(|kind| is_offered(kind))
            .partition(|kind| kind.base() == PARTICLES);
        let (rigging, others): (Vec<&Kind>, Vec<&Kind>) = others
            .into_iter()
            .partition(|kind| RIGGING.contains(&kind.base()));
        let (areas, others): (Vec<&Kind>, Vec<&Kind>) = others
            .into_iter()
            .partition(|kind| AREAS.contains(&kind.base()));
        for kind in others {
            let name = title(kind.name());
            let add = |file: Option<AssetPath>| Order::Add {
                kind: kind.name().to_string(),
                file,
            };
            let Some((_, endings)) = placing::needed_file(kind) else {
                if ui.button(name).on_hover_text(kind.help()).clicked() {
                    chosen = Some(add(None));
                }
                continue;
            };
            let files = project.files_to_add(endings);
            let menu = ui.add_enabled_ui(!files.is_empty(), |ui| {
                ui.menu_button(name, |ui| {
                    scrolled(ui, |ui| {
                        for file in files {
                            let button = ui.button(file.as_str());
                            if button.on_hover_text(kind.help()).clicked() {
                                chosen = Some(add(Some(file)));
                            }
                        }
                    });
                })
            });
            let endings = endings.join(" or ");
            menu.response
                .on_disabled_hover_text(format!("The project has no {endings} files to add"));
        }
        for (name, kinds) in [
            (ROPES_AND_CARTS.to_string(), rigging),
            (STICK_AND_ZOOM.to_string(), areas),
            (title(PARTICLES), airborne),
        ] {
            ui.menu_button(name, |ui| {
                for kind in kinds {
                    let button = ui.button(title(kind.name()));
                    if button.on_hover_text(kind.help()).clicked() {
                        chosen = Some(Order::Add {
                            kind: kind.name().to_string(),
                            file: None,
                        });
                    }
                }
            });
        }
        chosen
    }

    pub(crate) fn open_menu(&mut self, menu: OpenMenu) {
        self.menu = Some(menu);
    }

    pub(crate) fn show_menu(&mut self, context: &Context) -> Option<Order> {
        let mut menu = self.menu.take()?;
        let id = Id::unique("right click");
        if std::mem::take(&mut menu.fresh) {
            Popup::close_all(context);
        }
        let mut open = true;
        let layer = LayerId::new(Layer::Foreground, id);
        let popup = Popup::new(id, context.clone(), menu.at, layer)
            .kind(PopupKind::Menu)
            .layout(egui::Layout::top_down_justified(egui::Align::Min))
            .style(egui::containers::menu::menu_style)
            .align(RectAlign::BOTTOM_START)
            .close_behavior(PopupCloseBehavior::CloseOnClick)
            .open_bool(&mut open);
        let shown = popup.show(|ui| {
            let look = look::of(ui.ctx());
            ui.spacing_mut().button_padding = vec2(look.sizes.button_wide, look.sizes.button_high);
            let mut chosen = None;
            let parts: &[&[Act]] = match menu.on {
                Some(_) => &OBJECT,
                None => &GROUND,
            };
            if menu.on.is_some() {
                chosen = self.items(ui, parts);
                ui.separator();
            }
            ui.menu_button("Add", |ui| chosen = self.add_menu(ui).or(chosen.take()));
            if menu.on.is_none() {
                chosen = self.items(ui, parts).or(chosen);
            }
            chosen
        });
        let chosen = shown.and_then(|shown| shown.inner);
        if chosen.is_some() {
            self.place = menu.surface;
        } else if open {
            self.menu = Some(menu);
        }
        chosen
    }
}

fn scrolled(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ScrollArea::vertical()
        .max_height(TALLEST_LIST)
        .show(ui, add);
}
