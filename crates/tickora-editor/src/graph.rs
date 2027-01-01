use std::collections::hash_map::RandomState;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{BuildHasher, Hasher};
use std::rc::Rc;

use egui::{
    Area, ComboBox, Context, Event, Frame, Id, Key, LayerId, Modifiers, Order, PointerButton,
    Popup, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2,
    ViewportCommand, emath::TSTransform, vec2,
};
use egui_snarl::ui::SnarlWidget;
use tickora_app::BoxesRun;
use tickora_core::debugging::{Mark, Spot};
use tickora_core::path::AssetPath;
use tickora_core::rng::Rng;
use tickora_project::graph::{Function, GRAPH_FOLDER, GraphFile, Input, START, Sort, Step};
use tickora_project::{Author, Command, Edit, ObjectId, Value, graph_of, is_shared};
use tickora_script::check;
use tickora_script::graph_functions::{self, Reshape};
use tickora_script::renaming::Followed;

use crate::details::{Details, call};
use crate::fields::{BoxSpot, Target, part_text};
use crate::graph_edits::{self, Act};
use crate::graph_fields::{Cast, Changed, Pen, Signature};
use crate::graph_menu;
use crate::graph_view::{self, Deed, Drawing, End, Shown, Stopping, Viewer};
use crate::look;
use crate::open::OpenProject;
use crate::selection::Selection;
use crate::stops::Stops;

pub use crate::graph_view::{ENTRY, FIELDS_FROM, HEAD};

pub const GRID: i64 = 20;
pub const SMALLEST: f32 = 0.1;
pub const LARGEST: f32 = 2.0;
pub const LIT_FOR: f64 = 0.5;
const LIST_WIDE: f32 = 190.0;
const BETWEEN: f32 = 4.0;
const TICKS_IN_A_SECOND: f32 = 60.0;
const ROOM_AROUND: f32 = 60.0;
const WHEEL_FOR_TWICE: f32 = 290.0;
const MENU_WIDE: f32 = 300.0;
const MENU_HIGH: f32 = 320.0;
const MOST_OFFERED: usize = 200;
const COPY_APART: i64 = 40;
const FOR_EVERY_LEVEL: &str = "functions.graph.json";
const NOTHING: &str = "nothing";

#[derive(Default)]
struct Made {
    boxes: Vec<String>,
    shows: Option<String>,
    by_hand: Vec<String>,
}

