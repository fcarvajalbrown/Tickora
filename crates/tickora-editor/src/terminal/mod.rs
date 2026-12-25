mod boxes;
#[cfg(windows)]
mod console;
mod drawing;
mod family;
pub mod keys;
pub mod mouse;
pub mod palette;
pub mod screen;
pub mod session;
pub mod shells;
pub mod tab;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::{
    Context, Event, Frame, Id, Key, KeyboardShortcut, Margin, Modifiers, Panel as Bar, ScrollArea,
    Ui,
};

use crate::icons;
use crate::look;
use crate::terminal::drawing::Type;
use crate::terminal::session::Size;
use crate::terminal::shells::{Shell, Shells};
use crate::terminal::tab::{Picked, Resizes, Tab};
use crate::windows::modal;

pub const NEW: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::CTRL.plus(Modifiers::SHIFT), Key::Backtick);
pub const SHOW: KeyboardShortcut = KeyboardShortcut::new(Modifiers::CTRL, Key::Backtick);
const SIZES: std::ops::RangeInclusive<f32> = 6.0..=40.0;
const WAIT_ON_LEAVING: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    New,
    Show,
}

pub struct Terminals {
    tabs: Vec<Tab>,
    current: usize,
    numbers: u64,
    shells: Shells,
    starts_by_itself: bool,
    is_shown: bool,
    was_shown: bool,
    wants_keyboard: bool,
    wanted: Option<Option<Shell>>,
    closing: Option<u64>,
    renaming: Option<(u64, String)>,
    in_sight: Option<(u64, usize, Vec<String>)>,
    text_size: Option<f32>,
    size: Size,
}

impl Default for Terminals {
    fn default() -> Terminals {
        Terminals {
            tabs: Vec::new(),
            current: 0,
            numbers: 0,
            shells: Shells::default(),
            starts_by_itself: false,
            is_shown: false,
            was_shown: false,
            wants_keyboard: false,
            wanted: None,
            closing: None,
            renaming: None,
            in_sight: None,
            text_size: None,
            size: Size::new(80, 24),
        }
    }
}

impl Drop for Terminals {
    fn drop(&mut self) {
        self.end_all();
    }
}

