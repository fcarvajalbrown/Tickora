use std::collections::hash_map::RandomState;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{BuildHasher, Hasher};

use egui::{
    Align2, Area, Context, Event, FontId, Frame, Id, Key, Modifiers, Order, PointerButton, Pos2,
    Rect, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2, vec2,
};
use tickora_app::BoxesRun;
use tickora_core::path::AssetPath;
use tickora_core::rng::Rng;
use tickora_project::graph::{GraphFile, START, Step};
use tickora_project::{Author, Command, Edit, ObjectId, graph_of, is_shared};
use tickora_script::check;

use crate::details::call;
use crate::fields::Target;
use crate::graph_edits::{self, Act, Slot};
use crate::graph_menu;
use crate::look;
use crate::open::OpenProject;
use crate::selection::Selection;

pub const GRID: i64 = 20;
pub const HEAD: f32 = 28.0;
pub const SMALLEST: f32 = 0.1;
pub const LARGEST: f32 = 2.0;
pub const FIELDS_FROM: f32 = 0.5;
const LIST_WIDE: f32 = 190.0;
const WIDE: f32 = 190.0;
const WIDE_START: f32 = 110.0;
const LINE: f32 = 24.0;
const PIN: f32 = 6.0;
const TITLE_SIZE: f32 = 13.0;
const SMALL_SIZE: f32 = 11.0;
const SMALLEST_LETTERS: f32 = 4.0;
pub const LIT_FOR: f64 = 0.5;
const TICKS_IN_A_SECOND: f32 = 60.0;
const ROOM_AROUND: f32 = 60.0;
const WHEEL_FOR_TWICE: f32 = 290.0;
const PIECES_OF_A_WIRE: usize = 14;
const MENU_WIDE: f32 = 300.0;
const MENU_HIGH: f32 = 320.0;
const MOST_OFFERED: usize = 200;
const COPY_APART: i64 = 40;

struct Wish {
    file: AssetPath,
    function: String,
    act: Act,
}

struct Typing {
    id: String,
    slot: Slot,
    text: String,
}

struct Menu {
    at: Pos2,
    place: [i64; 2],
    from: Option<String>,
    query: String,
    fresh: bool,
}

struct Wrong {
    function: Option<String>,
    id: Option<String>,
    reason: String,
}

struct Seen {
    id: String,
    step: Option<Step>,
    title: String,
    at: Vec2,
    size: Vec2,
}

#[derive(Clone, Copy)]
struct Lens {
    origin: Pos2,
    zoom: f32,
}

type Read = (u64, AssetPath, Result<GraphFile, String>);
type Names = Vec<(AssetPath, Vec<String>)>;

#[derive(Default)]
pub struct GraphPanel {
    file: Option<AssetPath>,
    function: Option<String>,
    chosen: BTreeSet<String>,
    pan: Vec2,
    zoom: f32,
    fits: bool,
    moving: Option<Vec2>,
    marquee: Option<(Pos2, Pos2)>,
    wiring: Option<(String, Pos2)>,
    menu: Option<Menu>,
    naming: String,
    typing: Option<Typing>,
    wishes: Vec<Wish>,
    refused: Option<String>,
    has_keys: bool,
    read: Option<Read>,
    names: Option<(u64, Names)>,
    wrong: Option<(u64, Vec<Wrong>)>,
    pub(crate) goes_to: Option<Target>,
    lit: Vec<(String, String, f64)>,
    waits: Vec<(String, String, u32)>,
    now: f64,
}

fn named(response: &egui::Response, label: &str) {
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
}

fn chance() -> Rng {
    Rng::from_seed(RandomState::new().build_hasher().finish())
}

fn snapped(at: Vec2) -> [i64; 2] {
    let snap = |it: f32| (f64::from(it) / GRID as f64).round() as i64 * GRID;
    [snap(at.x), snap(at.y)]
}

fn read(text: Option<&str>) -> Result<GraphFile, String> {
    match text {
        Some(text) => GraphFile::read(text).map(|(file, _)| file),
        None => Ok(GraphFile::default()),
    }
}

fn rows(step: Option<&Step>) -> usize {
    let fields = step.map_or(0, |step| graph_edits::slots(step).len());
    let outs = graph_edits::exits(step).len();
    fields.max(if outs > 1 { outs } else { 0 })
}

impl Lens {
    fn at(self, place: Vec2) -> Pos2 {
        self.origin + place * self.zoom
    }

    fn back(self, at: Pos2) -> Vec2 {
        (at - self.origin) / self.zoom
    }
}

impl Seen {
    fn rect(&self, lens: Lens) -> Rect {
        Rect::from_min_size(lens.at(self.at), self.size * lens.zoom)
    }

    fn entry(&self) -> Vec2 {
        self.at + vec2(0.0, HEAD / 2.0)
    }