struct Wish {
    file: AssetPath,
    function: String,
    act: Act,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Carry {
    From(Vec<String>),
    Into(String),
}

struct Menu {
    at: Pos2,
    place: [i64; 2],
    carry: Option<Carry>,
    changes: Wires,
    query: String,
    fresh: bool,
}

struct Wrong {
    function: Option<String>,
    id: Option<String>,
    reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Stamp {
    revision: u64,
    file: AssetPath,
    function: String,
}

type Read = (u64, AssetPath, Result<GraphFile, String>);
type Names = Vec<(AssetPath, Vec<String>)>;
type Wires = Vec<(String, Option<String>)>;
type Places = BTreeMap<String, Vec2>;

struct Sheet<'a> {
    path: &'a AssetPath,
    graph: &'a GraphFile,
    name: &'a str,
    function: &'a Function,
    places: &'a Places,
}

#[derive(Default)]
pub struct GraphPanel {
    file: Option<AssetPath>,
    function: Option<String>,
    chosen: BTreeSet<String>,
    pan: Vec2,
    zoom: f32,
    lens: TSTransform,
    fits: bool,
    moving: Option<Vec2>,
    marquee: Option<(Pos2, Pos2)>,
    carry: Option<Carry>,
    carried_from: Option<Pos2>,
    is_stopped: bool,
    menu: Option<Menu>,
    naming: String,
    is_for_every_level: bool,
    renaming: String,
    naming_a_value: String,
    sort_of_a_value: Option<Sort>,
    came_from: Vec<(AssetPath, String)>,
    enters: Option<(AssetPath, String)>,
    form: Details,
    copied: Option<String>,
    wishes: Vec<Wish>,
    refused: Option<String>,
    has_keys: bool,
    read: Option<Read>,
    names: Option<(u64, AssetPath, Names)>,
    wrong: Option<(u64, AssetPath, Vec<Wrong>)>,
    drawing: Drawing,
    drawn: Option<Stamp>,
    cast: Cast,
    pub(crate) goes_to: Option<Target>,
    marks: Option<Mark>,
    brings: Option<String>,
    lit: Vec<(String, String, f64)>,
    waits: Vec<(String, String, u32)>,
    now: f64,
}

fn named(response: &egui::Response, label: &str) {
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
}

fn free_name(files: &[(AssetPath, Vec<String>)]) -> String {
    let is_free = |name: &String| files.iter().all(|(_, names)| !names.contains(name));
    let mut names = (1..).map(|at| format!("function_{at}"));
    names.find(is_free).unwrap_or_default()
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

fn run(project: &mut OpenProject, step: &str, commands: Vec<Command>) -> Result<(), String> {
    let done = project.run(Author::Person, step, commands);
    done.map(drop).map_err(|refusal| refusal.to_string())
}

fn follow(
    project: &mut OpenProject,
    step: &str,
    Followed { commands, by_hand }: Followed,
) -> Result<Made, String> {
    run(project, step, commands)?;
    Ok(Made {
        by_hand,
        ..Made::default()
    })
}

fn make_a_function(
    project: &mut OpenProject,
    file: &AssetPath,
    function: &str,
    act: &Act,
    ids: &[String],
) -> Result<Made, String> {
    let taken = graph_functions::names_beside(project.project(), file);
    let mut names = (1..).map(|at| format!("function_{at}"));
    let new = names.find(|name| !taken.contains(name)).unwrap_or_default();
    let mut graph = read(project.project().script(file))?;
    let places = graph_edits::placed(&graph, function);
    graph.places.insert(function.to_string(), places);
    let chosen: BTreeSet<String> = ids.iter().cloned().collect();
    let gives = |name: &str| graph_functions::what_it_gives(project.project(), file, name);
    let made = graph_functions::made_of(&graph, function, &chosen, &new, gives, &mut chance())?;
    let edit = Edit::Script(Some(made.graph.write()));
    let commands = vec![Command::new(file, edit)];
    run(project, &act.name(function), commands)?;
    Ok(Made {
        boxes: vec![made.run],
        ..Made::default()
    })
}

fn change(
    project: &mut OpenProject,
    file: &AssetPath,
    function: &str,
    act: &Act,
) -> Result<Made, String> {
    let step = act.name(function);
    match act {
        Act::MakeFunction(ids) => return make_a_function(project, file, function, act, ids),
        Act::RenameFunction(new) => {
            let followed = graph_functions::renaming(project.project(), file, function, new)?;
            let made = follow(project, &step, followed)?;
            return Ok(Made {
                shows: Some(new.clone()),
                ..made
            });
        }
        Act::Reshape(change) => {
            let followed = graph_functions::reshaped(project.project(), file, function, change)?;
            return follow(project, &step, followed);
        }
        _ => {}
    }
    let graph = read(project.project().script(file))?;
    let (after, boxes) = graph_edits::apply(&graph, function, act, &mut chance())?;
    if after != graph {
        let commands = vec![Command::new(file, Edit::Script(Some(after.write())))];
        run(project, &step, commands)?;
    }
    let shows = match act {
        Act::NewFunction(name) => Some(name.clone()),
        _ => None,
    };
    Ok(Made {
        boxes,
        shows,
        by_hand: Vec::new(),
    })
}

fn signatures(project: &OpenProject, own: &AssetPath) -> BTreeMap<String, Signature> {
    let graphs = project.project().graphs();
    let seen = graphs.filter(|(file, _)| *file == own || is_shared(file.as_str()));
    let read = seen.filter_map(|(_, text)| read(Some(text)).ok());
    let functions = read.flat_map(|graph| graph.functions.into_iter());
    functions
        .map(|(name, function)| {
            let signature = Signature {
                takes: function.takes,
                gives: function.gives,
            };
            (name, signature)
        })
        .collect()
}

pub(crate) fn write_box(
    project: &mut OpenProject,
    file: &AssetPath,
    spot: &BoxSpot,
    value: Option<&Value>,
) -> Result<(), String> {
    let text = value.map(|value| part_text(value, 0)).unwrap_or_default();
    let graph = read(project.project().script(file))?;
    let function = graph.functions.get(&spot.function);
    let one = function.and_then(|function| function.boxes.get(&spot.id));
    let step = &one.ok_or("The box is no longer there")?.step;
    let act = Act::Put {
        id: spot.id.clone(),
        step: graph_edits::put(step, spot.part, &text)?,
    };
    change(project, file, &spot.function, &act).map(drop)
}

fn boxes_of(project: &OpenProject, sheet: &Sheet, told: impl Fn(&str) -> String) -> Vec<Shown> {
    let level = project.level().filter(|_| !is_shared(sheet.path.as_str()));
    let reached = graph_edits::reached(sheet.function);
    let start = std::iter::once((START, None));
    let boxes = sheet.function.boxes.iter();
    let boxes = boxes.map(|(id, one)| (id.as_str(), Some(&one.step)));
    let shown = |(id, step): (&str, Option<&Step>)| Shown {
        id: id.to_string(),
        title: step.map_or_else(
            || "Start".to_string(),
            |step| graph_menu::title_of(level, step),
        ),
        step: step.cloned(),
        told: told(id),
        is_reached: reached.contains(id),
    };
    start.chain(boxes).map(shown).collect()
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

    pub fn on_screen(&self, place: Rect) -> Rect {
        self.lens * place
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
        self.refused.as_deref().or_else(|| self.form.refused())
    }

    pub(crate) fn has_keyboard(&self) -> bool {
        self.has_keys
    }

    pub(crate) fn is_changing(&self) -> bool {
        self.form.is_changing()
    }

    pub(crate) fn finish(&mut self, project: &mut OpenProject) -> bool {
        self.refused = None;
        self.form.forget_refusal();
        self.form.finish(project)
    }

    pub fn show_function(&mut self, file: Option<AssetPath>, function: &str) {
        self.file = file;
        self.function = Some(function.to_string());
        self.chosen.clear();
        self.menu = None;
        self.fits = true;
    }

    pub(crate) fn see(&mut self, mark: &Mark) {
        let (Ok(file), Spot::Box { function, id }) = (AssetPath::new(&mark.file), &mark.spot)
        else {
            return;
        };
        let is_here = self.file.as_ref() == Some(&file);
        if !is_here || self.shown() != Some(function.as_str()) {
            self.show_function(Some(file), function);
        }
        self.brings = Some(id.clone());
    }

    pub(crate) fn take_mark(&mut self) -> Option<Mark> {
        self.marks.take()
    }

    pub(crate) fn forget(&mut self) {
        let copied = self.copied.take();
        *self = GraphPanel {
            copied,
            ..GraphPanel::default()
        };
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
        self.form.end(context, project);
        for wish in std::mem::take(&mut self.wishes) {
            self.form.forget_refusal();
            match change(project, &wish.file, &wish.function, &wish.act) {
                Ok(made) => {
                    self.refused = None;
                    if !made.by_hand.is_empty() {
                        let files = made.by_hand.join(", ");
                        let words = "These still name the function and were not changed";
                        self.refused = Some(format!("{words}: {files}"));
                    }
                    if !made.boxes.is_empty() {
                        self.chosen = made.boxes.into_iter().collect();
                    }
                    if let Some(name) = made.shows {
                        self.show_function(Some(wish.file), &name);
                    }
                    match wish.act {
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
        if !self
            .names
            .as_ref()
            .is_some_and(|(known, of, _)| *known == at && of == own)
        {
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
            self.names = Some((at, own.clone(), files));
        }
        let names = self.names.as_ref();
        names.map_or_else(Vec::new, |(_, _, files)| files.clone())
    }

    fn mistakes(&mut self, project: &OpenProject, path: &AssetPath) {
        let at = project.revision();
        let is_known = |(known, of, _): &(u64, AssetPath, Vec<Wrong>)| *known == at && of == path;
        if self.wrong.as_ref().is_some_and(is_known) {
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
        self.wrong = Some((at, path.clone(), wrong.collect()));
    }

    fn file_of(&self, function: &str) -> Option<AssetPath> {
        let (_, _, files) = self.names.as_ref()?;
        let mut files = files.iter();
        let found = files.find(|(_, names)| names.iter().any(|name| name == function));
        found.map(|(file, _)| file.clone())
    }

    fn go_into(&mut self, sheet: &Sheet, id: &str) -> bool {
        let Some(Step::Run(run)) = sheet.function.boxes.get(id).map(|one| &one.step) else {
            return false;
        };
        let file = self.file_of(&run.function);
        self.enters = file.map(|file| (file, run.function.clone()));
        if self.enters.is_some() {
            let here = (sheet.path.clone(), sheet.name.to_string());
            self.came_from.push(here);
        }
        true
    }

    fn told(&self, name: &str, id: &str) -> Vec<&str> {
        let here = self
            .wrong()
            .filter(|it| it.function.as_deref() == Some(name));
        here.filter(|it| it.id.as_deref() == Some(id))
            .map(|it| it.reason.as_str())
            .collect()
    }

    fn wrong(&self) -> impl Iterator<Item = &Wrong> {
        self.wrong.iter().flat_map(|(_, _, wrong)| wrong)
    }

    fn is_wrong(&self, name: &str) -> bool {
        self.wrong().any(|it| it.function.as_deref() == Some(name))
    }

    fn told_of_the_whole(&self) -> Vec<&str> {
        let whole = self.wrong().filter(|it| it.id.is_none());
        whole.map(|it| it.reason.as_str()).collect()
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        project: &OpenProject,
        selection: &Selection,
        stops: &Stops,
        stands: Option<&Mark>,
    ) {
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
            let shown = self.function.as_ref().zip(graph.as_ref().ok());
            let shown = shown.and_then(|(name, graph)| graph.functions.get(name));
            self.list(ui, (&own, &path), &files, shown);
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
                    let stopping = Stopping {
                        marked: stops.boxes_of(&path, &name),
                        stands_at: stands.and_then(|mark| box_in(mark, &path, &name)),
                    };
                    let drawn = (&path, graph, name.as_str());
                    self.ground(ui, project, selection, drawn, &functions, &stopping);
                }
            }
        });
        self.read = Some((at, path, graph));
        if let Some((file, function)) = self.enters.take() {
            self.show_function(Some(file), &function);
            ui.ctx().request_repaint();
        }
    }

    fn list_of_values(&mut self, ui: &mut Ui, path: &AssetPath, name: &str, shown: &Function) {
        let mut wanted = None;
        ui.separator();
        ui.strong("Values It Takes");
        for input in &shown.takes {
            ui.label(format!("{}: {}", input.name, input.sort.what()));
            if ui
                .small_button(format!("Take {} Away", input.name))
                .clicked()
            {
                wanted = Some(Reshape::TakeNoMore(input.name.clone()));
            }
        }
        let field = TextEdit::singleline(&mut self.naming_a_value)
            .hint_text("lamp")
            .desired_width(f32::INFINITY);
        let field = ui.add(field);
        call(ui, &field, "Name of the new value");
        let sort = self.sort_of_a_value.get_or_insert(Sort::Object);
        let kinds = ComboBox::from_id_salt("kind of the new value")
            .selected_text(sort.what())
            .show_ui(ui, |ui| {
                for one in Sort::ALL {
                    ui.selectable_value(sort, one, one.what());
                }
            });
        call(ui, &kinds.response, "Kind of the new value");
        let sort = *sort;
        if ui.button("Add a Value").clicked() {
            let name = std::mem::take(&mut self.naming_a_value);
            let name = name.trim().to_string();
            wanted = Some(Reshape::Take(Input { name, sort }));
        }
        ui.strong("Value It Gives");
        let mut gives = shown.gives;
        let given = ComboBox::from_id_salt("value it gives")
            .selected_text(gives.map_or(NOTHING, Sort::what))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut gives, None, NOTHING);
                for one in Sort::ALL {
                    ui.selectable_value(&mut gives, Some(one), one.what());
                }
            });
        call(ui, &given.response, "Value it gives");
        if gives != shown.gives {
            wanted = Some(Reshape::Give(gives));
        }
        if let Some(change) = wanted {
            self.ask(path, name, Act::Reshape(change));
        }
    }

