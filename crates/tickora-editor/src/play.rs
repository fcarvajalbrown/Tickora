use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use egui::viewport::CursorGrab;
use egui::{
    Color32, Context, CursorIcon, Event, EventFilter, Id, Key, Mesh, Modifiers, MouseWheelUnit,
    PointerButton, Pos2, Rect, Response, Role, Sense, Shape, Ui, Vec2, ViewportCommand, WidgetInfo,
};
use tickora_app::{
    Action, BoxesRun, ButtonInput, Controllers, KeyCode, KeyInput, MouseButton, MouseScrollDelta,
    Options, PadEvent,
};
use tickora_assets::AssetSet;
use tickora_assets::set::MESH_ENDINGS;
use tickora_audio::import::ENDINGS as SOUND_ENDINGS;
use tickora_core::debugging::{Mark, Order, Values, Watched};
use tickora_core::path::AssetPath;
use tickora_level::minds;
use tickora_objects::{Waits, Watcher, taken_while_playing, waiting};
use tickora_project::graph::GraphFile;
use tickora_project::project::LEVEL_FOLDER;
use tickora_project::{Level, Value, level_name, script_of};
use tickora_render::{Lines, PerspectiveCamera};
use tickora_script::rows::Script;

use crate::canvas::{Canvas, Graphics};
use crate::carried::Thing;
use crate::fields::Target;
use crate::game::{Guest, LinkedGame, guarded};
use crate::keys;
use crate::minds::draw_words;
use crate::open::OpenProject;
use crate::view::{NAME, WHOLE_PICTURE, whole_pixels};