    fn exit(&self, exit: Option<&str>) -> Vec2 {
        let down = match exit {
            None => HEAD / 2.0,
            Some("no") => HEAD + LINE * 1.5,
            Some(_) => HEAD + LINE * 0.5,
        };
        self.at + vec2(self.size.x, down)
    }
}

fn seen(
    project: &OpenProject,
    path: &AssetPath,
    graph: &GraphFile,
    name: &str,
    moved: Option<(&BTreeSet<String>, Vec2)>,
) -> Vec<Seen> {
    let Some(function) = graph.functions.get(name) else {
        return Vec::new();
    };
    let level = project.level().filter(|_| !is_shared(path.as_str()));
    let places = graph_edits::placed(graph, name);
    let start = std::iter::once((START, None));
    let boxes = function.boxes.iter();
    let boxes = boxes.map(|(id, one)| (id.as_str(), Some(&one.step)));
    start
        .chain(boxes)
        .map(|(id, step)| {
            let place = places.get(id).copied().unwrap_or_default();
            let mut at = vec2(place[0] as f32, place[1] as f32);
            if let Some((chosen, by)) = moved
                && chosen.contains(id)
            {
                at += by;
            }
            let rows = rows(step);
            let high = HEAD + rows as f32 * LINE + if rows > 0 { 4.0 } else { 0.0 };
            Seen {
                id: id.to_string(),
                title: step.map_or_else(
                    || "Start".to_string(),
                    |step| graph_menu::title_of(level, step),
                ),
                step: step.cloned(),
                at,
                size: vec2(if step.is_some() { WIDE } else { WIDE_START }, high),
            }
        })
        .collect()
}

fn wire(from: Pos2, to: Pos2) -> Vec<Pos2> {
    let reach = ((to.x - from.x).abs() / 2.0).max(30.0);
    let (one, other) = (from + vec2(reach, 0.0), to - vec2(reach, 0.0));
    (0..=PIECES_OF_A_WIRE)
        .map(|piece| {
            let t = piece as f32 / PIECES_OF_A_WIRE as f32;
            let s = 1.0 - t;
            let at = from.to_vec2() * (s * s * s)
                + one.to_vec2() * (3.0 * s * s * t)
                + other.to_vec2() * (3.0 * s * t * t)
                + to.to_vec2() * (t * t * t);
            at.to_pos2()
        })
        .collect()
}

impl GraphPanel {
    pub fn shown(&self) -> Option<&str> {
        self.function.as_deref()
    }

    pub fn chosen(&self) -> impl Iterator<Item = &str> {
        self.chosen.iter().map(String::as_str)
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(SMALLEST, LARGEST);
        self.fits = false;
    }

    pub fn mistakes_of(&self, id: &str) -> Vec<&str> {
        let name = self.function.as_deref().unwrap_or_default();
        self.told(name, id)
    }

    pub fn take_run(&mut self, run: Option<BoxesRun>, now: f64) {
        self.now = now;
        self.lit.retain(|(_, _, since)| now - *since < LIT_FOR);
        let run = run.unwrap_or_default();
        for (function, id) in run.ran {
            self.lit.retain(|(of, at, _)| (of, at) != (&function, &id));
            self.lit.push((function, id, now));
        }
        self.waits = run.waits;
    }

    pub fn is_lit(&self, function: &str, id: &str) -> bool {
        let mut lit = self.lit.iter();
        lit.any(|(of, at, since)| of == function && at == id && self.now - *since < LIT_FOR)
    }

    pub fn ticks_left(&self, function: &str, id: &str) -> Option<u32> {
        let waits = self.waits.iter();
        let left = waits.filter(|(of, at, _)| of == function && at == id);
        left.map(|(_, _, ticks)| *ticks).min()
    }

    pub fn refused(&self) -> Option<&str> {
        self.refused.as_deref()
    }

    pub(crate) fn has_keyboard(&self) -> bool {
        self.has_keys
    }

    pub fn show_function(&mut self, file: Option<AssetPath>, function: &str) {
        self.file = file;
        self.function = Some(function.to_string());
        self.chosen.clear();
        self.menu = None;
        self.fits = true;
    }

    pub(crate) fn forget(&mut self) {
        *self = GraphPanel::default();
    }

    fn ask(&mut self, file: &AssetPath, function: &str, act: Act) {
        self.wishes.push(Wish {
            file: file.clone(),
            function: function.to_string(),
            act,
        });
    }