    fn list_of_names(&mut self, ui: &mut Ui, path: &AssetPath, name: &str) {
        let field = TextEdit::singleline(&mut self.renaming)
            .hint_text(name)
            .desired_width(f32::INFINITY);
        let field = ui.add(field);
        call(ui, &field, "New name of this function");
        let about = "Renames the function that is shown, and all that runs it";
        let button = ui.small_button("Rename This Function");
        if button.on_hover_text(about).clicked() {
            let typed = std::mem::take(&mut self.renaming);
            let new = typed.trim().to_string();
            self.ask(path, name, Act::RenameFunction(new));
        }
    }

    fn list(
        &mut self,
        ui: &mut Ui,
        (own, path): (&AssetPath, &AssetPath),
        files: &[(AssetPath, Vec<String>)],
        shown: Option<&Function>,
    ) {
        if let Some((file, name)) = self.came_from.last().cloned() {
            if ui.button(format!("Back to {name}")).clicked() {
                self.came_from.pop();
                self.show_function(Some(file), &name);
            }
            ui.separator();
        }
        ui.strong("New function");
        let field = TextEdit::singleline(&mut self.naming)
            .hint_text("door_scare")
            .desired_width(f32::INFINITY);
        let field = ui.add(field);
        call(ui, &field, "Name of the new function");
        let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        let about = "Makes a function with its Start box, to be drawn with boxes and wires";
        if ui.button("Create").on_hover_text(about).clicked() || entered {
            let typed = std::mem::take(&mut self.naming);
            let name = match typed.trim() {
                "" => free_name(files),
                name => name.to_string(),
            };
            let shared = AssetPath::new(&format!("{GRAPH_FOLDER}{FOR_EVERY_LEVEL}"));
            let file = match shared {
                Ok(shared) if self.is_for_every_level => shared,
                _ => own.clone(),
            };
            self.ask(&file, "", Act::NewFunction(name));
        }
        let about = "Keeps the new function in graphs/, where every level can run it";
        ui.checkbox(&mut self.is_for_every_level, "For every level")
            .on_hover_text(about);
        ui.separator();
        let mut removes = false;
        ScrollArea::vertical()
            .id_salt("graph functions")
            .auto_shrink(false)
            .show(ui, |ui| {
                let warning = look::of(ui.ctx()).colors.warning;
                for (file, names) in files {
                    if file != own {
                        ui.weak(file.file_name());
                    }
                    for name in names {
                        let is_shown = file == path && self.function.as_ref() == Some(name);
                        let is_wrong = file == path && self.is_wrong(name);
                        let words = egui::RichText::new(name);
                        let words = if is_wrong {
                            words.color(warning)
                        } else {
                            words
                        };
                        if ui.selectable_label(is_shown, words).clicked() && !is_shown {
                            self.came_from.clear();
                            self.show_function(Some(file.clone()), name);
                        }
                    }
                }
                if files.iter().all(|(_, names)| names.is_empty()) {
                    ui.weak("No functions yet");
                }
                for reason in self.told_of_the_whole() {
                    ui.colored_label(warning, reason);
                }
                if self.function.is_some() {
                    ui.separator();
                    let about = "Removes the function that is shown, with all its boxes";
                    let button = ui.small_button("Remove This Function");
                    removes = button.on_hover_text(about).clicked();
                }
                if let (Some(shown), Some(name)) = (shown, self.function.clone()) {
                    self.list_of_names(ui, path, &name);
                    self.list_of_values(ui, path, &name, shown);
                }
            });
        if let (true, Some(name)) = (removes, self.function.clone()) {
            self.ask(path, &name, Act::RemoveFunction);
        }
    }