pub const KEPT_IN: &str = "work/editor/play";
pub const SESSION: &str = "session.tkil";
pub const MOST_KEPT: usize = 20;
pub const CHANGED: &str = "changed";
const IGNORE_FILE: &str = ".gitignore";
const IGNORE_ALL: &str = "*\n";
const NOT_FOR_EGUI: EventFilter = EventFilter {
    tab: true,
    horizontal_arrows: true,
    vertical_arrows: true,
    escape: true,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum End {
    Stopped,
    Broken(String),
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Devices {
    pub sound: bool,
    pub controllers: bool,
}

pub struct Play {
    guest: Option<Box<dyn Guest>>,
    graphics: Option<Graphics>,
    canvas: Option<Canvas>,
    file: AssetPath,
    folder: PathBuf,
    seed: u64,
    ticks: u64,
    before: f64,
    focused: bool,
    attached: bool,
    held_from: Option<Pos2>,
    down: BTreeSet<KeyCode>,
    buttons: Vec<MouseButton>,
    controllers: Option<Controllers>,
    heard: Vec<(usize, PadEvent)>,
    place: Option<Rect>,
    end: Option<End>,
    start: String,
    in_game: Option<InGame>,
    follows: Result<(), String>,
    takes_files: bool,
    worn: Arc<AssetSet>,
    pictures_sent: u32,
    count_later: BTreeSet<AssetPath>,
    watcher: Option<Watcher>,
    draws: Option<Draws>,
    camera: Option<PerspectiveCamera>,
    watched: Watched,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Draws {
    All,
    Only(String),
}

struct InGame {
    revision: u64,
    level: Level,
    script: Option<String>,
    items: BTreeSet<AssetPath>,
    graphs: Vec<String>,
    waits: Vec<Waits>,
}

pub(crate) fn seed_from_the_clock() -> u64 {
    since_1970().as_nanos() as u64
}

fn since_1970() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn mouse_button(button: PointerButton) -> MouseButton {
    match button {
        PointerButton::Primary => MouseButton::Left,
        PointerButton::Secondary => MouseButton::Right,
        PointerButton::Middle => MouseButton::Middle,
        PointerButton::Extra1 => MouseButton::Back,
        PointerButton::Extra2 => MouseButton::Forward,
    }
}

fn wheel_turn(unit: MouseWheelUnit, by: Vec2, pixels_per_point: f32) -> MouseScrollDelta {
    match unit {
        MouseWheelUnit::Line | MouseWheelUnit::Page => MouseScrollDelta::LineDelta(by.x, by.y),
        MouseWheelUnit::Point => {
            let [x, y] = [by.x, by.y].map(|part| f64::from(part * pixels_per_point));
            MouseScrollDelta::PixelDelta((x, y).into())
        }
    }
}

fn new_folder(root: &Path) -> Result<PathBuf, String> {
    let all = root.join(KEPT_IN);
    let failed = |error: std::io::Error| format!("{KEPT_IN} cannot be written: {error}");
    std::fs::create_dir_all(&all).map_err(failed)?;
    std::fs::write(all.join(IGNORE_FILE), IGNORE_ALL).map_err(failed)?;
    let numbered = |entry: std::fs::DirEntry| entry.file_name().to_str()?.parse::<u64>().ok();
    let entries = std::fs::read_dir(&all).map_err(failed)?;
    let mut numbers: BTreeSet<u64> = entries.flatten().filter_map(numbered).collect();
    while numbers.len() >= MOST_KEPT
        && let Some(oldest) = numbers.pop_first()
    {
        let _ = std::fs::remove_dir_all(all.join(oldest.to_string()));
    }
    let after_the_last = numbers.last().map_or(0, |last| last + 1);
    let mut number = since_1970().as_secs().max(after_the_last);
    loop {
        let folder = all.join(number.to_string());
        match std::fs::create_dir(&folder) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
            made => return made.map(|()| folder).map_err(failed),
        }
    }
}

pub(crate) struct Handover {
    pub file: AssetPath,
    pub start: String,
    pub folder: PathBuf,
}

impl Handover {
    pub fn write(project: &OpenProject, file: &AssetPath) -> Result<Handover, String> {
        let file = file.clone();
        let start = level_name(&file)
            .ok_or_else(|| format!("{file} is not in {LEVEL_FOLDER}, where a game looks"))?
            .to_string();
        let folder = new_folder(project.folder().root())?;
        project.folder().write_copy(project.project(), &folder)?;
        Ok(Handover {
            file,
            start,
            folder,
        })
    }
}

fn script_text(project: &OpenProject, level: &AssetPath) -> Option<String> {
    let script = project.project().script(&script_of(level)?)?;
    Some(script.to_string())
}

fn graph_texts(project: &OpenProject) -> Vec<String> {
    let graphs = project.project().graphs();
    graphs
        .map(|(file, text)| match GraphFile::read(text) {
            Ok((graph, _)) => format!("{file}\n{}", graph.written_without_places()),
            Err(_) => format!("{file}\n{text}"),
        })
        .collect()
}

fn check_script(level: &AssetPath, text: Option<&String>) -> Result<(), String> {
    let (Some(file), Some(text)) = (script_of(level), text) else {
        return Ok(());
    };
    let read = Script::read(file.as_str(), text);
    read.map(drop).map_err(|mistake| {
        let line = mistake.line.map(|line| format!(" line {line}"));
        let line = line.unwrap_or_default();
        format!("{file}{line}: {}", mistake.reason)
    })
}

fn item_files(project: &OpenProject) -> BTreeSet<AssetPath> {
    let files = project.project().texts().map(|(file, _)| file);
    let items = files.filter(|file| Thing::Item.name(file).is_some());
    items.cloned().collect()
}

impl InGame {
    fn check_items(&self, project: &OpenProject, script: Option<&String>) -> Result<(), String> {
        if script == self.script.as_ref() {
            return Ok(());
        }
        let now = item_files(project);
        match self.items.difference(&now).next() {
            None => Ok(()),
            Some(gone) => Err(format!(
                "{gone} was renamed or deleted, and the script changed with it. The next Play has both"
            )),
        }
    }
}

impl Draws {
    fn only(&self) -> Option<&str> {
        match self {
            Draws::All => None,
            Draws::Only(creature) => Some(creature),
        }
    }
}

impl Play {
    pub(crate) fn follow(&mut self, project: &OpenProject) -> Option<String> {
        let kinds = project.project().kinds();
        let wanted = project.project().level(&self.file)?;
        let in_game = self.in_game.as_ref()?;
        if in_game.revision == project.revision() {
            return None;
        }
        let script = script_text(project, &self.file);
        let graphs = graph_texts(project);
        let (level, waits) = taken_while_playing(&in_game.level, wanted, kinds);
        let is_same =
            level == in_game.level && script == in_game.script && graphs == in_game.graphs;
        let told = if is_same {
            Ok(())
        } else {
            check_script(&self.file, script.as_ref())
                .and_then(|()| in_game.check_items(project, script.as_ref()))
                .and_then(|()| self.hand_over(project))
        };
        let in_game = self.in_game.as_mut()?;
        in_game.revision = project.revision();
        match &told {
            Ok(()) => {
                (in_game.level, in_game.script, in_game.waits) = (level, script, waits);
                in_game.graphs = graphs;
            }
            Err(_) => in_game.waits = waiting(&in_game.level, wanted, kinds),
        }
        let is_news = !is_same && self.follows != told;
        self.follows = told;
        let reason = self.follows.as_ref().err().filter(|_| is_news)?;
        Some(format!("The game goes on as it was. {reason}"))
    }

    pub(crate) fn wear(&mut self, project: &OpenProject) {
        let set = project.assets().set();
        if Arc::ptr_eq(set, &self.worn) {
            return;
        }
        self.worn = set.clone();
        let folder = project.asset_folder();
        self.with(|guest| guest.wear(&folder, set));
    }

    pub(crate) fn takes_files(&self) -> bool {
        self.takes_files
    }

    pub(crate) fn count_later(&mut self, files: &[AssetPath]) -> bool {
        let files: Vec<AssetPath> = files
            .iter()
            .filter(|file| file.has_ending(&MESH_ENDINGS) || file.has_ending(&SOUND_ENDINGS))
            .cloned()
            .collect();
        let is_news = !files.is_empty();
        self.count_later.extend(files);
        is_news
    }

    pub(crate) fn counts_later(&self, target: &Target) -> Vec<&AssetPath> {
        let (Target::Object(id), Some(in_game)) = (target, &self.in_game) else {
            return Vec::new();
        };
        let Some(object) = in_game.level.object(id) else {
            return Vec::new();
        };
        let settings = object.settings();
        let files = settings.written().filter_map(|(_, value)| match value {
            Value::Text(text) => AssetPath::new(text).ok(),
            _ => None,
        });
        files
            .filter_map(|file| self.count_later.get(&file))
            .collect()
    }

    fn hand_over(&mut self, project: &OpenProject) -> Result<(), String> {
        let folder = self.folder.join(CHANGED);
        project.folder().write_copy(project.project(), &folder)?;
        let start = self.start.clone();
        let taken = self.with(|guest| guest.change(&folder, &start));
        taken.unwrap_or(Ok(()))
    }

    pub(crate) fn refuses(&self) -> Option<&str> {
        self.follows.as_ref().err().map(String::as_str)
    }

    pub(crate) fn waits(&self, target: &Target) -> Option<&Waits> {
        let mut waits = self.in_game.as_ref()?.waits.iter();
        let id = match target {
            Target::World => None,
            Target::Material(_) | Target::Carried(_) => return None,
            Target::Object(id) => Some(id),
        };
        waits.find(|it| it.object.as_ref() == id)
    }

    pub(crate) fn begin(
        game: &LinkedGame,
        project: &OpenProject,
        graphics: Option<Graphics>,
        seed: u64,
        devices: Devices,
    ) -> Result<Play, String> {
        let Handover {
            file,
            start,
            folder,
        } = Handover::write(project, project.file())?;
        let takes_files = game.wear(&project.asset_folder(), project.assets().set());
        let options = Options {
            seed: Some(seed),
            start: Some(start.clone()),
            project: Some(folder.clone()),
            data: Some(folder.clone()),
            ..Options::default()
        };
        let mut guest = game.begin(seed, &options)?;
        guest.record_to(folder.join(SESSION));
        let watched = Watched::default();
        guest.be_watched(watched.clone());
        if devices.sound {
            guarded(|| guest.open_sound())?;
        }
        Ok(Play {
            guest: Some(guest),
            graphics,
            canvas: None,
            file,
            folder,
            seed,
            ticks: 0,
            before: f64::NAN,
            focused: false,
            attached: false,
            held_from: None,
            down: BTreeSet::new(),
            buttons: Vec::new(),
            controllers: devices.controllers.then(Controllers::open),
            heard: Vec::new(),
            place: None,
            end: None,
            start,
            in_game: project.level().map(|level| InGame {
                revision: project.revision(),
                level: level.clone(),
                script: script_text(project, project.file()),
                items: item_files(project),
                graphs: graph_texts(project),
                waits: Vec::new(),
            }),
            follows: Ok(()),
            takes_files,
            worn: project.assets().set().clone(),
            pictures_sent: 0,
            count_later: BTreeSet::new(),
            watcher: None,
            draws: None,
            camera: None,
            watched,
        })
    }

    pub fn file(&self) -> &AssetPath {
        &self.file
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    pub fn has_the_keyboard(&self) -> bool {
        self.attached
    }

    pub fn has_the_mouse(&self) -> bool {
        self.held_from.is_some()
    }

    pub fn pictures_sent(&self) -> u32 {
        self.pictures_sent
    }

    pub fn place(&self) -> Option<Rect> {
        self.place
    }

    pub(crate) fn boxes_run(&mut self) -> Option<BoxesRun> {
        self.with(|guest| guest.boxes_run())
    }

    pub fn watched(&self) -> &Watched {
        &self.watched
    }

    pub fn stands(&self) -> bool {
        self.watched.borrow().stands()
    }

    pub fn stands_at(&self) -> Option<Mark> {
        let debugger = self.watched.borrow();
        debugger.now().map(|now| now.mark.clone())
    }

    pub fn follow_order(&mut self, order: Order) {
        self.watched.borrow_mut().follow(order);
    }

    pub fn values(&mut self, object: Option<&str>) -> Option<Values> {
        self.with(|guest| guest.values(object)).flatten()
    }

    pub fn say(&mut self, order: &str) -> Result<(), String> {
        let said = self.with(|guest| guest.order(order));
        said.unwrap_or(Err("the game has ended".to_string()))
    }

    pub(crate) fn take_answer(&mut self) -> Option<Result<String, String>> {
        self.with(|guest| guest.take_answer()).flatten()
    }

    pub fn watcher(&self) -> Option<&Watcher> {
        self.watcher.as_ref()
    }

    pub(crate) fn watch(&mut self, wanted: bool, draws: Option<Draws>) {
        self.draws = draws;
        if !wanted {
            self.watcher = None;
        } else if self.watcher.is_none() {
            self.watcher = Some(Watcher::default());
        }
    }

    fn play_on(&mut self, context: &Context, elapsed: Duration) {
        let mut watcher = self.watcher.take();
        self.does(context, |guest| match &mut watcher {
            Some(watcher) => guest.frame_watched(elapsed, watcher),
            None => guest.frame(elapsed),
        });
        if let Some(watcher) = &mut watcher {
            watcher.minds = self.with(|guest| guest.minds()).flatten();
        }
        self.watcher = watcher;
    }

    fn lines(&self) -> Vec<Lines> {
        match (&self.watcher, &self.draws) {
            (Some(watcher), Some(draws)) => minds::lines(watcher, draws.only()),
            _ => Vec::new(),
        }
    }

    pub(crate) fn take_end(&mut self) -> Option<End> {
        self.end.take()
    }

    fn with<T>(&mut self, act: impl FnOnce(&mut dyn Guest) -> T) -> Option<T> {
        let guest = self.guest.as_mut()?;
        match guarded(|| act(guest.as_mut())) {
            Ok(done) => Some(done),
            Err(reason) => {
                self.end = Some(End::Broken(reason));
                self.drop_guest();
                None
            }
        }
    }

    fn drop_guest(&mut self) {
        if let Some(guest) = self.guest.take() {
            let _ = guarded(|| drop(guest));
        }
    }

    pub(crate) fn stop(mut self, context: &Context) -> Play {
        self.give_back(context);
        self.drop_guest();
        self
    }

    pub(crate) fn step(&mut self, context: &Context, is_behind_a_question: bool) {
        let (events, now, focused) =
            context.input(|input| (input.events.clone(), input.time, input.focused));
        let focused = focused && !is_behind_a_question;
        if focused != self.focused {
            self.focused = focused;
            if !focused {
                self.down.clear();
                self.buttons.clear();
                self.attached = false;
            }
            self.does(context, |guest| guest.focus(focused));
        }
        let given = events.len();
        let mut left = Vec::with_capacity(given);
        for event in events {
            if !self.takes(context, &event) {
                left.push(event);
            }
        }
        if left.len() != given {
            context.input_mut(|input| input.events = left);
        }
        let polled = self.controllers.as_mut().map(Controllers::poll);
        let heard = std::mem::take(&mut self.heard).into_iter();
        for (id, event) in heard.chain(polled.unwrap_or_default()) {
            self.does(context, |guest| guest.pad(id, event));
        }
        let elapsed = Duration::try_from_secs_f64(now - self.before).unwrap_or_default();
        self.before = now;
        if !is_behind_a_question {
            self.play_on(context, elapsed);
        }
        self.ticks = self.with(|guest| guest.ticks()).unwrap_or(self.ticks);
        if self.has_the_mouse() {
            context.set_cursor_icon(CursorIcon::None);
        }
        if self.guest.is_none() {
            self.give_back(context);
        }
    }

    fn does(&mut self, context: &Context, act: impl FnOnce(&mut dyn Guest) -> Action) {
        match self.with(act) {
            Some(Action::TakeMouse) if self.attached => self.take_mouse(context),
            Some(Action::ReleaseMouse) => self.give_back(context),
            Some(Action::Quit) => self.end = Some(End::Stopped),
            Some(Action::Stay | Action::TakeMouse) | None => {}
        }
    }

    fn takes(&mut self, context: &Context, event: &Event) -> bool {
        if !self.attached {
            return false;
        }
        match event {
            Event::Key {
                key,
                physical_key,
                pressed,
                repeat,
                modifiers,
            } => {
                let shift = modifiers.matches_exact(Modifiers::SHIFT);
                match key {
                    Key::F1 if shift && *pressed => self.detach(context),
                    Key::Escape if *pressed && modifiers.is_none() => {
                        self.end = Some(End::Stopped);
                    }
                    Key::Escape => {}
                    _ => {
                        if let Some(code) = keys::code(physical_key.unwrap_or(*key)) {
                            self.press(context, code, *pressed, *repeat);
                        }
                    }
                }
                true
            }
            Event::Text(text) => {
                self.with(|guest| guest.text(text));
                true
            }
            Event::Ime(_) | Event::Copy | Event::Cut | Event::Paste(_) => true,
            Event::MouseMoved(by) if self.has_the_mouse() => {
                self.with(|guest| guest.mouse(by.x.into(), by.y.into()));
                true
            }
            Event::PointerButton {
                button, pressed, ..
            } => {
                let is_for_the_game = self.has_the_mouse();
                if is_for_the_game || !*pressed {
                    self.press_button(context, mouse_button(*button), *pressed);
                }
                is_for_the_game
            }
            Event::MouseWheel { unit, delta, .. } => {
                let at = context.input(|input| input.pointer.latest_pos());
                let is_over = self
                    .place
                    .zip(at)
                    .is_some_and(|(place, at)| place.contains(at));
                let is_for_the_game = self.has_the_mouse() || is_over;
                if is_for_the_game {
                    let turn = wheel_turn(*unit, *delta, context.pixels_per_point());
                    self.with(|guest| guest.wheel(turn));
                }
                is_for_the_game
            }
            Event::PointerMoved(at) => {
                self.point(*at);
                false
            }
            _ => false,
        }
    }

    fn press(&mut self, context: &Context, code: KeyCode, pressed: bool, repeat: bool) {
        if pressed {
            self.down.insert(code);
        } else {
            self.down.remove(&code);
        }
        let input = KeyInput {
            code,
            pressed,
            repeat,
            synthetic: false,
        };
        self.does(context, |guest| guest.key(input));
    }

    fn press_button(&mut self, context: &Context, button: MouseButton, pressed: bool) {
        self.buttons.retain(|down| *down != button);
        if pressed {
            self.buttons.push(button);
        }
        self.does(context, |guest| {
            guest.button(ButtonInput { button, pressed })
        });
    }

    pub(crate) fn hear_controller(&mut self, id: usize, event: PadEvent) {
        self.heard.push((id, event));
    }

    fn point(&mut self, at: Pos2) {
        let (Some(place), Some(canvas)) = (self.place, &self.canvas) else {
            return;
        };
        let (width, height) = canvas.size();
        let part = (at - place.min) / place.size();
        let x = f64::from(part.x) * f64::from(width);
        let y = f64::from(part.y) * f64::from(height);
        self.with(|guest| guest.pointer(x, y));
    }

    fn take_mouse(&mut self, context: &Context) {
        let from = context.input(|input| input.pointer.latest_pos());
        self.held_from = from.or(self.place.map(|place| place.center()));
        if self.held_from.is_none() {
            return;
        }
        for grab in [CursorGrab::Confined, CursorGrab::Locked] {
            context.send_viewport_cmd(ViewportCommand::CursorGrab(grab));
        }
        self.with(|guest| guest.hold_mouse(true));
    }

    fn give_back(&mut self, context: &Context) {
        if let Some(from) = self.held_from.take() {
            context.send_viewport_cmd(ViewportCommand::CursorGrab(CursorGrab::None));
            context.send_viewport_cmd(ViewportCommand::CursorPosition(from));
        }
    }

    pub(crate) fn detach(&mut self, context: &Context) {
        if !std::mem::take(&mut self.attached) {
            return;
        }
        for code in std::mem::take(&mut self.down) {
            self.press(context, code, false, false);
        }
        for button in std::mem::take(&mut self.buttons) {
            self.press_button(context, button, false);
        }
        self.with(|guest| guest.hold_mouse(false));
        self.give_back(context);
    }

    pub(crate) fn begin_frame(&mut self) {
        self.place = None;
    }

    pub(crate) fn end_frame(&mut self, context: &Context) {
        if self.place.is_none() {
            self.detach(context);
        }
    }

    pub(crate) fn show(&mut self, ui: &mut Ui) {
        let context = ui.ctx().clone();
        let scale = ui.pixels_per_point();
        let place = whole_pixels(ui.max_rect().intersect(ui.clip_rect()), scale);
        if !place.is_positive() {
            return;
        }
        self.place = Some(place);
        let response = ui.interact(place, Id::unique(NAME), Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, NAME));
        self.watch_the_mouse(&context, &response);
        if self.attached {
            context.memory_mut(|memory| memory.set_focus_lock_filter(response.id, NOT_FOR_EGUI));
        }
        let pixels = (place.size() * scale).round();
        match self.draw((pixels.x as u32, pixels.y as u32)) {
            Ok(()) => {}
            Err(reason) => {
                self.end = Some(End::Broken(reason));
                return;
            }
        }
        if let (Some(canvas), Some(_)) = (&self.canvas, &self.guest) {
            let mut picture = Mesh::with_texture(canvas.texture());
            picture.add_rect_with_uv(place, WHOLE_PICTURE, Color32::WHITE);
            ui.painter().add(Shape::mesh(picture));
            if let (Some(watcher), Some(draws), Some(camera)) =
                (&self.watcher, &self.draws, self.camera)
            {
                let seen = (camera, canvas.size());
                draw_words(ui, place, seen, watcher, draws.only());
            }
        }
    }

    fn watch_the_mouse(&mut self, context: &Context, response: &Response) {
        let (pressed, at) = context.input(|input| {
            let events = input.events.iter();
            let pressed = events.filter_map(|event| match event {
                Event::PointerButton {
                    button,
                    pressed: true,
                    ..
                } => Some(*button),
                _ => None,
            });
            (pressed.collect::<Vec<_>>(), input.pointer.latest_pos())
        });
        if pressed.is_empty() || self.has_the_mouse() || self.stands() {
            return;
        }
        if !response.is_pointer_button_down_on() {
            self.detach(context);
            return;
        }
        for button in pressed {
            if button == PointerButton::Primary {
                self.attached = true;
                response.request_focus();
                if let Some(at) = at {
                    self.point(at);
                }
            }
            if self.attached {
                self.press_button(context, mouse_button(button), true);
            }
        }
    }

    fn draw(&mut self, pixels: (u32, u32)) -> Result<(), String> {
        if self.guest.is_none() {
            return Ok(());
        }
        let is_first = self.canvas.is_none();
        let mut canvas = match self.canvas.take() {
            Some(canvas) => canvas,
            None => {
                let graphics = self.graphics.as_ref().ok_or("there is no graphics card")?;
                Canvas::new(graphics, pixels)?
            }
        };
        canvas.resize(pixels)?;
        let (width, height) = canvas.size();
        if is_first && let Some(everything) = self.with(|guest| guest.everything(width, height)) {
            canvas.preload(&everything)?;
        }
        if let Some(picture) = self.with(|guest| guest.draw(width, height)) {
            canvas.show(&picture)?;
            let lines = self.lines();
            if !lines.is_empty() {
                canvas.mark(&picture, &lines);
            }
            self.camera = Some(picture.scene.camera);
            self.pictures_sent += canvas.pictures_sent();
        }
        self.canvas = Some(canvas);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_newest_plays_are_kept_and_nothing_else_is_touched() {
        let root = std::env::temp_dir().join(format!("tickora-plays-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let all = root.join(KEPT_IN);
        std::fs::create_dir_all(all.join("mine")).unwrap();
        let made: Vec<PathBuf> = (0..MOST_KEPT + 3)
            .map(|_| new_folder(&root).unwrap())
            .collect();
        let there: Vec<bool> = made.iter().map(|folder| folder.is_dir()).collect();
        assert_eq!(there[..3], [false; 3]);
        assert!(there[3..].iter().all(|there| *there));
        assert!(all.join("mine").is_dir());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