    pub(crate) fn settle(&mut self, context: &Context, project: &mut OpenProject) -> bool {
        let before = project.revision();
        for wish in std::mem::take(&mut self.wishes) {
            let done = read(project.project().script(&wish.file)).and_then(|graph| {
                let (after, made) =
                    graph_edits::apply(&graph, &wish.function, &wish.act, &mut chance())?;
                if after != graph {
                    let edit = Edit::Script(Some(after.write()));
                    let commands = vec![Command::new(&wish.file, edit)];
                    let name = wish.act.name(&wish.function);
                    project
                        .run(Author::Person, &name, commands)
                        .map_err(|refusal| refusal.to_string())?;
                }
                Ok(made)
            });
            match done {
                Ok(made) => {
                    self.refused = None;
                    if !made.is_empty() {
                        self.chosen = made.into_iter().collect();
                    }
                    match wish.act {
                        Act::NewFunction(name) => self.show_function(Some(wish.file), &name),
                        Act::RemoveFunction => self.function = None,
                        Act::Delete(_) => self.chosen.clear(),
                        _ => {}
                    }
                }
                Err(reason) => self.refused = Some(reason),
            }
            context.request_repaint();
        }
        project.revision() != before
    }

    fn files(&mut self, project: &OpenProject, own: &AssetPath) -> Names {
        let at = project.revision();
        if !self.names.as_ref().is_some_and(|(known, _)| *known == at) {
            let graphs = project.project().graphs();
            let mut files: Names = graphs
                .filter(|(file, _)| *file == own || is_shared(file.as_str()))
                .map(|(file, text)| {
                    let names = read(Some(text))
                        .map(|graph| graph.functions.keys().cloned().collect())
                        .unwrap_or_default();
                    (file.clone(), names)
                })
                .collect();
            files.sort_by_key(|(file, _)| (file != own, file.clone()));
            self.names = Some((at, files));
        }
        let names = self.names.as_ref();
        names.map_or_else(Vec::new, |(_, files)| files.clone())
    }

    fn mistakes(&mut self, project: &OpenProject, path: &AssetPath) {
        let at = project.revision();
        if self.wrong.as_ref().is_some_and(|(known, _)| *known == at) {
            return;
        }
        let saving = project.folder().about().saving.unwrap_or_default();
        let checked = check(project.project(), project.file(), saving);
        let here = checked.found.into_iter();
        let here = here.filter(|it| it.file.as_deref() == Some(path.as_str()));
        let wrong = here.map(|it| {
            let (function, id) = match it.at_box {
                Some(at) => (Some(at.function), Some(at.id)),
                None => (None, None),
            };
            Wrong {
                function,
                id,
                reason: it.reason,
            }
        });
        self.wrong = Some((at, wrong.collect()));
    }

    fn told(&self, name: &str, id: &str) -> Vec<&str> {
        let wrong = self.wrong.iter().flat_map(|(_, wrong)| wrong);
        let here = wrong.filter(|it| it.function.as_deref() == Some(name));
        here.filter(|it| it.id.as_deref() == Some(id))
            .map(|it| it.reason.as_str())
            .collect()
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, project: &OpenProject, selection: &Selection) {
        let own = graph_of(project.file()).filter(|_| project.level().is_some());
        let Some(own) = own else {
            ui.centered_and_justified(|ui| ui.weak("No level is open"));
            return;
        };
        let files = self.files(project, &own);
        let is_of_here = |file: &AssetPath| *file == own || is_shared(file.as_str());
        if !self.file.as_ref().is_some_and(is_of_here) {
            self.file = None;
        }
        let path = self.file.clone().unwrap_or_else(|| own.clone());
        let at = project.revision();
        let is_read = |read: &Read| read.0 == at && read.1 == path;
        let (_, _, graph) = match self.read.take().filter(is_read) {
            Some(read) => read,
            None => (at, path.clone(), read(project.project().script(&path))),
        };
        self.mistakes(project, &path);
        let full = ui.available_rect_before_wrap();
        let (list, ground) = full.split_left_right_at_x(full.left() + LIST_WIDE);
        ui.scope_builder(UiBuilder::new().max_rect(list.shrink(6.0)), |ui| {
            self.list(ui, &own, &path, &files);
        });
        let known = |name: &String| {
            graph
                .as_ref()
                .is_ok_and(|it| it.functions.contains_key(name))
        };
        if !self.function.as_ref().is_some_and(known) {
            let first = graph
                .as_ref()
                .ok()
                .and_then(|it| it.functions.keys().next());
            self.function = first.cloned();
            self.chosen.clear();
            self.fits = true;
        }
        ui.scope_builder(UiBuilder::new().max_rect(ground), |ui| {
            ui.set_clip_rect(ground.intersect(ui.clip_rect()));
            let field = look::of(ui.ctx()).colors.field;
            ui.painter().rect_filled(ground, 0.0, field);
            match (&graph, self.function.clone()) {
                (Err(reason), _) => {
                    let warning = look::of(ui.ctx()).colors.warning;
                    let words = format!("{path} cannot be read, so none of it runs: {reason}");
                    ui.colored_label(warning, words);
                }
                (Ok(_), None) => {
                    let words = "No function is drawn yet. Name one under New function";
                    ui.centered_and_justified(|ui| ui.weak(words));
                }
                (Ok(graph), Some(name)) => {
                    let functions: Vec<String> = files
                        .iter()
                        .flat_map(|(_, names)| names.iter().cloned())
                        .collect();
                    self.ground(ui, project, selection, &path, graph, &name, &functions);
                }
            }
        });
        self.read = Some((at, path, graph));
    }