    fn fit(&mut self, ground: Rect, function: &Function, places: &Places) {
        let around = |id: &str, place: &Vec2| {
            let step = function.boxes.get(id).map(|one| &one.step);
            Rect::from_min_size(place.to_pos2(), graph_view::size_of(step))
        };
        let rects = places.iter().map(|(id, place)| around(id, place));
        let all = rects.fold(Rect::NOTHING, |all, one| all.union(one));
        if !all.is_finite() {
            return;
        }
        if places.len() == 1 {
            self.zoom = 1.0;
            self.pan = vec2(ROOM_AROUND, ground.height() * 0.3) - all.min.to_vec2();
            return;
        }
        let room = (ground.size() - Vec2::splat(2.0 * ROOM_AROUND)).max(Vec2::splat(1.0));
        let zoom = (room.x / all.width()).min(room.y / all.height());
        self.zoom = zoom.clamp(SMALLEST, 1.0);
        self.pan = ground.size() / 2.0 - all.center().to_vec2() * self.zoom;
    }

    fn bring_into_view(&mut self, ground: Rect, function: &Function, places: &Places) {
        let Some(id) = self.brings.take() else {
            return;
        };
        let Some(place) = places.get(&id) else {
            return;
        };
        let step = function.boxes.get(&id).map(|one| &one.step);
        let place = Rect::from_min_size(place.to_pos2(), graph_view::size_of(step));
        let lens = TSTransform::new(ground.min.to_vec2() + self.pan, self.zoom);
        if !ground.contains_rect(lens * place) {
            self.pan = ground.size() / 2.0 - place.center().to_vec2() * self.zoom;
        }
    }

    fn look_closer(&mut self, ui: &Ui, ground: Rect) {
        let over = ui.input(|input| input.pointer.hover_pos());
        let is_free = self.menu.is_none() && !Popup::is_any_open(ui.ctx());
        let Some(over) = over.filter(|at| is_free && is_over(ui, ground, *at)) else {
            return;
        };
        let (wheel, pinch) = ui.input(|input| (input.smooth_scroll_delta.y, input.zoom_delta()));
        let by = pinch * 2f32.powf(wheel / WHEEL_FOR_TWICE);
        if (by - 1.0).abs() < 1e-4 {
            return;
        }
        let held = (over - ground.min - self.pan) / self.zoom;
        self.zoom = (self.zoom * by).clamp(SMALLEST, LARGEST);
        self.pan = over - ground.min - held * self.zoom;
    }

