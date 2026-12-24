use std::path::{Path, PathBuf};

use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::{TermMode, viewport_to_point};
use egui::accesskit::Role;
use egui::output::IMEOutput;
use egui::{
    CursorIcon, Event, EventFilter, IMEPurpose, Id, Modifiers, MouseWheelUnit, PointerButton,
    Popup, Pos2, Rect, Response, Sense, Ui, ViewportCommand, vec2,
};

use crate::icons;
use crate::look;
use crate::terminal::drawing::{Drawing, Type};
use crate::terminal::keys::{self, Goes, Now, Wish};
use crate::terminal::mouse::{self, Act};
use crate::terminal::palette::Palette;
use crate::terminal::screen::Screen;
use crate::terminal::session::{Session, Size};
use crate::terminal::shells::Shell;

const LINES_A_NOTCH: f32 = 3.0;
const FEWEST_COLUMNS: usize = 2;
const FEWEST_LINES: usize = 1;
const BETWEEN_SIZES: f64 = 0.06;
const BETWEEN_CLICKS: f64 = 0.4;
const PADDING: f32 = 6.0;
const BAR: f32 = 10.0;
const SHORTEST_THUMB: f32 = 18.0;
const LONGEST_NAME: usize = 28;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resizes {
    Larger,
    Smaller,
    Usual,
}

#[derive(Default)]
struct Hand {
    held: Option<PointerButton>,
    selects: bool,
    clicks: u8,
    clicked_at: f64,
    clicked: [usize; 2],
    told: Option<[usize; 2]>,
    wheel: f32,
}

pub struct Tab {
    number: u64,
    own_name: Option<String>,
    shell: Shell,
    folder: PathBuf,
    session: Result<Session, String>,
    screen: Screen,
    is_stale: bool,
    composed: String,
    had_keyboard: bool,
    wants_keyboard: bool,
    resized_at: f64,
    hand: Hand,
}

impl Tab {
    pub fn new(
        number: u64,
        shell: &Shell,
        folder: &Path,
        size: Size,
        context: &egui::Context,
    ) -> Tab {
        let waker = context.clone();
        let session = Session::start(shell, folder, size, move || waker.request_repaint());
        Tab {
            number,
            own_name: None,
            shell: shell.clone(),
            folder: folder.to_path_buf(),
            session,
            screen: Screen::default(),
            is_stale: true,
            composed: String::new(),
            had_keyboard: false,
            wants_keyboard: false,
            resized_at: f64::NEG_INFINITY,
            hand: Hand::default(),
        }
    }

    pub fn number(&self) -> u64 {
        self.number
    }