    fn list(
        &mut self,
        ui: &mut Ui,
        own: &AssetPath,
        path: &AssetPath,
        files: &[(AssetPath, Vec<String>)],
    ) {
        ui.strong("New function");
        let field = TextEdit::singleline(&mut self.naming)
            .hint_text("door_scare")
            .desired_width(f32::INFINITY);
        let field = ui.add(field);
        call(ui, &field, "Name of the new function");
        let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        let about = "Makes a function with its Start box, to be drawn with boxes and wires";
        if ui.button("Create").on_hover_text(about).clicked() || entered {
            let name = std::mem::take(&mut self.naming);
            self.ask(own, "", Act::NewFunction(name.trim().to_string()));
        }
        ui.separator();
        let mut removes = false;
        ScrollArea::vertical()
            .id_salt("graph functions")
            .auto_shrink(false)
            .show(ui, |ui| {
                for (file, names) in files {
                    if file != own {
                        ui.weak(file.file_name());
                    }
                    for name in names {
                        let is_shown = file == path && self.function.as_ref() == Some(name);
                        if ui.selectable_label(is_shown, name).clicked() && !is_shown {
                            self.show_function(Some(file.clone()), name);
                        }
                    }
                }
                if files.iter().all(|(_, names)| names.is_empty()) {
                    ui.weak("No functions yet");
                }
                if self.function.is_some() {
                    ui.separator();
                    let about = "Removes the function that is shown, with all its boxes";
                    let button = ui.small_button("Remove This Function");
                    removes = button.on_hover_text(about).clicked();
                }
            });
        if let (true, Some(name)) = (removes, self.function.clone()) {
            self.ask(path, &name, Act::RemoveFunction);
        }
    }

    fn fit(&mut self, ground: Rect, seen: &[Seen]) {
        let Some(first) = seen.first() else {
            return;
        };
        let around = |one: &Seen| Rect::from_min_size(one.at.to_pos2(), one.size);
        let all = seen
            .iter()
            .fold(around(first), |all, one| all.union(around(one)));
        if seen.len() == 1 {
            self.zoom = 1.0;
            self.pan = vec2(ROOM_AROUND, ground.height() * 0.4) - all.min.to_vec2();
            return;
        }
        let room = (ground.size() - Vec2::splat(2.0 * ROOM_AROUND)).max(Vec2::splat(1.0));
        let zoom = (room.x / all.width()).min(room.y / all.height());
        self.zoom = zoom.clamp(SMALLEST, 1.0);
        self.pan = ground.size() / 2.0 - all.center().to_vec2() * self.zoom;
    }

    fn look_closer(&mut self, ui: &Ui, ground: Rect) {
        let over = ui.input(|input| input.pointer.hover_pos());
        let Some(over) = over.filter(|at| ground.contains(*at) && self.menu.is_none()) else {
            return;
        };
        let (wheel, pinch) = ui.input(|input| (input.smooth_scroll_delta.y, input.zoom_delta()));
        let by = pinch * 2f32.powf(wheel / WHEEL_FOR_TWICE);
        if (by - 1.0).abs() < 1e-4 {
            return;
        }
        let lens = Lens {
            origin: ground.min + self.pan,
            zoom: self.zoom,
        };
        let held = lens.back(over);
        self.zoom = (self.zoom * by).clamp(SMALLEST, LARGEST);
        self.pan = over - ground.min - held * self.zoom;
    }