    fn follow(&mut self, project: &OpenProject, sheet: &Sheet, functions: &[String]) {
        let stamp = Stamp {
            revision: project.revision(),
            file: sheet.path.clone(),
            function: sheet.name.to_string(),
        };
        if self.drawn.as_ref() == Some(&stamp) {
            return;
        }
        let is_the_same =
            |drawn: &Stamp| (&drawn.file, &drawn.function) == (&stamp.file, &stamp.function);
        if !self.drawn.as_ref().is_some_and(is_the_same) {
            self.drawing = Drawing::default();
            (self.moving, self.marquee, self.carry) = (None, None, None);
        }
        let boxes = boxes_of(project, sheet, |id| self.told(sheet.name, id).join("\n"));
        self.drawing.take(boxes, sheet.function);
        let known = |id: &String| id == START || sheet.function.boxes.contains_key(id);
        self.chosen.retain(known);
        let level = project.level().filter(|_| !is_shared(sheet.path.as_str()));
        self.cast = Cast {
            actors: graph_menu::actors(project.project().kinds(), level),
            functions: functions.to_vec(),
            signatures: graph_of(project.file())
                .map(|own| signatures(project, &own))
                .unwrap_or_default(),
        };
        self.drawn = Some(stamp);
    }

    fn ground(
        &mut self,
        ui: &mut Ui,
        project: &OpenProject,
        selection: &Selection,
        (path, graph, name): (&AssetPath, &GraphFile, &str),
        functions: &[String],
        stopping: &Stopping,
    ) {
        let ground = ui.max_rect();
        let Some(function) = graph.functions.get(name) else {
            return;
        };
        let places: Places = graph_edits::placed(graph, name)
            .into_iter()
            .map(|(id, [x, y])| (id, vec2(x as f32, y as f32)))
            .collect();
        let sheet = Sheet {
            path,
            graph,
            name,
            function,
            places: &places,
        };
        self.follow(project, &sheet, functions);
        let (pressed, at) =
            ui.input(|input| (input.pointer.any_pressed(), input.pointer.interact_pos()));
        if let (true, Some(at)) = (pressed, at) {
            self.has_keys = is_over(ui, ground, at);
        }
        if self.zoom <= 0.0 {
            self.zoom = 1.0;
            self.fits = true;
        }
        if std::mem::take(&mut self.fits) {
            self.fit(ground, function, &places);
        }
        self.bring_into_view(ground, function, &places);
        self.look_closer(ui, ground);
        self.lens = TSTransform::new(ground.min.to_vec2() + self.pan, self.zoom);
        let by = self.moving.unwrap_or_default();
        let chosen = &self.chosen;
        self.drawing.place(|id| {
            let place = places.get(id).copied().unwrap_or_default();
            if chosen.contains(id) {
                place + by
            } else {
                place
            }
        });
        let look = look::of(ui.ctx());
        let ids = || function.boxes.keys();
        let lit: BTreeSet<String> = ids().filter(|id| self.is_lit(name, id)).cloned().collect();
        let left: BTreeMap<String, String> = ids()
            .filter_map(|id| {
                let ticks = self.ticks_left(name, id)?;
                let seconds = ticks as f32 / TICKS_IN_A_SECOND;
                Some((id.clone(), format!("{seconds:.1} s left")))
            })
            .collect();
        if !lit.is_empty() || !left.is_empty() {
            ui.ctx().request_repaint();
        }
        let id = Id::unique(("graph", path.as_str(), name));
        ui.spacing_mut().item_spacing = Vec2::splat(BETWEEN);
        let mut viewer = Viewer {
            lens: self.lens,
            ground: self.lens.inverse() * ground,
            look: &look,
            chosen: &self.chosen,
            lit: &lit,
            left: &left,
            stopping,
            pen: Pen {
                form: &mut self.form,
                file: path,
                function: name,
                drawn: function,
                cast: &self.cast,
            },
            is_stopped: self.is_stopped,
            is_connected: false,
            spots: Rc::default(),
            rects: Vec::new(),
            scope: None,
            changed: None,
            deed: None,
        };
        let back = SnarlWidget::new()
            .id(id)
            .style(graph_view::style(&look))
            .show(&mut self.drawing.snarl, &mut viewer, ui);
        let Viewer {
            is_connected,
            spots,
            rects,
            scope,
            changed,
            deed,
            ..
        } = viewer;
        let spots = spots.take();
        if let Some((id, changed)) = changed {
            let act = match changed {
                Changed::Step(step) => Act::Put { id, step },
                Changed::Fed { entry, from } => Act::Feed { id, entry, from },
            };
            self.ask(path, name, act);
        }
        let pointer = ui.input(|input| input.pointer.latest_pos());
        let pointer = pointer.map(|at| self.lens.inverse() * at);
        let is_on_a_box = pointer.is_some_and(|at| {
            rects.iter().any(|(_, rect)| rect.contains(at))
                || spots.iter().any(|(_, rect)| rect.contains(at))
        });
        if let (true, Some(scope)) = (is_on_a_box, scope) {
            let layer = LayerId::new(ui.layer_id().order, id);
            graph_view::leave_the_pointer_to_the_box(ui, layer, scope, &self.drawing.snarl);
        }
        self.tell(ui, ground, &rects, &spots, stopping);
        self.touch_boxes(ui, id, &sheet);
        self.touch_ground(ui, id, &back, ground, &rects);
        self.touch_wires(ui, &sheet, ground, is_connected, &rects, &spots);
        self.keys(ui, &sheet, ground);
        match deed {
            Some((id, Deed::Mark)) => {
                self.marks = Some(Mark::of_a_box(path.as_str(), name, &id));
            }
            Some((id, deed)) => {
                if !self.chosen.contains(&id) {
                    self.chosen = BTreeSet::from([id]);
                }
                self.does(ui.ctx(), &sheet, deed);
            }
            None => {}
        }
        self.offer(ui, selection, &sheet);
    }