impl Terminals {
    pub fn with_shells(shells: Shells) -> Terminals {
        let mut terminals = Terminals::default();
        terminals.shells = shells;
        terminals.starts_by_itself = true;
        terminals
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn current(&self) -> Option<&Tab> {
        self.tabs.get(self.current)
    }

    pub fn text_size(&self, context: &Context) -> f32 {
        self.text_size
            .unwrap_or_else(|| look::of(context).sizes.text)
    }

    pub fn has_keyboard(&self, context: &Context) -> bool {
        let current = self.current().map(Tab::id);
        current.is_some() && context.memory(|memory| memory.focused()) == current
    }

    pub fn is_busy(&self) -> bool {
        self.tabs.iter().any(Tab::is_busy)
    }

    pub fn is_asking(&self) -> bool {
        self.closing.is_some()
    }

    pub fn ask_for_new(&mut self, shell: Option<Shell>) {
        self.wanted = Some(shell);
    }

    pub fn ask_for_keyboard(&mut self) {
        self.wants_keyboard = true;
    }

    pub fn pressed(&self, context: &Context) -> Option<Pressed> {
        context.input_mut(|input| {
            let mut pressed = None;
            input.events.retain(|event| {
                let found = match event {
                    Event::Key {
                        key,
                        physical_key,
                        pressed: true,
                        modifiers,
                        ..
                    } => shortcut(*key, *physical_key, *modifiers),
                    _ => None,
                };
                pressed = pressed.or(found);
                found.is_none()
            });
            pressed
        })
    }

    pub fn begin(&mut self) {
        self.was_shown = std::mem::take(&mut self.is_shown);
    }

    pub fn end(&mut self, context: &Context) {
        for (at, tab) in self.tabs.iter().enumerate() {
            if let Some(session) = tab.session() {
                session.set_shown(self.is_shown && at == self.current);
            }
        }
        let zooms = !self.has_keyboard(context);
        if context.options(|options| options.zoom_with_keyboard) != zooms {
            context.options_mut(|options| options.zoom_with_keyboard = zooms);
        }
        self.ask_before_closing(context);
    }

    pub fn end_all(&mut self) {
        let mut tabs = std::mem::take(&mut self.tabs);
        let start = Instant::now();
        for tab in &mut tabs {
            tab.end();
        }
        for tab in &tabs {
            if let Some(session) = tab.session() {
                session.wait_until_gone(WAIT_ON_LEAVING.saturating_sub(start.elapsed()));
            }
        }
    }

    pub fn end_with_the_project(&mut self) {
        self.end_all();
        self.closing = None;
        self.renaming = None;
        self.current = 0;
        self.is_shown = false;
    }

    fn open(&mut self, shell: Option<Shell>, folder: &Path, context: &Context) {
        let Some(shell) = shell.or_else(|| self.shells.first()) else {
            return;
        };
        self.numbers += 1;
        let tab = Tab::new(self.numbers, &shell, folder, self.size, context);
        self.tabs.push(tab);
        self.current = self.tabs.len() - 1;
    }

    pub fn close(&mut self, number: u64) {
        let Some(at) = self.tabs.iter().position(|tab| tab.number() == number) else {
            return;
        };
        drop(self.tabs.remove(at));
        if self.current > at || self.current == self.tabs.len() {
            self.current = self.current.saturating_sub(1);
        }
        self.wants_keyboard = !self.tabs.is_empty();
    }

    pub fn ask_to_close(&mut self, number: u64) {
        let tab = self.tabs.iter().find(|tab| tab.number() == number);
        if tab.is_some_and(Tab::is_busy) {
            self.closing = Some(number);
        } else {
            self.close(number);
        }
    }

    fn ask_before_closing(&mut self, context: &Context) {
        let Some(number) = self.closing else {
            return;
        };
        let Some(tab) = self.tabs.iter().find(|tab| tab.number() == number) else {
            self.closing = None;
            return;
        };
        let asks = format!("Close {}?", tab.name());
        let about = if tab.shell().shows_its_programs {
            "A program still runs in it and will be stopped."
        } else {
            "What still runs in it will be stopped."
        };
        let mut answer = None;
        let asked = modal(context, "closing a terminal").show(context, |ui| {
            ui.set_width(look::of(ui.ctx()).sizes.question);
            ui.strong(asks);
            ui.label(about);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Close Terminal").clicked() {
                    answer = Some(true);
                }
                if ui.button("Keep Open").clicked() {
                    answer = Some(false);
                }
            });
        });
        let answer = answer.or(asked.should_close().then_some(false));
        if let Some(closes) = answer {
            self.closing = None;
            self.wants_keyboard = true;
            if closes {
                self.close(number);
            }
        }
    }

    pub fn menu(&mut self, ui: &mut Ui) -> bool {
        let keys = ui.ctx().format_shortcut(&NEW);
        let mut opens = false;
        let new = egui::Button::new("New Terminal").shortcut_text(keys);
        if ui.add(new).clicked() {
            self.ask_for_new(None);
            opens = true;
        }
        ui.menu_button("New Terminal With", |ui| {
            opens |= self.shell_list(ui);
        });
        ui.separator();
        let current = self.current().map(Tab::number);
        let close = egui::Button::new("Close Terminal");
        if ui.add_enabled(current.is_some(), close).clicked()
            && let Some(number) = current
        {
            self.ask_to_close(number);
        }
        let clear = egui::Button::new("Clear Terminal");
        if ui.add_enabled(current.is_some(), clear).clicked()
            && let Some(tab) = self.tabs.get_mut(self.current)
        {
            tab.clear();
        }
        opens
    }

    fn shell_list(&mut self, ui: &mut Ui) -> bool {
        let shells = self.shells.all();
        if shells.is_empty() {
            ui.weak("No shell was found");
        }
        for shell in shells {
            if ui.button(&shell.name).clicked() {
                self.ask_for_new(Some(shell));
                ui.close();
                return true;
            }
        }
        false
    }

    pub fn show(&mut self, ui: &mut Ui, project: Option<&Path>) {
        self.is_shown = true;
        let folder = project.map_or_else(home, Path::to_path_buf);
        let kind = Type::new(ui.ctx(), self.text_size(ui.ctx()));
        if let Some(shell) = self.wanted.take() {
            self.open(shell, &folder, ui.ctx());
            self.wants_keyboard = true;
        } else if self.starts_by_itself && !self.was_shown && self.tabs.is_empty() {
            self.open(None, &folder, ui.ctx());
        }
        self.strip(ui);
        let current = self.current;
        let Some(tab) = self.tabs.get_mut(current) else {
            self.show_nothing(ui);
            return;
        };
        if std::mem::take(&mut self.wants_keyboard) {
            ui.memory_mut(|memory| memory.request_focus(tab.id()));
        }
        let resizes = tab.show(ui, &kind);
        if let Some(session) = tab.session() {
            self.size = session.size();
        }
        if let Some(resizes) = resizes {
            let before = self.text_size(ui.ctx());
            self.text_size = match resizes {
                Resizes::Larger => Some(before + 1.0),
                Resizes::Smaller => Some(before - 1.0),
                Resizes::Usual => None,
            }
            .map(|size| size.clamp(*SIZES.start(), *SIZES.end()));
            ui.ctx().request_repaint();
        }
    }

    fn show_nothing(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 2.0 - 30.0).max(0.0));
            ui.weak(crate::panel::Panel::Terminal.empty_text());
            let can = self.shells.first().is_some();
            if ui
                .add_enabled(can, egui::Button::new("Open a Terminal"))
                .clicked()
            {
                self.ask_for_new(None);
                ui.ctx().request_repaint();
            }
        });
    }

    fn strip(&mut self, ui: &mut Ui) {
        let look = look::of(ui.ctx());
        let mut picked = None;
        let up_to_current = self.tabs.iter().take(self.current + 1);
        let names = up_to_current.map(Tab::name).collect();
        let in_sight = self
            .current()
            .map(|tab| (tab.number(), self.tabs.len(), names));
        let moves = self.in_sight != in_sight;
        self.in_sight = in_sight;
        let bar = Frame::new()
            .fill(look.colors.bar)
            .inner_margin(Margin::ZERO);
        Bar::top(Id::unique("terminal tabs"))
            .exact_size(look.sizes.tab)
            .show_separator_line(false)
            .frame(bar)
            .show(ui, |ui| {
                let flow = egui::Layout::right_to_left(egui::Align::Center);
                ui.with_layout(flow, |ui| {
                    ui.add_space(4.0);
                    self.buttons(ui);
                    let flow = egui::Layout::left_to_right(egui::Align::Center);
                    ui.with_layout(flow, |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ScrollArea::horizontal()
                            .auto_shrink([false, false])
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                            )
                            .show(ui, |ui| {
                                ui.horizontal_centered(|ui| {
                                    for (at, tab) in self.tabs.iter_mut().enumerate() {
                                        let is_current = at == self.current;
                                        let left = ui.cursor().left();
                                        let what =
                                            tab.show_name(ui, is_current, &mut self.renaming);
                                        if is_current && moves {
                                            let place = ui.min_rect().with_min_x(left);
                                            ui.scroll_to_rect(place, None);
                                        }
                                        if what != Picked::Nothing {
                                            picked = Some((at, tab.number(), what));
                                        }
                                    }
                                });
                            });
                    });
                });
            });
        match picked {
            Some((at, _, Picked::Shown)) => {
                self.current = at;
                self.wants_keyboard = true;
            }
            Some((_, number, Picked::Closed)) => self.ask_to_close(number),
            _ => {}
        }
    }

    fn buttons(&mut self, ui: &mut Ui) {
        let sign = icons::text(icons::OPEN, look::of(ui.ctx()).sizes.small_icon);
        let list = ui.menu_button(sign, |ui| self.shell_list(ui));
        icons::name(ui, &list.response, "Choose a Shell");
        list.response
            .on_hover_text("Open a terminal with another shell");
        ui.spacing_mut().item_spacing.x = 2.0;
        let keys = ui.ctx().format_shortcut(&NEW);
        let new = ui.add_enabled(self.shells.first().is_some(), icons::button(ui, icons::ADD));
        icons::name(ui, &new, "New Terminal");
        let new = new.on_hover_text(format!("New Terminal ({keys})"));
        if new.clicked() {
            self.ask_for_new(None);
            ui.ctx().request_repaint();
        }
    }
}

fn shortcut(key: Key, physical_key: Option<Key>, modifiers: Modifiers) -> Option<Pressed> {
    let is_backtick = key == Key::Backtick || physical_key == Some(Key::Backtick);
    let is_where_vs_code_has_it = key == Key::Semicolon && physical_key == Some(Key::Semicolon);
    if !modifiers.ctrl || modifiers.alt {
        return None;
    }
    match modifiers.shift {
        true if is_backtick || is_where_vs_code_has_it => Some(Pressed::New),
        false if is_backtick => Some(Pressed::Show),
        _ => None,
    }
}

fn home() -> PathBuf {
    std::env::home_dir()
        .filter(|folder| folder.is_dir())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}