    #[allow(clippy::too_many_arguments)]
    fn ground(
        &mut self,
        ui: &mut Ui,
        project: &OpenProject,
        selection: &Selection,
        path: &AssetPath,
        graph: &GraphFile,
        name: &str,
        functions: &[String],
    ) {
        let ground = ui.max_rect();
        let Some(function) = graph.functions.get(name) else {
            return;
        };
        let look = look::of(ui.ctx());
        let colors = &look.colors;
        let back = ui.interact(ground, Id::unique("graph ground"), Sense::click_and_drag());
        named(&back, "Graph ground");
        let pressed = ui.input(|input| input.pointer.any_pressed());
        if let (true, Some(at)) = (pressed, ui.input(|input| input.pointer.interact_pos())) {
            self.has_keys = ground.contains(at);
        }
        if self.zoom <= 0.0 {
            self.zoom = 1.0;
            self.fits = true;
        }
        let (moving, chosen_before) = (self.moving, self.chosen.clone());
        let moved = moving.map(|by| (&chosen_before, by));
        let seen = seen(project, path, graph, name, moved);
        if std::mem::take(&mut self.fits) {
            self.fit(ground, &seen);
        }
        self.look_closer(ui, ground);
        if back.dragged_by(PointerButton::Secondary) || back.dragged_by(PointerButton::Middle) {
            self.pan += back.drag_delta();
        }
        let lens = Lens {
            origin: ground.min + self.pan,
            zoom: self.zoom,
        };
        let held = ui.input(|input| {
            let of_the_button = input.events.iter().rev().find_map(|event| match event {
                Event::PointerButton { modifiers, .. } => Some(*modifiers),
                _ => None,
            });
            of_the_button.unwrap_or(input.modifiers)
        });
        let adds = held.shift || held.command;
        let pointer = ui.input(|input| input.pointer.interact_pos());
        if back.drag_started_by(PointerButton::Primary)
            && let Some(at) = back.interact_pointer_pos()
        {
            self.marquee = Some((at, at));
        }
        if let (Some((_, to)), Some(at)) = (&mut self.marquee, pointer) {
            *to = at;
        }
        if back.drag_stopped()
            && let Some((from, to)) = self.marquee.take()
        {
            let around = Rect::from_two_pos(from, to);
            if !adds {
                self.chosen.clear();
            }
            let inside = seen.iter().filter(|one| around.intersects(one.rect(lens)));
            self.chosen.extend(inside.map(|one| one.id.clone()));
        }
        if back.clicked() {
            self.chosen.clear();
            self.menu = None;
        }
        if back.secondary_clicked()
            && let Some(at) = pointer
        {
            self.menu = Some(Menu {
                at,
                place: snapped(lens.back(at) - vec2(0.0, HEAD / 2.0)),
                from: None,
                query: String::new(),
                fresh: true,
            });
        }
        let reached = graph_edits::reached(function);
        let painter = ui.painter_at(ground);
        let by_id: BTreeMap<&str, &Seen> = seen.iter().map(|one| (one.id.as_str(), one)).collect();
        for (from, to) in &function.wires {
            let source = graph_edits::source(from);
            let (Some(one), Some(other)) = (by_id.get(source), by_id.get(to.as_str())) else {
                continue;
            };
            let exit = from.split_once('.').map(|(_, exit)| exit);
            let (from, to) = (lens.at(one.exit(exit)), lens.at(other.entry()));
            if !Rect::from_two_pos(from, to).expand(40.0).intersects(ground) {
                continue;
            }
            let color = if reached.contains(source) {
                colors.text
            } else {
                colors.quiet_text.gamma_multiply(0.5)
            };
            painter.line(wire(from, to), Stroke::new(1.5 * self.zoom.max(0.6), color));
        }
        if let (Some((_, to)), Some(at)) = (&mut self.wiring, pointer) {
            *to = at;
        }
        let mut dropped = None;
        for one in &seen {
            let rect = one.rect(lens);
            if !rect.expand(PIN * 2.0).intersects(ground) {
                continue;
            }
            let pale = if reached.contains(&one.id) { 1.0 } else { 0.45 };
            let told = self.told(name, &one.id).join("\n");
            let is_chosen = self.chosen.contains(&one.id);
            let id = Id::unique(("graph box", one.id.as_str()));
            let around = ui.interact(rect, id, Sense::click_and_drag());
            named(&around, &format!("Box {}", one.title));
            if around.clicked() {
                if !adds {
                    self.chosen.clear();
                }
                if adds && is_chosen {
                    self.chosen.remove(&one.id);
                } else {
                    self.chosen.insert(one.id.clone());
                }
            }
            if around.double_clicked() {
                let object = one.step.as_ref().and_then(graph_menu::object_of);
                let object = object.and_then(|id| ObjectId::new(id).ok());
                self.goes_to = object.map(Target::Object);
            }
            if around.drag_started_by(PointerButton::Primary) {
                if !is_chosen {
                    if !adds {
                        self.chosen.clear();
                    }
                    self.chosen.insert(one.id.clone());
                }
                self.moving = Some(Vec2::ZERO);
            }
            if around.dragged_by(PointerButton::Primary)
                && let Some(by) = &mut self.moving
            {
                *by += around.drag_delta() / self.zoom;
            }
            if around.drag_stopped()
                && let Some(by) = self.moving.take()
            {
                let chosen = seen.iter().filter(|it| self.chosen.contains(&it.id));
                let places = chosen.map(|it| {
                    let was = it.at - moving.unwrap_or_default();
                    (it.id.clone(), snapped(was + by))
                });
                let places: Vec<(String, [i64; 2])> = places.collect();
                self.ask(path, name, Act::Move(places));
            }
            let fill = colors.raised.gamma_multiply(pale);
            let head = Rect::from_min_size(rect.min, vec2(rect.width(), HEAD * self.zoom));
            let (head_fill, head_text) = match one.step {
                None => (colors.accent, colors.on_accent),
                Some(_) => (colors.bar, colors.bright_text),
            };
            painter.rect_filled(rect, look.round(), fill);
            painter.rect_filled(head, look.round(), head_fill.gamma_multiply(pale));
            let stroke = if !told.is_empty() {
                Stroke::new(2.0, colors.warning)
            } else if is_chosen {
                Stroke::new(2.0, colors.accent)
            } else {
                Stroke::new(1.0, colors.line)
            };
            painter.rect_stroke(rect, look.round(), stroke, StrokeKind::Outside);
            if self.is_lit(name, &one.id) {
                let glow = Stroke::new(3.0, colors.bright_text);
                painter.rect_stroke(rect.expand(3.0), look.round(), glow, StrokeKind::Outside);
                ui.ctx().request_repaint();
            }
            let letters = TITLE_SIZE * self.zoom;
            let small = SMALL_SIZE * self.zoom;
            if let Some(ticks) = self.ticks_left(name, &one.id)
                && small >= SMALLEST_LETTERS
            {
                let left = format!("{:.1} s left", ticks as f32 / TICKS_IN_A_SECOND);
                let at = rect.right_top() - vec2(0.0, 3.0);
                let font = FontId::proportional(small);
                painter.text(at, Align2::RIGHT_BOTTOM, left, font, colors.bright_text);
                ui.ctx().request_repaint();
            }
            if letters >= SMALLEST_LETTERS {
                let at = head.left_center() + vec2(PIN * 1.6 * self.zoom, 0.0);
                let font = FontId::proportional(letters);
                let color = head_text.gamma_multiply(pale);
                let inside = painter.with_clip_rect(head.shrink2(vec2(PIN * self.zoom, 0.0)));
                inside.text(at, Align2::LEFT_CENTER, &one.title, font, color);
            }
            if !told.is_empty() && small >= SMALLEST_LETTERS {
                let at = rect.left_bottom() + vec2(0.0, 3.0);
                let font = FontId::proportional(small);
                painter.text(at, Align2::LEFT_TOP, &told, font, colors.warning);
            }
            if one.step.is_some() {
                let at = lens.at(one.entry());
                let spot = Rect::from_center_size(at, Vec2::splat(PIN * 2.6 * self.zoom));
                let id = Id::unique(("graph entry", one.id.as_str()));
                let entry = ui.interact(spot, id, Sense::click());
                named(&entry, &format!("Entry of {}", one.title));
                if entry.secondary_clicked() {
                    self.ask(path, name, Act::CutInto(one.id.clone()));
                }
                painter.circle(
                    at,
                    PIN * self.zoom,
                    colors.field,
                    Stroke::new(1.5, colors.text),
                );
            }
            for exit in graph_edits::exits(one.step.as_ref()) {
                let key = graph_edits::key(&one.id, exit);
                let at = lens.at(one.exit(exit));
                let spot = Rect::from_center_size(at, Vec2::splat(PIN * 2.6 * self.zoom));
                let id = Id::unique(("graph exit", key.as_str()));
                let out = ui.interact(spot, id, Sense::click_and_drag());
                let label = match exit {
                    Some(exit) => format!("Exit {exit} of {}", one.title),
                    None => format!("Exit of {}", one.title),
                };
                named(&out, &label);
                if out.drag_started_by(PointerButton::Primary) {
                    self.wiring = Some((key.clone(), at));
                    self.menu = None;
                }
                if out.drag_stopped()
                    && let Some((from, to)) = self.wiring.take()
                {
                    dropped = Some((from, to));
                }
                if out.secondary_clicked() {
                    self.ask(path, name, Act::Unwire(key.clone()));
                }
                let is_wired = function.wires.contains_key(&key);
                let fill = if is_wired { colors.text } else { colors.field };
                painter.circle(at, PIN * self.zoom, fill, Stroke::new(1.5, colors.text));
                if let Some(exit) = exit
                    && small >= SMALLEST_LETTERS
                {
                    let at = at - vec2(PIN * 1.8 * self.zoom, 0.0);
                    let font = FontId::proportional(small);
                    painter.text(at, Align2::RIGHT_CENTER, exit, font, colors.quiet_text);
                }
            }
            if self.zoom >= FIELDS_FROM
                && let Some(step) = &one.step
            {
                self.fields(ui, path, name, one, step, rect);
            }
            if !told.is_empty() {
                around.on_hover_text(told);
            }
        }
        if let Some((from, to)) = &self.wiring
            && let Some(one) = by_id.get(graph_edits::source(from))
        {
            let exit = from.split_once('.').map(|(_, exit)| exit);
            let from = lens.at(one.exit(exit));
            painter.line(wire(from, *to), Stroke::new(2.0, colors.accent));
        }
        if let Some((from, at)) = dropped {
            let source = graph_edits::source(&from).to_string();
            let over = seen.iter().rev().find(|one| one.rect(lens).contains(at));
            match over {
                Some(one) if one.id != source => {
                    let to = one.id.clone();
                    self.ask(path, name, Act::Wire { from, to });
                }
                Some(_) => {}
                None if ground.contains(at) => {
                    self.menu = Some(Menu {
                        at,
                        place: snapped(lens.back(at) - vec2(0.0, HEAD / 2.0)),
                        from: Some(from),
                        query: String::new(),
                        fresh: true,
                    });
                }
                None => {}
            }
        }
        if let Some((from, to)) = self.marquee {
            let around = Rect::from_two_pos(from, to);
            painter.rect_filled(around, 0.0, colors.accent.gamma_multiply(0.15));
            let stroke = Stroke::new(1.0, colors.accent);
            painter.rect_stroke(around, 0.0, stroke, StrokeKind::Inside);
        }
        if let Some(refused) = &self.refused {
            let at = ground.left_top() + vec2(10.0, 8.0);
            let font = FontId::proportional(TITLE_SIZE);
            painter.text(at, Align2::LEFT_TOP, refused, font, colors.warning);
        }
        self.keys(ui, path, graph, name, &seen, lens, ground);
        self.offer(ui, project, selection, path, name, functions);
    }