    fn tell(
        &self,
        ui: &Ui,
        ground: Rect,
        rects: &[(egui_snarl::NodeId, Rect)],
        spots: &[(End, Rect)],
        stopping: &Stopping,
    ) {
        let whole = Id::unique("graph ground name");
        named(&ui.interact(ground, whole, Sense::hover()), "Graph ground");
        if !ui.ctx().has_accesskit_node(whole) {
            return;
        }
        let snarl = &self.drawing.snarl;
        let tell = |place: Rect, key: (&str, &str), label: String| {
            let place = self.lens * place;
            if place.intersects(ground) {
                let id = Id::unique(("graph name", key));
                named(&ui.interact(place, id, Sense::hover()), &label);
            }
        };
        for (node, rect) in rects {
            if let Some(shown) = snarl.get_node(*node) {
                let id = shown.id.as_str();
                let mut label = format!("Box {}", shown.title);
                if stopping.marked.contains(id) {
                    label += ", marked";
                }
                if stopping.stands_at == Some(id) {
                    label += ", the game stands here";
                }
                tell(*rect, ("box", id), label);
            }
        }
        for (end, rect) in spots {
            let (node, exit) = match end {
                End::Entry(pin) => (pin.node, None),
                End::Exit(pin) => (pin.node, Some(self.drawing.key(*pin))),
            };
            let Some(shown) = snarl.get_node(node) else {
                continue;
            };
            let title = &shown.title;
            match exit {
                None => tell(
                    *rect,
                    ("entry", shown.id.as_str()),
                    format!("Entry of {title}"),
                ),
                Some(key) => {
                    let label = match key.split_once('.') {
                        Some((_, exit)) => format!("Exit {exit} of {title}"),
                        None => format!("Exit of {title}"),
                    };
                    tell(*rect, ("exit", key.as_str()), label);
                }
            }
        }
    }

    fn touch_boxes(&mut self, ui: &Ui, graph: Id, sheet: &Sheet) {
        let is_busy = ui.input(|input| {
            input.pointer.any_down() || input.pointer.any_released() || input.pointer.any_pressed()
        });
        if !is_busy {
            return;
        }
        let adds = adds(ui);
        let nodes: Vec<(String, egui_snarl::NodeId)> = self
            .drawing
            .nodes
            .iter()
            .map(|(id, node)| (id.clone(), *node))
            .collect();
        for (id, node) in nodes {
            let Some(around) = graph_view::frame_of(ui.ctx(), graph, node) else {
                continue;
            };
            let is_chosen = self.chosen.contains(&id);
            if around.clicked() {
                self.menu = None;
                if !adds {
                    self.chosen.clear();
                }
                if adds && is_chosen {
                    self.chosen.remove(&id);
                } else {
                    self.chosen.insert(id.clone());
                }
            }
            if around.double_clicked() && !self.go_into(sheet, &id) {
                self.goes_to = object_at(sheet, &id);
            }
            if around.drag_started_by(PointerButton::Primary) {
                if !is_chosen {
                    if !adds {
                        self.chosen.clear();
                    }
                    self.chosen.insert(id.clone());
                }
                self.moving = Some(Vec2::ZERO);
            }
            if around.dragged_by(PointerButton::Primary) && self.moving.is_some() {
                self.moving = around.total_drag_delta();
            }
            if around.dragged_by(PointerButton::Secondary)
                || around.dragged_by(PointerButton::Middle)
            {
                self.pan += around.drag_delta() * self.zoom;
            }
            if around.drag_stopped()
                && let Some(by) = self.moving.take()
            {
                let chosen = sheet.places.iter();
                let chosen = chosen.filter(|(id, _)| self.chosen.contains(*id));
                let places = chosen.map(|(id, was)| (id.clone(), snapped(*was + by)));
                let act = Act::Move(places.collect());
                self.ask(sheet.path, sheet.name, act);
            }
        }
    }

    fn touch_ground(
        &mut self,
        ui: &Ui,
        graph: Id,
        back: &egui::Response,
        ground: Rect,
        rects: &[(egui_snarl::NodeId, Rect)],
    ) {
        if back.dragged_by(PointerButton::Secondary) || back.dragged_by(PointerButton::Middle) {
            self.pan += back.drag_delta() * self.zoom;
            ui.ctx().request_repaint();
        }
        let shifted = graph_view::drag_with_shift(ui.ctx(), graph);
        let both = [Some(back), shifted.as_ref()];
        let both = || both.iter().copied().flatten();
        let (pointer, origin) =
            ui.input(|input| (input.pointer.interact_pos(), input.pointer.press_origin()));
        if both().any(|it| it.drag_started_by(PointerButton::Primary))
            && let Some(at) = origin.or(pointer)
        {
            self.marquee = Some((at, at));
            self.menu = None;
        }
        if let (Some((_, to)), Some(at)) = (&mut self.marquee, pointer) {
            *to = at;
        }
        if both().any(egui::Response::drag_stopped)
            && let Some((from, to)) = self.marquee.take()
        {
            let around = self.lens.inverse() * Rect::from_two_pos(from, to);
            if !adds(ui) {
                self.chosen.clear();
            }
            let inside = rects.iter().filter(|(_, rect)| around.intersects(*rect));
            let inside = inside.map(|(node, _)| self.drawing.id(*node).to_string());
            self.chosen.extend(inside);
        }
        if back.clicked() {
            self.chosen.clear();
            self.menu = None;
        }
        if back.secondary_clicked()
            && let Some(at) = pointer
        {
            self.open_menu(at, None, Vec::new());
        }
        if let Some((from, to)) = self.marquee {
            let accent = look::of(ui.ctx()).colors.accent;
            let layer = LayerId::new(ui.layer_id().order, graph);
            let back = self.lens.inverse();
            let painter = ui.ctx().layer_painter(layer).with_clip_rect(back * ground);
            let around = back * Rect::from_two_pos(from, to);
            painter.rect_filled(around, 0.0, accent.gamma_multiply(0.15));
            let stroke = Stroke::new(1.0 / self.zoom, accent);
            painter.rect_stroke(around, 0.0, stroke, StrokeKind::Inside);
        }
    }