    pub fn id(&self) -> Id {
        Id::unique(("terminal", self.number))
    }

    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref().ok()
    }

    pub fn screen(&self) -> &Screen {
        &self.screen
    }

    pub fn shell(&self) -> &Shell {
        &self.shell
    }

    pub fn rename(&mut self, name: &str) {
        let name = name.trim();
        self.own_name = (!name.is_empty()).then(|| name.to_string());
    }

    pub fn title(&self) -> Option<String> {
        self.session()?.title().filter(|title| !title.is_empty())
    }

    pub fn name(&self) -> String {
        if let Some(name) = &self.own_name {
            return name.clone();
        }
        let told = self.title().filter(|title| says_more(title, &self.shell));
        let name = told.unwrap_or_else(|| self.shell.name.clone());
        if name.chars().count() <= LONGEST_NAME {
            return name;
        }
        let start: String = name.chars().take(LONGEST_NAME - 1).collect();
        format!("{}\u{2026}", start.trim_end())
    }

    pub fn is_busy(&self) -> bool {
        self.session().is_some_and(Session::runs_a_program)
    }

    pub fn end(&mut self) {
        if let Ok(session) = &mut self.session {
            session.end();
        }
    }

    pub fn start_again(&mut self, context: &egui::Context) {
        let size = self
            .session()
            .map_or_else(|| Size::new(80, 24), Session::size);
        let own_name = self.own_name.take();
        let (shell, folder) = (self.shell.clone(), self.folder.clone());
        *self = Tab::new(self.number, &shell, &folder, size, context);
        self.own_name = own_name;
    }

    pub fn clear(&mut self) {
        if let Ok(session) = &self.session {
            session.term().lock().grid_mut().clear_history();
            session.write(vec![0x0c]);
            self.is_stale = true;
        }
    }

    pub fn copy(&mut self, ui: &Ui) {
        let Ok(session) = &self.session else {
            return;
        };
        let mut term = session.term().lock();
        let text = term.selection_to_string();
        term.selection = None;
        drop(term);
        self.is_stale = true;
        if let Some(text) = text.filter(|text| !text.is_empty()) {
            ui.copy_text(text);
        }
    }

    fn select_all(&mut self) {
        if let Ok(session) = &self.session {
            let mut term = session.term().lock();
            let first = Point::new(term.topmost_line(), Column(0));
            let last = Point::new(term.bottommost_line(), term.last_column());
            let mut all = Selection::new(SelectionType::Lines, first, Side::Left);
            all.update(last, Side::Right);
            term.selection = Some(all);
            self.is_stale = true;
        }
    }

    pub fn show(&mut self, ui: &mut Ui, kind: &Type) -> Option<Resizes> {
        let whole = ui.available_rect_before_wrap();
        let ended = self.session().and_then(Session::ended);
        let palette = look::of(ui.ctx()).terminal.clone();
        ui.painter().rect_filled(whole, 0.0, palette.background);
        let reason = self.session.as_ref().err().cloned();
        if let Some(reason) = reason {
            self.show_problem(ui, whole, &reason);
            return None;
        }
        let mut place = whole;
        if let Some(ended) = ended {
            let words = match ended.code {
                Some(code) => format!("{} has ended with code {code}", self.shell.name),
                None => format!("{} has ended", self.shell.name),
            };
            let high = look::of(ui.ctx()).sizes.toolbar;
            let bar = place.with_min_y(place.bottom() - high);
            place.max.y = bar.top();
            self.show_end(ui, bar, &words);
        }
        self.show_screen(ui, place, kind, &palette, ended.is_some())
    }

    fn show_problem(&mut self, ui: &mut Ui, place: Rect, reason: &str) {
        let inside = egui::UiBuilder::new().max_rect(place.shrink(12.0));
        ui.scope_builder(inside, |ui| {
            let warning = ui.visuals().warn_fg_color;
            ui.colored_label(warning, reason);
            if ui.button("Try Again").clicked() {
                self.start_again(ui.ctx());
                self.wants_keyboard = true;
            }
        });
    }

    fn show_end(&mut self, ui: &mut Ui, bar: Rect, words: &str) {
        let look = look::of(ui.ctx());
        ui.painter().rect_filled(bar, 0.0, look.colors.heading);
        let flow = egui::Layout::left_to_right(egui::Align::Center);
        let inside = egui::UiBuilder::new()
            .max_rect(bar.shrink2(vec2(10.0, 0.0)))
            .layout(flow);
        ui.scope_builder(inside, |ui| {
            ui.label(words);
            let button = ui.button("Start Again");
            if button
                .on_hover_text("Start the same shell again (Enter)")
                .clicked()
            {
                self.start_again(ui.ctx());
                self.wants_keyboard = true;
            }
        });
    }

    fn show_screen(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        kind: &Type,
        palette: &Palette,
        is_over: bool,
    ) -> Option<Resizes> {
        let id = self.id();
        let response = ui.interact(place, id, Sense::click_and_drag());
        let name = format!("Terminal: {}", self.name());
        let text = self.screen.text();
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_role(Role::Terminal);
            node.set_label(name);
            node.set_value(text);
        });
        let mut inside = place;
        inside.min += vec2(PADDING, PADDING / 2.0);
        inside.max -= vec2(BAR, PADDING / 2.0);
        let snap = |place: f32| (place / kind.pixel).round() * kind.pixel;
        let corner = Pos2::new(snap(inside.left()), snap(inside.top()));
        let is_pressed = ui.input(|input| input.pointer.any_pressed());
        if std::mem::take(&mut self.wants_keyboard) || is_pressed && response.contains_pointer() {
            response.request_focus();
        } else if is_pressed {
            response.surrender_focus();
        }
        let has_keyboard = ui.memory(|memory| memory.has_focus(id));
        self.tell_of_keyboard(has_keyboard && ui.input(|input| input.focused));
        let mut resizes = None;
        if has_keyboard {
            let filter = EventFilter {
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            };
            ui.memory_mut(|memory| memory.set_focus_lock_filter(id, filter));
            let is_free = ui.memory(|memory| memory.allows_interaction(ui.layer_id()));
            if is_free && !Popup::is_any_open(ui.ctx()) {
                resizes = self.type_in(ui, is_over);
            }
        }
        let session = self.session.as_ref().ok()?;
        session.use_palette(palette);
        if !is_over {
            let now = ui.input(|input| input.time);
            let fits = |room: f32, cell: f32| (room / cell + 0.001).floor().max(0.0) as usize;
            let size = Size {
                columns: fits(inside.width(), kind.cell.x).max(FEWEST_COLUMNS),
                lines: fits(inside.height(), kind.cell.y).max(FEWEST_LINES),
                cell: [kind.cell.x, kind.cell.y].map(|side| (side / kind.pixel) as u16),
            };
            if size != session.size() {
                let waited = now - self.resized_at;
                if waited >= BETWEEN_SIZES {
                    session.resize(size);
                    self.resized_at = now;
                    self.is_stale = true;
                } else {
                    let rest = (BETWEEN_SIZES - waited) as f32;
                    ui.ctx().request_repaint_after_secs(rest);
                }
            }
        }
        let news = session.take_news();
        if news || self.is_stale || self.screen.cells.is_empty() {
            self.screen = Screen::read(&session.term().lock(), palette);
            self.is_stale = false;
        }
        if let Some(text) = session.take_copied() {
            ui.copy_text(text);
        }
        self.use_mouse(ui, &response, corner, kind);
        self.show_bar(ui, place, kind);
        if self.is_stale {
            let session = self.session.as_ref().ok()?;
            self.screen = Screen::read(&session.term().lock(), palette);
            self.is_stale = false;
        }
        let drawing = Drawing {
            painter: &ui.painter().with_clip_rect(place),
            corner,
            kind,
            palette,
        };
        drawing.draw(&self.screen, has_keyboard && !is_over);
        if has_keyboard {
            self.show_composed(ui, &drawing, place);
        }
        resizes
    }

    fn tell_of_keyboard(&mut self, has_keyboard: bool) {
        if !self.screen.mode.contains(TermMode::FOCUS_IN_OUT) || self.had_keyboard == has_keyboard {
            return;
        }
        self.had_keyboard = has_keyboard;
        if let Ok(session) = &self.session {
            let told: &[u8] = if has_keyboard { b"\x1b[I" } else { b"\x1b[O" };
            session.write(told);
        }
    }

    fn show_composed(&self, ui: &Ui, drawing: &Drawing<'_>, place: Rect) {
        let Some(cursor) = self.screen.cursor else {
            return;
        };
        let at = drawing.cell(cursor.line, cursor.column, 1);
        ui.output_mut(|output| {
            output.ime = Some(IMEOutput {
                purpose: IMEPurpose::Terminal,
                rect: place,
                cursor_rect: at,
                should_interrupt_composition: false,
            });
        });
        if !self.composed.is_empty() {
            let look = look::of(ui.ctx());
            let font = egui::FontId::new(look.sizes.text, egui::FontFamily::Proportional);
            let ink = look.colors.bright_text;
            let words = ui
                .painter()
                .layout_no_wrap(self.composed.clone(), font, ink);
            let back = Rect::from_min_size(at.min, words.size()).expand2(vec2(2.0, 0.0));
            ui.painter().rect_filled(back, 0.0, look.colors.raised);
            ui.painter().galley(at.min, words, ink);
        }
    }

    fn type_in(&mut self, ui: &Ui, is_over: bool) -> Option<Resizes> {
        let now = Now {
            mode: self.screen.mode,
            modifiers: ui.input(|input| input.modifiers),
            has_selection: self.screen.has_selection,
        };
        let wishes = ui.input(|input| keys::read(&input.events, now));
        let mut resizes = None;
        for wish in wishes {
            match wish {
                Wish::Send(bytes) if is_over => {
                    if bytes == b"\r" {
                        self.start_again(ui.ctx());
                        return resizes;
                    }
                }
                Wish::Send(bytes) => self.send(bytes),
                Wish::Compose(text) => self.composed = text,
                Wish::Copy => self.copy(ui),
                Wish::AskForClipboard => {
                    ui.ctx().send_viewport_cmd(ViewportCommand::RequestPaste);
                }
                Wish::Scroll(goes) => self.scroll(match goes {
                    Goes::PageUp => Scroll::PageUp,
                    Goes::PageDown => Scroll::PageDown,
                    Goes::Top => Scroll::Top,
                    Goes::Bottom => Scroll::Bottom,
                }),
                Wish::Larger => resizes = Some(Resizes::Larger),
                Wish::Smaller => resizes = Some(Resizes::Smaller),
                Wish::UsualSize => resizes = Some(Resizes::Usual),
            }
        }
        resizes
    }

    fn send(&mut self, bytes: Vec<u8>) {
        let Ok(session) = &self.session else {
            return;
        };
        if self.screen.has_selection || self.screen.below > 0 {
            let mut term = session.term().lock();
            term.selection = None;
            term.scroll_display(Scroll::Bottom);
            self.is_stale = true;
        }
        session.write(bytes);
    }

    fn scroll(&mut self, scroll: Scroll) {
        if let Ok(session) = &self.session {
            session.term().lock().scroll_display(scroll);
            self.is_stale = true;
        }
    }

    fn cell_under(&self, at: Pos2, corner: Pos2, kind: &Type) -> ([usize; 2], Side) {
        let across = ((at.x - corner.x) / kind.cell.x).max(0.0);
        let down = ((at.y - corner.y) / kind.cell.y).max(0.0);
        let column = (across as usize).min(self.screen.columns.saturating_sub(1));
        let line = (down as usize).min(self.screen.lines.saturating_sub(1));
        let side = if across - column as f32 > 0.5 {
            Side::Right
        } else {
            Side::Left
        };
        ([column, line], side)
    }

    fn tell(&self, act: Act, cell: [usize; 2], modifiers: Modifiers) {
        if let Ok(session) = &self.session
            && let Some(bytes) = mouse::report(act, cell, modifiers, self.screen.mode)
        {
            session.write(bytes);
        }
    }

    fn use_mouse(&mut self, ui: &Ui, response: &Response, corner: Pos2, kind: &Type) {
        let (events, now, modifiers) =
            ui.input(|input| (input.events.clone(), input.time, input.modifiers));
        let mode = self.screen.mode;
        let is_over = response.contains_pointer();
        for event in &events {
            match event {
                Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers,
                } if is_over && response.rect.contains(*pos) => {
                    let (cell, side) = self.cell_under(*pos, corner, kind);
                    if self.hand.held.is_none() {
                        self.hand.held = Some(*button);
                    }
                    if mouse::is_told(mode, *modifiers) {
                        self.hand.told = Some(cell);
                        self.tell(Act::Press(*button), cell, *modifiers);
                    } else if *button == PointerButton::Primary {
                        self.start_selection(cell, side, now, *modifiers);
                    }
                }
                Event::PointerButton {
                    pos,
                    button,
                    pressed: false,
                    modifiers,
                } if self.hand.held == Some(*button) => {
                    let (cell, _) = self.cell_under(*pos, corner, kind);
                    self.hand.held = None;
                    let selected = std::mem::take(&mut self.hand.selects);
                    if !selected && mouse::is_told(mode, *modifiers) {
                        self.tell(Act::Release(*button), cell, *modifiers);
                    }
                }
                Event::PointerMoved(pos) if is_over || self.hand.held.is_some() => {
                    let (cell, side) = self.cell_under(*pos, corner, kind);
                    if self.hand.selects {
                        self.pull_selection(cell, side);
                    } else if mouse::is_told(mode, modifiers) && self.hand.told != Some(cell) {
                        self.hand.told = Some(cell);
                        self.tell(Act::Move(self.hand.held), cell, modifiers);
                    }
                }
                Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } if is_over => {
                    let lines = match unit {
                        MouseWheelUnit::Line => delta.y * LINES_A_NOTCH,
                        MouseWheelUnit::Point => delta.y / kind.cell.y,
                        MouseWheelUnit::Page => delta.y * self.screen.lines as f32,
                    };
                    let at = response.hover_pos().unwrap_or(corner);
                    let (cell, _) = self.cell_under(at, corner, kind);
                    self.roll(lines, cell, *modifiers);
                }
                _ => {}
            }
        }
        self.pull_beyond_the_edge(ui, response.rect);
        if mouse::is_told(mode, modifiers) {
            if is_over {
                ui.ctx().set_cursor_icon(CursorIcon::Default);
            }
            return;
        }
        if is_over {
            ui.ctx().set_cursor_icon(CursorIcon::Text);
        }
        response.context_menu(|ui| self.menu(ui));
    }

    fn menu(&mut self, ui: &mut Ui) {
        let id = self.id();
        let selected = self.screen.has_selection;
        let paste = |ui: &Ui| ui.ctx().send_viewport_cmd(ViewportCommand::RequestPaste);
        let copy = egui::Button::new("Copy").shortcut_text("Ctrl+Shift+C");
        let mut done = false;
        if ui.add_enabled(selected, copy).clicked() {
            self.copy(ui);
            done = true;
        }
        let button = egui::Button::new("Paste").shortcut_text("Ctrl+Shift+V");
        if ui.add(button).clicked() {
            paste(ui);
            done = true;
        }
        ui.separator();
        if ui.button("Select All").clicked() {
            self.select_all();
            done = true;
        }
        if ui.button("Clear").clicked() {
            self.clear();
            done = true;
        }
        if done {
            ui.memory_mut(|memory| memory.request_focus(id));
            ui.close();
        }
    }

    fn point(&self, [column, line]: [usize; 2]) -> Point {
        viewport_to_point(self.screen.below, Point::new(line, Column(column)))
    }

    fn start_selection(&mut self, cell: [usize; 2], side: Side, now: f64, modifiers: Modifiers) {
        let hand = &mut self.hand;
        let again = now - hand.clicked_at < BETWEEN_CLICKS && hand.clicked == cell;
        hand.clicks = if again { hand.clicks % 3 + 1 } else { 1 };
        (hand.clicked_at, hand.clicked, hand.selects) = (now, cell, true);
        let kind = match hand.clicks {
            2 => SelectionType::Semantic,
            3 => SelectionType::Lines,
            _ if modifiers.alt => SelectionType::Block,
            _ => SelectionType::Simple,
        };
        let point = self.point(cell);
        let Ok(session) = &self.session else {
            return;
        };
        let mut term = session.term().lock();
        match &mut term.selection {
            Some(selection) if modifiers.shift => selection.update(point, side),
            selection => *selection = Some(Selection::new(kind, point, side)),
        }
        self.is_stale = true;
    }

    fn pull_selection(&mut self, cell: [usize; 2], side: Side) {
        let point = self.point(cell);
        if let Ok(session) = &self.session {
            if let Some(selection) = &mut session.term().lock().selection {
                selection.update(point, side);
            }
            self.is_stale = true;
        }
    }

    fn pull_beyond_the_edge(&mut self, ui: &Ui, place: Rect) {
        let Some(at) = ui.input(|input| input.pointer.latest_pos()) else {
            return;
        };
        if !self.hand.selects {
            return;
        }
        let (lines, edge) = if at.y < place.top() {
            (1, 0)
        } else if at.y > place.bottom() {
            (-1, self.screen.lines.saturating_sub(1))
        } else {
            return;
        };
        let can = if lines > 0 {
            self.screen.above
        } else {
            self.screen.below
        };
        if can == 0 {
            return;
        }
        self.scroll(Scroll::Delta(lines));
        self.screen.below = self.screen.below.saturating_add_signed(lines as isize);
        let (column, side) = if lines > 0 {
            (0, Side::Left)
        } else {
            (self.screen.columns.saturating_sub(1), Side::Right)
        };
        self.pull_selection([column, edge], side);
        ui.ctx().request_repaint_after_secs(BETWEEN_SIZES as f32);
    }

    fn roll(&mut self, lines: f32, cell: [usize; 2], modifiers: Modifiers) {
        if self.hand.wheel.signum() != lines.signum() {
            self.hand.wheel = 0.0;
        }
        self.hand.wheel += lines;
        let whole = self.hand.wheel.trunc();
        self.hand.wheel -= whole;
        let count = whole.abs() as usize;
        if count == 0 {
            return;
        }
        let up = whole > 0.0;
        let mode = self.screen.mode;
        if mouse::is_told(mode, modifiers) {
            let notches = (count as f32 / LINES_A_NOTCH).ceil() as usize;
            let act = if up { Act::WheelUp } else { Act::WheelDown };
            for _ in 0..notches {
                self.tell(act, cell, modifiers);
            }
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            let start = if mode.contains(TermMode::APP_CURSOR) {
                "\x1bO"
            } else {
                "\x1b["
            };
            let end = if up { "A" } else { "B" };
            if let Ok(session) = &self.session {
                session.write(format!("{start}{end}").repeat(count).into_bytes());
            }
        } else {
            self.scroll(Scroll::Delta(whole as i32));
        }
    }

    fn show_bar(&mut self, ui: &Ui, place: Rect, kind: &Type) {
        let hidden = self.screen.above + self.screen.below;
        if hidden == 0 {
            return;
        }
        let track = place.with_min_x(place.right() - BAR);
        let all = (hidden + self.screen.lines) as f32;
        let shown = self.screen.lines as f32 / all;
        let high = (track.height() * shown).max(SHORTEST_THUMB.min(track.height()));
        let room = track.height() - high;
        let id = self.id().with("bar");
        let response = ui.interact(track, id, Sense::click_and_drag());
        if let Some(at) = response.interact_pointer_pos().filter(|_| room > 0.0) {
            let share = ((at.y - track.top() - high / 2.0) / room).clamp(0.0, 1.0);
            let above = (share * hidden as f32).round() as usize;
            let by = self.screen.above as i32 - above as i32;
            if by != 0 {
                self.scroll(Scroll::Delta(by));
                self.screen.above = above;
                self.screen.below = hidden - above;
            }
            ui.memory_mut(|memory| memory.request_focus(self.id()));
        }
        let top = track.top() + room * self.screen.above as f32 / hidden as f32;
        let thumb = Rect::from_min_size(Pos2::new(track.left() + 2.0, top), vec2(BAR - 4.0, high));
        let colors = &look::of(ui.ctx()).colors;
        let color = if response.hovered() || response.dragged() {
            colors.quiet_text
        } else {
            colors.hovered
        };
        let drawn = ui.painter().with_clip_rect(place);
        drawn.rect_filled(thumb, 2.0 * kind.pixel.max(1.0), color);
    }

    pub fn show_name(
        &mut self,
        ui: &mut Ui,
        is_current: bool,
        renaming: &mut Option<(u64, String)>,
    ) -> Picked {
        let look = look::of(ui.ctx());
        let (colors, sizes) = (&look.colors, &look.sizes);
        let high = ui.available_height();
        let name = self.name();
        if let Some((number, text)) = renaming
            && *number == self.number
        {
            let wide = sizes.tab_width * 1.5;
            let field = egui::TextEdit::singleline(text).desired_width(wide);
            let field = ui.add(field);
            if field.lost_focus() {
                let gives_up = ui.input(|input| input.key_pressed(egui::Key::Escape));
                if !gives_up {
                    self.rename(text);
                }
                *renaming = None;
                return Picked::Shown;
            }
            field.request_focus();
            return Picked::Nothing;
        }
        let font = egui::FontId::new(sizes.text, egui::FontFamily::Proportional);
        let ink = if is_current {
            colors.bright_text
        } else {
            colors.quiet_text
        };
        let words = ui.painter().layout_no_wrap(name.clone(), font, ink);
        let sign = sizes.small_icon;
        let wide = 8.0 + sign + 6.0 + words.size().x + 6.0 + sign + 8.0;
        let (place, tab) = ui.allocate_exact_size(vec2(wide, high), Sense::click());
        let fill = if is_current {
            self.background(ui)
        } else if tab.hovered() {
            colors.raised
        } else {
            egui::Color32::TRANSPARENT
        };
        let painter = ui.painter();
        painter.rect_filled(place, 0.0, fill);
        if is_current {
            let line = place.with_max_y(place.top() + 2.0);
            painter.rect_filled(line, 0.0, colors.accent);
        }
        let middle = place.center().y;
        let at = Pos2::new(place.left() + 8.0 + sign / 2.0, middle);
        icons::draw(painter, at, sign, icons::TERMINAL, ink);
        let at = Pos2::new(place.left() + 14.0 + sign, middle - words.size().y / 2.0);
        painter.galley(at, words, ink);
        let about = self.title().unwrap_or_else(|| self.shell.name.clone());
        let spoken = name.clone();
        tab.widget_info(|| egui::WidgetInfo::selected(Role::Tab, true, is_current, &spoken));
        let cross = Pos2::new(place.right() - 8.0 - sign / 2.0, middle);
        let cross = Rect::from_center_size(cross, vec2(sign + 6.0, sign + 6.0));
        let close = ui.interact(cross, self.id().with("close"), Sense::click());
        icons::name(ui, &close, &format!("Close {name}"));
        if close.hovered() {
            ui.painter()
                .rect_filled(cross, look.round(), colors.hovered);
        }
        if is_current || tab.hovered() || close.hovered() {
            let ink = if close.hovered() {
                colors.bright_text
            } else {
                colors.quiet_text
            };
            icons::draw(ui.painter(), cross.center(), sign - 2.0, icons::CLOSE, ink);
        }
        if close.on_hover_text("Close").clicked() || tab.middle_clicked() {
            return Picked::Closed;
        }
        if tab.double_clicked() {
            *renaming = Some((self.number, name));
            return Picked::Nothing;
        }
        if tab.on_hover_text(about).clicked() {
            return Picked::Shown;
        }
        Picked::Nothing
    }

    fn background(&self, ui: &Ui) -> egui::Color32 {
        look::of(ui.ctx()).terminal.background
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked {
    Nothing,
    Shown,
    Closed,
}

fn says_more(title: &str, shell: &Shell) -> bool {
    let title = title.to_lowercase();
    let program = shell.program.file_stem();
    let program = program.map(|name| name.to_string_lossy().to_lowercase());
    let is_path = title.contains(":\\") || title.contains(":/") || title.starts_with('/');
    !is_path && Some(title) != program
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_that_only_repeats_the_program_is_not_a_name() {
        let shell = Shell::new("Command Prompt", r"C:\Windows\System32\cmd.exe", &[]);
        for title in [
            r"C:\Windows\System32\cmd.exe",
            "MINGW64:/c/games",
            "/usr/bin/bash",
            "cmd",
        ] {
            assert!(!says_more(title, &shell), "{title}");
        }
        assert!(says_more("vim level.json", &shell));
    }
}