    fn fields(
        &mut self,
        ui: &mut Ui,
        path: &AssetPath,
        name: &str,
        one: &Seen,
        step: &Step,
        rect: Rect,
    ) {
        let look = look::of(ui.ctx());
        let zoom = self.zoom;
        let small = FontId::proportional(SMALL_SIZE * zoom);
        let two = graph_edits::exits(Some(step)).len() > 1;
        let right = if two { 40.0 * zoom } else { PIN * zoom };
        for (row, slot) in graph_edits::slots(step).into_iter().enumerate() {
            let top = rect.top() + (HEAD + row as f32 * LINE) * zoom;
            let line = Rect::from_min_max(
                egui::pos2(rect.left() + PIN * 1.6 * zoom, top + 2.0 * zoom),
                egui::pos2(rect.right() - right, top + (LINE - 2.0) * zoom),
            );
            let (words, field) = line.split_left_right_at_x(line.left() + line.width() * 0.4);
            let painter = ui.painter_at(words);
            painter.text(
                words.left_center(),
                Align2::LEFT_CENTER,
                slot.label(),
                small.clone(),
                look.colors.quiet_text,
            );
            let label = format!("{}: {}", one.title, slot.label());
            let now = graph_edits::shown(step, slot);
            if slot == Slot::Is {
                let builder = UiBuilder::new().max_rect(field).id_salt((&one.id, row));
                let mut picked = None;
                ui.scope_builder(builder, |ui| {
                    let text = egui::RichText::new(&now).font(small.clone());
                    let (button, _) = egui::containers::menu::MenuButton::new(text).ui(ui, |ui| {
                        for (_, words) in graph_edits::ways() {
                            if ui.button(*words).clicked() {
                                picked = Some(*words);
                                ui.close();
                            }
                        }
                    });
                    call(ui, &button, &label);
                });
                if let Some(words) = picked {
                    self.put(path, name, &one.id, step, slot, words);
                }
                continue;
            }
            let is_typed = |typing: &Typing| typing.id == one.id && typing.slot == slot;
            let mut text = match self.typing.as_ref().filter(|typing| is_typed(typing)) {
                Some(typing) => typing.text.clone(),
                None => now,
            };
            let id = Id::unique(("graph field", one.id.as_str(), row));
            let edit = TextEdit::singleline(&mut text)
                .id(id)
                .font(FontId::proportional(SMALL_SIZE * zoom))
                .margin(egui::Margin::symmetric(3, 0))
                .desired_width(field.width());
            let edit = ui.put(field, edit);
            call(ui, &edit, &label);
            if edit.changed() {
                self.typing = Some(Typing {
                    id: one.id.clone(),
                    slot,
                    text,
                });
            }
            if edit.lost_focus()
                && let Some(typing) = self.typing.take_if(|typing| is_typed(typing))
            {
                self.put(path, name, &one.id, step, slot, &typing.text);
            }
        }
    }