    fn open_menu(&mut self, at: Pos2, carry: Option<Carry>, changes: Wires) {
        let place = (self.lens.inverse() * at).to_vec2();
        let place = match &carry {
            Some(Carry::Into(_)) => place - vec2(graph_view::WIDE, ENTRY),
            _ => place - vec2(0.0, ENTRY),
        };
        self.menu = Some(Menu {
            at,
            place: snapped(place),
            carry,
            changes,
            query: String::new(),
            fresh: true,
        });
    }

    fn picked_up(&self, sheet: &Sheet, end: End, moves: bool) -> Option<Carry> {
        let from_an_exit = |key: String| Some(Carry::From(vec![key]));
        match end {
            End::Exit(pin) if moves => {
                let key = self.drawing.key(pin);
                sheet.function.wires.get(&key).cloned().map(Carry::Into)
            }
            End::Exit(pin) => from_an_exit(self.drawing.key(pin)),
            End::Entry(pin) if moves => {
                let id = self.drawing.id(pin.node);
                let keys = self.drawing.keys_into(id, sheet.function);
                (!keys.is_empty()).then_some(Carry::From(keys))
            }
            End::Entry(pin) => Some(Carry::Into(self.drawing.id(pin.node).to_string())),
        }
    }

    fn touch_wires(
        &mut self,
        ui: &Ui,
        sheet: &Sheet,
        ground: Rect,
        is_connected: bool,
        rects: &[(egui_snarl::NodeId, Rect)],
        spots: &[(End, Rect)],
    ) {
        let input = ui.input(|input| {
            let pointer = &input.pointer;
            let primary = PointerButton::Primary;
            (
                pointer.button_pressed(primary),
                pointer.any_released(),
                pointer.any_down(),
                pointer.button_down(PointerButton::Secondary) || input.key_pressed(Key::Escape),
                pointer.interact_pos(),
                pointer.press_origin(),
                input.modifiers.command,
            )
        });
        let (pressed, released, is_down, stops, at, origin, moves) = input;
        let back = self.lens.inverse();
        if let (true, Some(at)) = (pressed && !Popup::is_any_open(ui.ctx()), at)
            && is_over(ui, ground, at)
        {
            let spot = spots.iter().rfind(|(_, rect)| rect.contains(back * at));
            self.carry = spot.and_then(|(end, _)| self.picked_up(sheet, *end, moves));
            self.carried_from = Some(at).filter(|_| self.carry.is_some());
        }
        if stops && self.carry.take().is_some() {
            self.is_stopped = true;
        }
        if stops {
            (self.marquee, self.moving) = (None, None);
        }
        if self.is_stopped {
            if !is_down {
                self.is_stopped = false;
                self.drawn = None;
                ui.ctx().request_repaint();
            }
            return;
        }
        if !released || is_down {
            return;
        }
        let mut changes = self.drawing.rewired(sheet.function);
        let from = self.carried_from.take().or(origin);
        let carry = self.carry.take().filter(|_| !is_connected);
        if let (Some(carry), Some(at), Some(from)) = (carry, at, from)
            && from.distance(at) > ui.ctx().options(|it| it.input_options.max_click_dist)
        {
            let over = rects.iter().rfind(|(_, rect)| rect.contains(back * at));
            let over = over.map(|(node, _)| self.drawing.id(*node).to_string());
            match (over, carry) {
                (Some(over), Carry::From(keys)) => {
                    let is_other = |key: &String| graph_edits::source(key) != over;
                    if over != START {
                        let keys = keys.into_iter().filter(is_other);
                        changes.extend(keys.map(|key| (key, Some(over.clone()))));
                    }
                }
                (Some(over), Carry::Into(to)) if over != to => {
                    let step = sheet.function.boxes.get(&over).map(|one| &one.step);
                    let keys = graph_edits::exits(step).into_iter();
                    let keys: Vec<String> =
                        keys.map(|exit| graph_edits::key(&over, exit)).collect();
                    let is_free = |key: &&String| !sheet.function.wires.contains_key(*key);
                    let key = keys.iter().find(is_free).or(keys.first());
                    changes.extend(key.map(|key| (key.clone(), Some(to))));
                }
                (Some(_), Carry::Into(_)) => {}
                (None, carry) if is_over(ui, ground, at) => {
                    let changes = std::mem::take(&mut changes);
                    self.open_menu(at, Some(carry), changes.into_iter().collect());
                }
                (None, _) => {}
            }
        }
        if !changes.is_empty() {
            let changes = changes.into_iter().collect();
            self.ask(sheet.path, sheet.name, Act::Rewire(changes));
            self.drawn = None;
        }
    }

    fn does(&mut self, context: &Context, sheet: &Sheet, deed: Deed) {
        let boxes: BTreeSet<String> = self
            .chosen
            .iter()
            .filter(|id| *id != START)
            .cloned()
            .collect();
        if boxes.is_empty() {
            return;
        }
        let text = graph_edits::copy(sheet.graph, sheet.name, &boxes);
        if let (Deed::Copy | Deed::Cut, Some(text)) = (deed, &text) {
            context.copy_text(text.clone());
            self.copied = Some(text.clone());
        }
        match (deed, text) {
            (Deed::Cut | Deed::Delete, _) => {
                let act = Act::Delete(boxes.into_iter().collect());
                self.ask(sheet.path, sheet.name, act);
            }
            (Deed::Double, Some(text)) => {
                let chosen = boxes.iter().filter_map(|id| sheet.places.get(id));
                let corner = chosen.fold(Vec2::splat(f32::MAX), |least, one| least.min(*one));
                let at = snapped(corner + Vec2::splat(COPY_APART as f32));
                self.ask(sheet.path, sheet.name, Act::Paste { text, at });
            }
            (Deed::MakeAFunction, _) => {
                let act = Act::MakeFunction(boxes.into_iter().collect());
                self.ask(sheet.path, sheet.name, act);
            }
            (Deed::OpenTheFunction, _) => {
                if let Some(id) = boxes.first() {
                    self.go_into(sheet, id);
                }
            }
            (Deed::ShowTheObject, _) => {
                self.goes_to = boxes.first().and_then(|id| object_at(sheet, id));
            }
            _ => {}
        }
    }

