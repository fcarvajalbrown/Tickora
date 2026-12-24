use egui::accesskit::Role;
use egui::{Align, Button, Context, Frame, Layout as Flow, MenuBar, Panel as Bar, Ui};
use egui_dock::{DockArea, DockState};

use crate::canvas::Graphics;
use crate::dock::{self, Panels};
use crate::layout::{Layout, LayoutFile, WindowPlace};
use crate::look;
use crate::open::OpenProject;
use crate::panel::{NOT_BUILT, Panel};
use crate::view::View;

const QUIET_BEFORE_SAVING: f64 = 0.5;
const TOOLS: [&[&str]; 3] = [&["Save"], &["Undo", "Redo"], &["Play", "Stop"]];

pub struct EditorApp {
    context: Context,
    dock: DockState<Panel>,
    window: WindowPlace,
    file: LayoutFile,
    seen: Layout,
    changed_at: f64,
    view: View,
    project: Option<OpenProject>,
}

impl EditorApp {
    pub fn new(context: &Context, file: LayoutFile) -> EditorApp {
        look::apply(context);
        let layout = file.kept().clone();
        EditorApp {
            context: context.clone(),
            dock: dock::from_layout(&layout),
            window: layout.window,
            seen: layout,
            file,
            changed_at: 0.0,
            view: View::default(),
            project: None,
        }
    }

    pub fn with_graphics(mut self, graphics: Graphics) -> EditorApp {
        self.view = View::with_graphics(graphics);
        self
    }

    pub fn with_project(mut self, project: Option<OpenProject>) -> EditorApp {
        self.project = project;
        self.view.forget_level();
        self
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    pub fn view_mut(&mut self) -> &mut View {
        &mut self.view
    }

    pub fn project(&self) -> Option<&OpenProject> {
        self.project.as_ref()
    }

    pub fn project_mut(&mut self) -> Option<&mut OpenProject> {
        self.project.as_mut()
    }

    pub fn layout(&self) -> Layout {
        dock::to_layout(&self.context, &self.dock, self.window)
    }

    pub fn is_open(&self, panel: Panel) -> bool {
        self.dock.find_tab(&panel).is_some()
    }

    pub fn open(&mut self, panel: Panel) {
        if !self.is_open(panel) {
            self.dock = dock::from_layout(&self.layout().with(panel));
        }
    }

    pub fn close(&mut self, panel: Panel) {
        if let Some(place) = self.dock.find_tab(&panel) {
            self.dock.remove_tab(place);
        }
    }

    pub fn reset_layout(&mut self) {
        self.dock = dock::from_layout(&Layout::default());
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.menus(ui);
        toolbar(ui);
        self.status(ui);
        let style = look::dock(ui.style());
        self.view.begin();
        DockArea::new(&mut self.dock)
            .style(style)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_inside(
                ui,
                &mut Panels {
                    view: &mut self.view,
                    project: self.project.as_ref(),
                },
            );
        self.view.end(ui.ctx());
        self.watch_window(ui.ctx());
        self.keep_layout(ui.ctx());
    }

    fn menus(&mut self, ui: &mut Ui) {
        Bar::top("menus")
            .exact_size(look::MENU_HEIGHT)
            .show_separator_line(false)
            .frame(look::bar(look::RECESS))
            .show(ui, |ui| {
                MenuBar::new().ui(ui, |ui| {
                    ui.menu_button("File", |ui| {
                        if ui.button("Exit").clicked() {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                    ui.menu_button("Window", |ui| self.window_menu(ui));
                    ui.menu_button("Help", |ui| {
                        ui.label(concat!("Tickora ", env!("CARGO_PKG_VERSION")));
                    });
                });
            });
    }

    fn window_menu(&mut self, ui: &mut Ui) {
        for panel in Panel::ALL {
            let mut open = self.is_open(panel);
            if ui.checkbox(&mut open, panel.name()).clicked() {
                if open {
                    self.open(panel);
                } else {
                    self.close(panel);
                }
                ui.close();
            }
        }
        ui.separator();
        if ui.button("Reset Layout").clicked() {
            self.reset_layout();
        }
    }

    fn status(&self, ui: &mut Ui) {
        Bar::bottom("status")
            .exact_size(look::STATUS_HEIGHT)
            .show_separator_line(false)
            .frame(look::bar(look::RECESS))
            .show(ui, |ui| {
                ui.with_layout(Flow::left_to_right(Align::Center), |ui| {
                    let warn = ui.visuals().warn_fg_color;
                    let warnings = self.warnings();
                    if let Some(problem) = self.file.problem() {
                        ui.colored_label(warn, problem);
                    } else if let Some(speed) = self.view.flying_speed() {
                        ui.weak(format!("Camera speed {:.1} m/s", speed / 100.0));
                    } else if warnings.is_empty() {
                        ui.weak("Ready");
                    } else {
                        let count = match warnings.len() {
                            1 => "1 warning".to_string(),
                            count => format!("{count} warnings"),
                        };
                        ui.colored_label(warn, count)
                            .on_hover_text(warnings.join("\n"));
                    }
                });
            });
    }

    fn warnings(&self) -> Vec<String> {
        let project = self.project.iter().flat_map(OpenProject::warnings);
        let level = self.view.warnings().iter().map(ToString::to_string);
        project.chain(level).collect()
    }

    fn watch_window(&mut self, context: &Context) {
        context.input(|input| {
            let window = input.viewport();
            if window.minimized == Some(true) || window.fullscreen == Some(true) {
                return;
            }
            if let Some(maximized) = window.maximized {
                self.window.maximized = maximized;
                if let (false, Some(inside)) = (maximized, window.inner_rect) {
                    self.window.size = inside.size().round().into();
                }
            }
        });
    }

    fn keep_layout(&mut self, context: &Context) {
        let (now, held) = context.input(|input| (input.time, input.pointer.any_down()));
        let layout = self.layout();
        if layout != self.seen {
            self.seen = layout;
            self.changed_at = now;
        }
        if self.seen == *self.file.kept() {
            return;
        }
        let quiet = now - self.changed_at;
        if held || quiet < QUIET_BEFORE_SAVING {
            context.request_repaint_after_secs((QUIET_BEFORE_SAVING - quiet).max(0.1) as f32);
        } else {
            self.file.keep(&self.seen);
        }
    }
}

impl eframe::App for EditorApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }

    fn on_exit(&mut self) {
        self.file.keep(&self.seen);
    }
}

fn toolbar(ui: &mut Ui) {
    Bar::top("toolbar")
        .exact_size(look::TOOLBAR_HEIGHT)
        .show_separator_line(false)
        .frame(look::bar(look::PANEL))
        .show(ui, |ui| {
            ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                node.set_role(Role::Toolbar);
                node.set_label("Toolbar");
                let place = ui.max_rect();
                node.set_bounds(egui::accesskit::Rect {
                    x0: place.left().into(),
                    y0: place.top().into(),
                    x1: place.right().into(),
                    y1: place.bottom().into(),
                });
            });
            ui.with_layout(Flow::left_to_right(Align::Center), |ui| {
                for (place, group) in TOOLS.into_iter().enumerate() {
                    if place > 0 {
                        ui.separator();
                    }
                    for name in group {
                        ui.add_enabled(false, Button::new(*name))
                            .on_disabled_hover_text(NOT_BUILT);
                    }
                }
            });
        });
    Bar::top("seam")
        .exact_size(1.0)
        .show_separator_line(false)
        .frame(Frame::new().fill(look::GAP))
        .show(ui, |_| {});
}