    fn put(&mut self, path: &AssetPath, name: &str, id: &str, step: &Step, slot: Slot, text: &str) {
        match graph_edits::put(step, slot, text) {
            Ok(step) => {
                let id = id.to_string();
                self.ask(path, name, Act::Put { id, step });
            }
            Err(reason) => self.refused = Some(reason),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn keys(
        &mut self,
        ui: &Ui,
        path: &AssetPath,
        graph: &GraphFile,
        name: &str,
        seen: &[Seen],
        lens: Lens,
        ground: Rect,
    ) {
        if ui.input(|input| input.key_pressed(Key::Escape)) {
            self.wiring = None;
            self.marquee = None;
            self.moving = None;
        }
        if !self.has_keys || self.menu.is_some() || ui.ctx().text_edit_focused() {
            return;
        }
        let (mut copies, mut cuts, mut pasted) = (false, false, None);
        let pressed =
            |held: Modifiers, key: Key| ui.input_mut(|input| input.consume_key(held, key));
        let deletes =
            pressed(Modifiers::NONE, Key::Delete) || pressed(Modifiers::NONE, Key::Backspace);
        let doubles = pressed(Modifiers::COMMAND, Key::D);
        copies |= pressed(Modifiers::COMMAND, Key::C);
        cuts |= pressed(Modifiers::COMMAND, Key::X);
        if pressed(Modifiers::COMMAND, Key::A) {
            self.chosen = seen.iter().map(|one| one.id.clone()).collect();
        }
        if pressed(Modifiers::NONE, Key::Home) {
            self.fits = true;
            ui.ctx().request_repaint();
        }
        ui.input(|input| {
            for event in &input.events {
                match event {
                    Event::Copy => copies = true,
                    Event::Cut => cuts = true,
                    Event::Paste(text) => pasted = Some(text.clone()),
                    _ => {}
                }
            }
        });
        let boxes: BTreeSet<String> = self
            .chosen
            .iter()
            .filter(|id| *id != START)
            .cloned()
            .collect();
        let text = graph_edits::copy(graph, name, &boxes);
        if let (true, Some(text)) = (copies || cuts, &text) {
            ui.ctx().copy_text(text.clone());
        }
        if (deletes || cuts) && !boxes.is_empty() {
            self.ask(path, name, Act::Delete(boxes.iter().cloned().collect()));
        }
        if let (true, Some(text)) = (doubles, text) {
            let chosen = seen.iter().filter(|one| boxes.contains(&one.id));
            let corner = chosen.fold(Vec2::splat(f32::MAX), |least, one| least.min(one.at));
            let at = snapped(corner + Vec2::splat(COPY_APART as f32));
            self.ask(path, name, Act::Paste { text, at });
        }
        if let Some(text) = pasted {
            let over = ui.input(|input| input.pointer.hover_pos());
            let at = over
                .filter(|at| ground.contains(*at))
                .unwrap_or(ground.center());
            let at = snapped(lens.back(at));
            self.ask(path, name, Act::Paste { text, at });
        }
    }

    fn offer(
        &mut self,
        ui: &Ui,
        project: &OpenProject,
        selection: &Selection,
        path: &AssetPath,
        name: &str,
        functions: &[String],
    ) {
        let Some(mut menu) = self.menu.take() else {
            return;
        };
        let level = project.level().filter(|_| !is_shared(path.as_str()));
        let first = selection.main().and_then(|target| match target {
            Target::Object(id) => Some(id),
            _ => None,
        });
        let others: Vec<String> = functions.iter().filter(|it| *it != name).cloned().collect();
        let offers = graph_menu::offers(project.project().kinds(), level, first, &others);
        let mut picked = None;
        let area = Area::new(Id::unique("graph list of boxes"))
            .order(Order::Foreground)
            .fixed_pos(menu.at)
            .show(ui.ctx(), |ui| {
                Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(MENU_WIDE);
                    let field = TextEdit::singleline(&mut menu.query)
                        .hint_text("Search")
                        .desired_width(f32::INFINITY);
                    let field = ui.add(field);
                    call(ui, &field, "Search boxes");
                    if menu.fresh {
                        field.request_focus();
                    }
                    let found = graph_menu::found(&offers, &menu.query);
                    let entered =
                        field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                    if entered {
                        picked = found.first().map(|offer| offer.step.clone());
                    }
                    ScrollArea::vertical()
                        .id_salt("graph offers")
                        .max_height(MENU_HIGH)
                        .show(ui, |ui| {
                            for offer in found.iter().take(MOST_OFFERED) {
                                let button = ui.button(&offer.title);
                                if button.on_hover_text(&offer.about).clicked() {
                                    picked = Some(offer.step.clone());
                                }
                            }
                            if found.is_empty() {
                                ui.weak("Nothing is called that");
                            }
                        });
                });
            });
        let escaped = ui.input(|input| input.key_pressed(Key::Escape));
        let closes = escaped || (!menu.fresh && area.response.clicked_elsewhere());
        menu.fresh = false;
        match picked {
            Some(step) => {
                let (at, from) = (menu.place, menu.from);
                self.ask(path, name, Act::Add { step, at, from });
            }
            None if closes => {}
            None => self.menu = Some(menu),
        }
    }
}