    fn keys(&mut self, ui: &Ui, sheet: &Sheet, ground: Rect) {
        if !self.has_keys || self.menu.is_some() || ui.ctx().text_edit_focused() {
            return;
        }
        let pressed =
            |held: Modifiers, key: Key| ui.input_mut(|input| input.consume_key(held, key));
        let mut deeds = Vec::new();
        for (held, key, deed) in [
            (Modifiers::NONE, Key::Delete, Deed::Delete),
            (Modifiers::NONE, Key::Backspace, Deed::Delete),
            (Modifiers::COMMAND, Key::D, Deed::Double),
            (Modifiers::COMMAND, Key::C, Deed::Copy),
            (Modifiers::COMMAND, Key::X, Deed::Cut),
        ] {
            if pressed(held, key) {
                deeds.push(deed);
            }
        }
        if pressed(Modifiers::COMMAND, Key::A) {
            self.chosen = sheet.places.keys().cloned().collect();
        }
        if pressed(Modifiers::NONE, Key::Home) {
            self.fits = true;
            ui.ctx().request_repaint();
        }
        let mut pasted = None;
        ui.input(|input| {
            for event in &input.events {
                match event {
                    Event::Copy => deeds.push(Deed::Copy),
                    Event::Cut => deeds.push(Deed::Cut),
                    Event::Paste(text) => pasted = Some(text.clone()),
                    _ => {}
                }
            }
        });
        for deed in deeds {
            self.does(ui.ctx(), sheet, deed);
        }
        if let Some(text) = pasted {
            let over = ui.input(|input| input.pointer.hover_pos());
            let at = over
                .filter(|at| ground.contains(*at))
                .unwrap_or(ground.center());
            let at = snapped((self.lens.inverse() * at).to_vec2());
            self.ask(sheet.path, sheet.name, Act::Paste { text, at });
        }
    }

    fn offer(&mut self, ui: &Ui, selection: &Selection, sheet: &Sheet) {
        let Some(mut menu) = self.menu.take() else {
            return;
        };
        let first = selection.main().and_then(|target| match target {
            Target::Object(id) => Some(id.as_str()),
            _ => None,
        });
        let others = self.cast.functions.iter();
        let others: Vec<String> = others.filter(|it| *it != sheet.name).cloned().collect();
        let mut offers = graph_menu::offers(&self.cast.actors, first, &others);
        for offer in &mut offers {
            if let Step::Run(run) = &mut offer.step {
                self.cast.fill(run);
            }
        }
        offers.extend(graph_menu::about_values(sheet.function.gives));
        let (mut picked, mut pastes) = (None, false);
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
                    if menu.carry.is_none() {
                        pastes = ui.button("Paste Boxes").clicked();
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
                            if found.len() > MOST_OFFERED {
                                ui.weak("There are more. Type a word to find them");
                            }
                        });
                });
            });
        let escaped = ui.input(|input| input.key_pressed(Key::Escape));
        let closes = escaped || (!menu.fresh && area.response.clicked_elsewhere());
        menu.fresh = false;
        let at = menu.place;
        if let Some(step) = picked {
            let mut changes = menu.changes;
            let (from, to) = match menu.carry {
                Some(Carry::From(keys)) => (keys, None),
                Some(Carry::Into(id)) => (Vec::new(), Some(id)),
                None => (Vec::new(), None),
            };
            changes.retain(|(key, _)| !from.contains(key));
            if !changes.is_empty() {
                self.ask(sheet.path, sheet.name, Act::Rewire(changes));
            }
            let act = Act::Add { step, at, from, to };
            self.ask(sheet.path, sheet.name, act);
        } else if pastes {
            match self.copied.clone() {
                Some(text) => self.ask(sheet.path, sheet.name, Act::Paste { text, at }),
                None => ui.ctx().send_viewport_cmd(ViewportCommand::RequestPaste),
            }
        } else if closes {
            self.drawn = None;
        } else {
            self.menu = Some(menu);
        }
    }
}

fn box_in<'a>(mark: &'a Mark, file: &AssetPath, name: &str) -> Option<&'a str> {
    match &mark.spot {
        Spot::Box { function, id } if function == name && mark.file == file.as_str() => Some(id),
        _ => None,
    }
}

fn is_over(ui: &Ui, ground: Rect, at: Pos2) -> bool {
    let top = ui.ctx().layer_id_at(at);
    ground.contains(at) && top.is_none_or(|top| top == ui.layer_id())
}

fn adds(ui: &Ui) -> bool {
    let held = ui.input(|input| {
        let of_the_button = input.events.iter().rev().find_map(|event| match event {
            Event::PointerButton { modifiers, .. } => Some(*modifiers),
            _ => None,
        });
        of_the_button.unwrap_or(input.modifiers)
    });
    held.shift || held.command
}

fn object_at(sheet: &Sheet, id: &str) -> Option<Target> {
    let step = &sheet.function.boxes.get(id)?.step;
    let object = graph_menu::object_of(step).filter(|id| graph_menu::is_an_object(id))?;
    ObjectId::new(object).ok().map(Target::Object)
}
