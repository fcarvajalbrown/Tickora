use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use egui::accesskit::Role;
use egui::{
    Align, Color32, Context, Frame, Layout as Flow, MenuBar, Panel as Bar, Rect, RichText, Ui,
    UiBuilder, ViewportCommand, pos2, vec2,
};
use egui_dock::{DockArea, DockState};
use tickora_app::pacing::TICK_RATE;
use tickora_app::{PadEvent, Preview};
use tickora_core::debugging::Mark;
use tickora_core::path::AssetPath;
use tickora_level::Surface;
use tickora_level::add_placed_models;
use tickora_link::{Guard, Listener, Made, Questions};
use tickora_objects::IS_NEW;
use tickora_project::{Author, Command, ObjectId, material_name};

use crate::acts::{self, Act, Typed};
use crate::apart::{self, Apart, Shown};
use crate::backups::Safety;
use crate::browser::Browser;
use crate::canvas::Graphics;
use crate::carried::{Carried, Thing};
use crate::converting::Converting;
use crate::debugger::DebuggerPanel;
use crate::deeds::Deed;
use crate::details::Details;
use crate::dock::{self, Panels};
use crate::facts::Facts;
use crate::fields::{Target, title};
use crate::files::hear;
use crate::game::LinkedGame;
use crate::graph::GraphPanel;
use crate::icons;
use crate::layout::{Layout, LayoutFile, WindowPlace};
use crate::linked::Told;
use crate::look::{self, ThemeFile};
use crate::making::Making;
use crate::material::MaterialPanel;
use crate::menus::OpenMenu;
use crate::minds::MindsPanel;
use crate::naming::Naming;
use crate::open::OpenProject;
use crate::orders::{FolderFor, GAME_FILLS_THE_VIEW, Order};
use crate::outliner::Outliner;
use crate::outliner::Wish;
use crate::outside::what_counts_later;
use crate::panel::Panel;
use crate::play::{self, Devices, Draws, End, Play, seed_from_the_clock};
use crate::remembered::{Left, Memory};
use crate::selection::Selection;
use crate::settings::SettingsFile;
use crate::shades::Shade;
use crate::small::SmallPictures;
use crate::stops::Stops;
use crate::terminal::shells::Shells;
use crate::terminal::{Pressed, Terminals};
use crate::tools::{Group, Tools};
use crate::view::View;
use crate::windows::{Window, modal};

const QUIET_BEFORE_SAVING: f64 = 0.5;
const STILL_RUNS: &str = "A program still runs in the terminal and will be stopped.";
const UNSEEN: Shown = Shown::Unseen { ticks: 60 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tray {
    File,
    History,
    Tools(Group),
    Play,
}

const TRAYS: [Tray; 7] = [
    Tray::File,
    Tray::History,
    Tray::Tools(Group::Handles),
    Tray::Tools(Group::Axes),
    Tray::Tools(Group::Steps),
    Tray::Tools(Group::Shown),
    Tray::Play,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leaving {
    No,
    Asking,
    Yes,
}

pub(crate) enum Said {
    Done(String),
    Failed(String),
}

#[derive(Clone, Debug)]
pub(crate) struct Played {
    pub level: String,
    pub ticks: u64,
    pub kept: Option<String>,
    pub broke: Option<String>,
}

const ANOTHER_LEVEL_WAITS: &str =
    "The game began in another level: changes here are in it from the next Play";

pub struct EditorApp {
    pub(crate) context: Context,
    dock: DockState<Panel>,
    window: WindowPlace,
    file: LayoutFile,
    theme_problem: Option<String>,
    seen: Layout,
    changed_at: f64,
    pub(crate) view: View,
    pub(crate) outliner: Outliner,
    pub(crate) details: Details,
    pub(crate) browser: Browser,
    pub(crate) material: MaterialPanel,
    pub(crate) carried: Carried,
    pub(crate) graph: GraphPanel,
    pub(crate) minds: MindsPanel,
    pub(crate) debugger: DebuggerPanel,
    pub(crate) stops: Stops,
    pub(crate) stood_at: Option<Option<Mark>>,
    pub(crate) selection: Selection,
    pub(crate) tools: Tools,
    memory: Memory,
    pub(crate) terminals: Terminals,
    pub(crate) project: Option<OpenProject>,
    pub(crate) said: Option<Said>,
    leaving: Leaving,
    opening: Option<AssetPath>,
    switching: Option<PathBuf>,
    pub(crate) opens_with: Option<AssetPath>,
    pub(crate) files_seen_at: f64,
    pub(crate) assets_seen_at: f64,
    pub(crate) texts_change_until: f64,
    pub(crate) looks_by_frames: bool,
    pub(crate) safety: Safety,
    title: String,
    pub(crate) settings: SettingsFile,
    pub(crate) facts: Facts,
    pub(crate) menu: Option<OpenMenu>,
    pub(crate) place: Option<Surface>,
    pub(crate) paste_at: Option<(Surface, u64)>,
    pub(crate) folder_for: Option<FolderFor>,
    pub(crate) naming: Option<Naming>,
    pub(crate) making: Option<Making>,
    pub(crate) converting: Option<Converting>,
    pub(crate) dialog: Option<Window>,
    answers: Option<(FolderFor, Receiver<Option<PathBuf>>)>,
    pub(crate) graphics: Option<Graphics>,
    game: Option<LinkedGame>,
    pub(crate) cannot_play: Option<String>,
    devices: Devices,
    preview: Option<Preview>,
    pub(crate) play: Option<Play>,
    apart: Option<Apart>,
    shown_apart: Shown,
    tray_widths: [f32; TRAYS.len()],
    pub(crate) link: Option<Listener>,
    pub(crate) links_wanted: bool,
    pub(crate) link_problem: Option<String>,
    pub(crate) agent: Option<Made>,
    pub(crate) questions: Questions,
    pub(crate) guard: Guard,
    pub(crate) shows_question: Option<u64>,
    pub(crate) told_of_question: Option<Told>,
    pub(crate) played: Option<Played>,
    pub(crate) answered_at: f64,
    pub(crate) starts_play: bool,
}

pub(crate) fn finished(
    details: &mut Details,
    material: &mut MaterialPanel,
    carried: &mut Carried,
    graph: &mut GraphPanel,
    project: &mut OpenProject,
) -> bool {
    details.finish(project)
        && material.finish(project)
        && carried.finish(project)
        && graph.finish(project)
}

impl EditorApp {
    pub fn new(context: &Context, file: LayoutFile) -> EditorApp {
        ThemeFile::default().look().clone().apply(context);
        let layout = file.kept().clone();
        EditorApp {
            context: context.clone(),
            dock: dock::from_layout(&layout),
            window: layout.window,
            seen: layout,
            file,
            theme_problem: None,
            changed_at: 0.0,
            view: View::default(),
            outliner: Outliner::default(),
            details: Details::default(),
            browser: Browser::default(),
            material: MaterialPanel::default(),
            carried: Carried::default(),
            graph: GraphPanel::default(),
            minds: MindsPanel::default(),
            debugger: DebuggerPanel::default(),
            stops: Stops::default(),
            stood_at: None,
            selection: Selection::default(),
            tools: Tools::default(),
            terminals: Terminals::default(),
            memory: Memory::default(),
            project: None,
            said: None,
            leaving: Leaving::No,
            opening: None,
            switching: None,
            opens_with: None,
            files_seen_at: 0.0,
            assets_seen_at: 0.0,
            texts_change_until: 0.0,
            looks_by_frames: false,
            safety: Safety::default(),
            title: String::new(),
            settings: SettingsFile::default(),
            facts: Facts::default(),
            menu: None,
            place: None,
            paste_at: None,
            folder_for: None,
            naming: None,
            making: None,
            converting: None,
            dialog: None,
            answers: None,
            graphics: None,
            game: None,
            cannot_play: None,
            devices: Devices::default(),
            preview: None,
            play: None,
            apart: None,
            shown_apart: UNSEEN,
            tray_widths: [0.0; TRAYS.len()],
            link: None,
            links_wanted: false,
            link_problem: None,
            agent: None,
            questions: Questions::default(),
            guard: Guard::default(),
            shows_question: None,
            told_of_question: None,
            played: None,
            answered_at: f64::NEG_INFINITY,
            starts_play: false,
        }
    }

    pub fn with_graphics(mut self, graphics: Graphics) -> EditorApp {
        self.facts = Facts::new(Some(&graphics.device));
        let pictures = SmallPictures::with_graphics(graphics.device.clone());
        self.browser = Browser::with_pictures(pictures);
        self.graphics = Some(graphics.clone());
        self.material = MaterialPanel::with_graphics(graphics.clone());
        self.view = View::with_graphics(graphics);
        self
    }

    pub fn with_game(mut self, game: Option<LinkedGame>) -> EditorApp {
        self.game = game;
        self.see_what_can_be_played();
        self
    }

    pub fn play_with_sound(&mut self) {
        self.devices.sound = true;
    }

    pub fn remember_the_levels(&mut self) {
        self.memory.writes_files();
        self.stops.writes_files();
    }

    fn give_back_the_view(&mut self) {
        let Some(project) = &self.project else {
            return;
        };
        let left = self.memory.get(project.file()).copied();
        let Some(left) = left else {
            self.tools.shade = Shade::Lit;
            return;
        };
        left.give_back(&mut self.tools);
        if let (None, Some(camera)) = (self.view.camera(), left.camera()) {
            self.view.stand_at(camera);
        }
    }

    fn keep_the_view(&mut self, context: &Context) {
        let Some(project) = &self.project else {
            return;
        };
        let (now, held) = context.input(|input| (input.time, input.pointer.any_down()));
        let left = Left::of(&self.tools, self.view.camera());
        self.memory.keep(project.file(), left, now);
        if let Some(wait) = self.memory.save_when_quiet(now, held) {
            context.request_repaint_after_secs(wait as f32);
        }
    }

    pub fn play_with_controllers(&mut self) {
        self.devices.controllers = true;
    }

    pub fn hear_controller(&mut self, id: usize, event: PadEvent) {
        if let Some(play) = &mut self.play {
            play.hear_controller(id, event);
        }
    }

    pub fn with_play_apart(mut self, shown: Shown) -> EditorApp {
        self.shown_apart = shown;
        self
    }

    fn see_what_can_be_played(&mut self) {
        let can = match (&self.game, &self.project) {
            (_, None) => Err("No project is open".to_string()),
            (None, _) => Err("Only the editor of a game can play it".to_string()),
            (Some(game), Some(project)) => game.plays(project.folder().root()),
        };
        self.cannot_play = can.err();
        self.view.look_again();
        if let Some(project) = &mut self.project {
            project.forget_what_is_added();
        }
    }

    pub fn with_theme(mut self, theme: &ThemeFile) -> EditorApp {
        theme.look().clone().apply(&self.context);
        self.theme_problem = theme.problem().map(str::to_string);
        self
    }

    pub fn with_settings(mut self, settings: SettingsFile) -> EditorApp {
        self.tools.mouse = settings.get().mouse;
        self.guard.many = settings.get().agent_deletes;
        let look = settings.get().look.as_deref().map(ThemeFile::named);
        self.settings = settings;
        match look {
            Some(Ok(theme)) => self.with_theme(&theme),
            _ => self,
        }
    }

    pub fn with_project(mut self, project: Option<OpenProject>) -> EditorApp {
        self.take_project(project);
        self
    }

    pub fn with_shells(self) -> EditorApp {
        let context = self.context.clone();
        let shells = Shells::look_for(move || context.request_repaint());
        self.with_terminals(Terminals::with_shells(shells))
    }

    pub fn with_terminals(mut self, terminals: Terminals) -> EditorApp {
        self.use_terminals(terminals);
        self
    }

    pub fn use_terminals(&mut self, terminals: Terminals) {
        self.terminals = terminals;
    }

    pub fn terminals(&self) -> &Terminals {
        &self.terminals
    }

    pub fn terminals_mut(&mut self) -> &mut Terminals {
        &mut self.terminals
    }

    fn take_project(&mut self, mut project: Option<OpenProject>) {
        if let Some(left) = &mut self.project {
            left.leave_unsaved_work();
        }
        if let Some(project) = &mut project
            && self.safety.is_wanted()
        {
            project.keep_backups();
        }
        self.safety.for_a_new_project();
        if let Some(project) = &project {
            self.settings.remember(project.folder().root());
        }
        self.stop(End::Stopped);
        self.apart = None;
        if self.project.is_some() {
            self.terminals.end_with_the_project();
        }
        self.link = None;
        self.played = None;
        self.starts_play = false;
        self.project = project;
        self.listen();
        self.see_what_can_be_played();
        self.browser.forget_project();
        self.material.forget_project();
        self.carried = Carried::default();
        self.graph.forget();
        self.view.forget_project();
        self.forget_level();
        let root = self.project.as_ref().map(|it| it.folder().root());
        self.memory.open(root);
        self.stops.open(root);
        self.give_back_the_view();
    }

    pub(crate) fn remember(&mut self, project: &Path) {
        self.settings.remember(project);
    }

    pub fn settings(&self) -> &SettingsFile {
        &self.settings
    }

    pub(crate) fn wish_project(&mut self, root: PathBuf) {
        self.switching = Some(root);
        self.opens_with = None;
    }

    pub(crate) fn wish_level(&mut self, file: AssetPath) {
        let is_another = |project: &OpenProject| *project.file() != file;
        if self.project.as_ref().is_some_and(is_another) {
            self.opening = Some(file);
        }
    }

    pub fn wants_folder(&self) -> Option<FolderFor> {
        self.folder_for
    }

    pub fn take_folder(&mut self, folder: Option<PathBuf>) {
        let wanted = self.folder_for.take();
        if let (Some(wanted), Some(folder)) = (wanted, folder) {
            match wanted {
                FolderFor::NewProject => self.put_project_in(folder),
                FolderFor::OpenProject => self.wish_project(folder),
            }
        }
    }

    pub(crate) fn bring_forward(&mut self, panel: Panel) {
        if let Some(place) = self.dock.find_tab(&panel) {
            let _ = self.dock.set_active_tab(place);
        }
    }

    pub(crate) fn change_level_from(&mut self, before: AssetPath) {
        if let Some(project) = &self.project {
            let now = self.context.input(|input| input.time);
            let left = Left::of(&self.tools, self.view.camera());
            self.memory.keep(&before, left, now);
            self.view.change_level(before, project.file());
        }
        self.give_back_the_view();
        self.forget_level();
    }

    fn forget_level(&mut self) {
        self.outliner.forget_level();
        self.details = Details::default();
        self.selection = Selection::default();
    }

    pub fn play(&self) -> Option<&Play> {
        self.play.as_ref()
    }

    pub fn play_mut(&mut self) -> Option<&mut Play> {
        self.play.as_mut()
    }

    pub fn apart(&self) -> Option<&Apart> {
        self.apart.as_ref()
    }

    pub(crate) fn is_playing(&self) -> bool {
        self.play.is_some() || self.apart.is_some()
    }

    fn what_to_play(&mut self) -> Result<(&LinkedGame, &OpenProject), String> {
        if let Some(reason) = &self.cannot_play {
            return Err(reason.clone());
        }
        if self.is_playing() {
            return Err("The game is running".to_string());
        }
        self.safety.undone_is_kept = false;
        self.read_files_again(false);
        self.read_assets_at_once();
        if self.safety.is_asking() {
            return Err("Another program changed what you changed too".to_string());
        }
        let (Some(game), Some(project)) = (&self.game, &mut self.project) else {
            return Err("No project is open".to_string());
        };
        let is_finished = finished(
            &mut self.details,
            &mut self.material,
            &mut self.carried,
            &mut self.graph,
            project,
        );
        if !is_finished {
            return Err("A setting is not finished".to_string());
        }
        project.back_up_before_play();
        Ok((game, project))
    }

    pub fn play_from(&mut self, seed: u64) -> Result<(), String> {
        let (graphics, devices) = (self.graphics.clone(), self.devices);
        let (game, project) = self.what_to_play()?;
        self.play = Some(Play::begin(game, project, graphics, seed, devices)?);
        self.said = self.says_undone_is_kept();
        self.open(Panel::Viewport);
        self.bring_forward(Panel::Viewport);
        Ok(())
    }

    pub fn play_apart_from(&mut self, seed: u64) -> Result<(), String> {
        self.play_level_apart(None, seed, Author::Person)
    }

    pub(crate) fn play_level_apart(
        &mut self,
        level: Option<&AssetPath>,
        seed: u64,
        by: Author,
    ) -> Result<(), String> {
        let shown = self.shown_apart;
        let (game, project) = self.what_to_play()?;
        let file = level.unwrap_or(project.file());
        self.apart = Some(Apart::begin(game, project, file, seed, by, shown)?);
        self.said = self.says_undone_is_kept();
        Ok(())
    }

    pub(crate) fn start_the_game(&mut self) -> bool {
        let refused = self.play_from(seed_from_the_clock()).err();
        self.said = refused.map(Said::Failed);
        self.said.is_none()
    }

    pub(crate) fn start_the_game_apart(&mut self) -> bool {
        let refused = self.play_apart_from(seed_from_the_clock()).err();
        self.said = refused.map(Said::Failed);
        self.said.is_none()
    }

    pub(crate) fn stop_the_game(&mut self) {
        self.stop(End::Stopped);
        if let Some(apart) = &mut self.apart {
            apart.ask_to_end();
        }
    }

    pub(crate) fn is_ending_apart(&self) -> bool {
        self.apart.as_ref().is_some_and(Apart::is_ending)
    }

    fn stop(&mut self, end: End) {
        let Some(play) = self.play.take() else {
            return;
        };
        let play = play.stop(&self.context);
        self.tell_the_end(play.file().to_string(), play.ticks(), play.folder(), end);
    }

    fn watch_apart(&mut self, context: &Context) {
        let Some(apart) = &mut self.apart else {
            return;
        };
        let Some(end) = apart.step() else {
            context.request_repaint_after(apart::LOOKED_AT_EVERY);
            return;
        };
        let (ticks, folder) = (apart.ticks(), apart.folder().to_path_buf());
        let level = apart.file().to_string();
        self.apart = None;
        self.tell_the_end(level, ticks, &folder, end);
    }

    fn tell_the_end(&mut self, level: String, ticks: u64, folder: &Path, end: End) {
        let seconds = ticks as f64 / TICK_RATE as f64;
        let kept = kept_in(folder);
        self.played = Some(Played {
            level,
            ticks,
            kept: Some(kept.clone()),
            broke: match &end {
                End::Stopped => None,
                End::Broken(reason) => Some(reason.clone()),
            },
        });
        self.said = Some(match end {
            End::Stopped => Said::Done(format!("Played for {seconds:.1} s, kept in {kept}")),
            End::Broken(reason) => Said::Failed(format!(
                "The game broke after {seconds:.1} s: {reason}. It is kept in {kept}"
            )),
        });
    }

    fn run_game(&mut self, context: &Context) {
        let is_behind_a_question = self.is_asking();
        let has_a_menu = self.menu.is_some();
        self.watch_the_minds();
        let Some(play) = &mut self.play else {
            return;
        };
        if is_behind_a_question || has_a_menu {
            play.detach(context);
        }
        play.step(context, is_behind_a_question);
        if let Some(end) = play.take_end() {
            self.stop(end);
        }
        context.request_repaint();
    }

    pub fn graph(&self) -> &GraphPanel {
        &self.graph
    }

    pub fn graph_mut(&mut self) -> &mut GraphPanel {
        &mut self.graph
    }

    fn watch_the_minds(&mut self) {
        let is_open = self.is_open(Panel::Minds);
        let marks = self.tools.marks;
        let Some(play) = &mut self.play else {
            return;
        };
        self.minds.follow(play.watcher(), &self.selection);
        let chosen = self.minds.chosen().filter(|_| marks.one_mind);
        let draws = chosen.map_or(Draws::All, |chosen| Draws::Only(chosen.to_string()));
        play.watch(is_open || marks.minds, marks.minds.then_some(draws));
    }

    pub fn minds_mut(&mut self) -> &mut MindsPanel {
        &mut self.minds
    }

    pub fn material(&self) -> &MaterialPanel {
        &self.material
    }

    pub fn open_material(&mut self, name: &str) {
        let Some(project) = &self.project else {
            return;
        };
        self.material.show_named(name, project);
        self.open(Panel::Material);
        self.bring_forward(Panel::Material);
    }

    fn follow_materials(&mut self, context: &Context) {
        let clicked = self.browser.take_material();
        let clicked = clicked.as_ref().and_then(material_name).map(str::to_string);
        if let Some(name) = clicked.or_else(|| self.view.take_surface()) {
            self.open_material(&name);
            context.request_repaint();
        }
        let Some(project) = &mut self.project else {
            return;
        };
        if self.material.settle(context, project) {
            let step = project.project().done().next_back();
            self.said = step.map(|step| Said::Done(step.name().to_string()));
        }
    }

    pub fn open_carried(&mut self, thing: Thing, file: Option<AssetPath>) {
        if let Some(file) = file {
            self.carried.panel_mut(thing).show_file(file);
        }
        let panel = match thing {
            Thing::Item => Panel::Item,
            Thing::Meter => Panel::Meter,
        };
        self.open(panel);
        self.bring_forward(panel);
    }

    fn follow_carried(&mut self, context: &Context) {
        if let Some(file) = self.browser.take_carried()
            && let Some(thing) = Thing::of(&file)
        {
            self.open_carried(thing, Some(file));
            context.request_repaint();
        }
        let Some(project) = &mut self.project else {
            return;
        };
        if self.carried.settle(context, project) {
            let step = project.project().done().next_back();
            self.said = step.map(|step| Said::Done(step.name().to_string()));
        }
    }

    pub fn browser(&self) -> &Browser {
        &self.browser
    }

    pub fn browser_mut(&mut self) -> &mut Browser {
        &mut self.browser
    }

    pub fn selected(&self) -> Option<&Target> {
        self.selection.main()
    }

    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    pub fn tools(&self) -> &Tools {
        &self.tools
    }

    pub fn tools_mut(&mut self) -> &mut Tools {
        &mut self.tools
    }

    pub fn select(&mut self, target: Option<Target>) {
        self.selection = Selection::only(target);
    }

    pub fn select_all(&mut self, ids: &[ObjectId]) {
        self.selection = Selection::of(ids.iter().cloned());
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
        if self.has_lost_its_graphics() {
            self.leave_without_graphics(ui.ctx());
            return;
        }
        self.serve_link(ui.ctx());
        self.watch_files(ui.ctx());
        self.tend_the_light(ui.ctx());
        self.run_game(ui.ctx());
        self.watch_apart(ui.ctx());
        self.terminal_keys(ui.ctx());
        let typed = self.typed(ui.ctx());
        let chosen = self.menus(ui);
        let pressed = self.toolbar(ui);
        if let Some(typed) = typed {
            match typed {
                Typed::Act(act) => self.follow(ui.ctx(), Order::Act(act)),
                Typed::Paste(text) => {
                    if self.finish_details() {
                        self.paste(ui.ctx(), &text);
                    }
                }
            }
        }
        for order in [chosen, pressed].into_iter().flatten() {
            self.follow(ui.ctx(), order);
        }
        self.show_what_the_game_adds();
        if self.status(ui) {
            self.show_agent_step(ui.ctx());
        }
        let style = look::of(ui.ctx()).dock(ui.style());
        self.view.begin();
        self.browser.begin();
        self.terminals.begin();
        if let Some(play) = &mut self.play {
            play.begin_frame();
        }
        let run = self.play.as_mut().and_then(Play::boxes_run);
        self.graph.take_run(run, ui.ctx().input(|input| input.time));
        self.follow_in_the_game();
        self.follow_the_debugger(ui.ctx());
        let mut panels = Panels {
            view: &mut self.view,
            outliner: &mut self.outliner,
            details: &mut self.details,
            browser: &mut self.browser,
            material: &mut self.material,
            carried: &mut self.carried,
            graph: &mut self.graph,
            minds: &mut self.minds,
            debugger: &mut self.debugger,
            stops: &self.stops,
            selection: &mut self.selection,
            tools: &self.tools,
            terminals: &mut self.terminals,
            project: self.project.as_ref(),
            recent: self.settings.recent(),
            order: None,
            play: self.play.as_mut(),
        };
        DockArea::new(&mut self.dock)
            .style(style)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_inside(ui, &mut panels);
        let greeted = panels.order.take();
        if let Some(play) = &mut self.play {
            play.end_frame(ui.ctx());
        }
        self.view.end(ui.ctx(), &mut self.selection);
        self.terminals.end(ui.ctx());
        if !self.view.is_placing() {
            self.browser.show_carried(ui.ctx());
        }
        self.settle(ui.ctx());
        self.do_as_the_debugger_wishes(ui.ctx());
        self.follow_materials(ui.ctx());
        self.follow_carried(ui.ctx());
        self.show_and_play_files(ui.ctx());
        self.answer_panels(ui.ctx());
        let from_menu = self.show_menu(ui.ctx());
        let from_window = self.show_window(ui.ctx());
        for order in [greeted, from_menu, from_window].into_iter().flatten() {
            self.follow(ui.ctx(), order);
        }
        self.keep_work_safe(ui.ctx());
        self.ask_for_a_name(ui.ctx());
        self.ask_for_a_project(ui.ctx());
        self.ask_for_the_agent(ui.ctx());
        self.change_project(ui.ctx());
        self.ask_to_convert(ui.ctx());
        self.change_level(ui.ctx());
        self.keep_title(ui.ctx());
        self.leave(ui.ctx());
        let may_ask =
            self.opening.is_none() && self.switching.is_none() && self.converting.is_none();
        if self.leaving == Leaving::No && may_ask {
            self.ask_about_files(ui.ctx());
        }
        self.watch_window(ui.ctx());
        self.keep_layout(ui.ctx());
        self.keep_the_view(ui.ctx());
    }

    fn follow_in_the_game(&mut self) {
        self.details.in_game.clear();
        let (Some(play), Some(project)) = (&mut self.play, &self.project) else {
            return;
        };
        play.wear(project);
        if let Some(reason) = play.follow(project) {
            self.said = Some(Said::Failed(reason));
        }
        if play.file() != project.file() {
            self.details.in_game.push(ANOTHER_LEVEL_WAITS.to_string());
            return;
        }
        if let Some(reason) = play.refuses() {
            let words = format!("The game goes on as it was. {reason}");
            self.details.in_game.push(words);
        }
        if let Some(main) = self.selection.main() {
            for file in play.counts_later(main) {
                let words = format!("{file} is new. {}", what_counts_later(file));
                self.details.in_game.push(words);
            }
        }
        let waits = self.selection.main().and_then(|main| play.waits(main));
        if let Some(waits) = waits {
            let what: Vec<String> = waits.what.iter().map(|it| title(it)).collect();
            self.details.in_game.push(if waits.what == [IS_NEW] {
                "New: it is in the game from the next Play".to_string()
            } else {
                format!("In the game from the next Play: {}", what.join(", "))
            });
        }
    }

    fn show_and_play_files(&mut self, context: &Context) {
        let Some(project) = &self.project else {
            return;
        };
        let Carried { items, meters } = &mut self.carried;
        let mut forms = [
            &mut self.details,
            self.material.form_mut(),
            items.form_mut(),
            meters.form_mut(),
        ];
        for form in &mut forms {
            let wanted = form.files.take_wanted();
            if !wanted.is_empty() {
                let pictures = self.browser.see(context, project, &wanted);
                form.files.receive(pictures);
            }
        }
        let heard = forms.iter_mut().find_map(|form| form.files.take_heard());
        if let Some(file) = heard {
            match hear(project, &file, self.devices.sound) {
                Ok(preview) => {
                    self.preview = preview;
                    self.said = Some(Said::Done(format!("Playing {file}")));
                }
                Err(reason) => {
                    let reason = format!("{file} cannot be heard: {reason}");
                    self.said = Some(Said::Failed(reason));
                }
            }
        }
        if self.preview.as_ref().is_some_and(|it| !it.is_playing()) {
            self.preview = None;
        }
    }

    fn show_what_the_game_adds(&mut self) {
        if self.play.is_some() {
            return;
        }
        let Some(project) = &mut self.project else {
            return;
        };
        let game = self.game.as_ref().filter(|_| self.cannot_play.is_none());
        let (folder, assets) = (project.asset_folder(), project.assets().set().clone());
        project.add(|source| {
            let adds = |game: &LinkedGame| {
                game.wear(&folder, &assets);
                game.adds(source)
            };
            let mut added = game.map(adds).unwrap_or_default();
            add_placed_models(source, &mut added);
            added
        });
    }

    fn settle(&mut self, context: &Context) {
        if std::mem::take(&mut self.details.bakes) {
            self.act(context, Act::BakeLight);
        }
        if let Some(name) = self.details.opens_graph.take() {
            self.graph.show_function(None, &name);
            self.open(Panel::Graph);
            self.bring_forward(Panel::Graph);
            context.request_repaint();
        }
        if std::mem::take(&mut self.details.opens_script) {
            self.open(Panel::Script);
            self.bring_forward(Panel::Script);
            context.request_repaint();
        }
        let Some(project) = &mut self.project else {
            return;
        };
        let before = (project.revision(), project.previews());
        self.details.pick(context, project, &mut self.selection);
        self.details.end(context, project);
        if let Some(drawing) = self.details.draws.take() {
            match crate::when::draw(project, drawing) {
                Ok(name) => self.details.opens_graph = Some(name),
                Err(reason) => self.details.refuse(reason),
            }
            context.request_repaint();
        }
        self.graph.settle(context, project);
        if project.revision() != before.0 {
            let step = project.project().done().next_back();
            self.said = step.map(|step| Said::Done(step.name().to_string()));
        }
        let wanted = self.details.goes_to.take();
        if let Some(target) = wanted.or_else(|| self.graph.goes_to.take()) {
            self.selection = Selection::only(Some(target));
            context.request_repaint();
        }
        if let Some(deed) = self.view.take_deed() {
            self.said = match run(project, deed) {
                Ok(done) => done.map(Said::Done),
                Err(reason) => Some(Said::Failed(reason)),
            };
        }
        if let Some(reason) = self.view.take_refusal() {
            self.said = Some(Said::Failed(reason));
        }
        let shown = match self.view.dragged() {
            Some(edits) => Some(edits).filter(|edits| !edits.is_empty()),
            None => self.details.preview(project),
        };
        match shown {
            Some(edits) => {
                if let Err(reason) = project.preview(edits) {
                    self.details.refuse(reason.to_string());
                }
            }
            None => project.stop_preview(),
        }
        if (project.revision(), project.previews()) != before {
            context.request_repaint();
        }
    }

    fn answer_panels(&mut self, context: &Context) {
        if let Some(asked) = self.view.take_question() {
            self.open_menu(OpenMenu {
                at: asked.at,
                surface: Some(asked.surface),
                on: asked.on,
                fresh: true,
            });
            context.request_repaint();
        }
        match self.outliner.take_wish() {
            Some(Wish::GoTo) => self.follow(context, Order::Act(Act::GoTo)),
            Some(Wish::Eye { ids, hide }) => {
                self.turn_eye(ids, hide);
                context.request_repaint();
            }
            Some(Wish::Menu(at, on)) => {
                self.open_menu(OpenMenu {
                    at,
                    surface: None,
                    on,
                    fresh: true,
                });
                context.request_repaint();
            }
            None => {}
        }
    }

    fn show_terminals(&mut self) {
        self.open(Panel::Terminal);
        self.bring_forward(Panel::Terminal);
        self.terminals.ask_for_keyboard();
    }

    fn terminal_keys(&mut self, context: &Context) {
        if self.is_asking() {
            return;
        }
        match self.terminals.pressed(context) {
            Some(Pressed::New) => {
                self.terminals.ask_for_new(None);
                self.show_terminals();
            }
            Some(Pressed::Show) if self.terminals.has_keyboard(context) => {
                self.close(Panel::Terminal);
            }
            Some(Pressed::Show) => self.show_terminals(),
            None => {}
        }
    }

    pub(crate) fn is_asking(&self) -> bool {
        self.shows_question.is_some() || self.is_asking_for_the_person()
    }

    pub(crate) fn is_asking_for_the_person(&self) -> bool {
        self.safety.is_asking()
            || self.leaving == Leaving::Asking
            || self.opening.is_some()
            || self.switching.is_some()
            || self.naming.is_some()
            || self.making.is_some()
            || self.converting.is_some()
            || self.dialog.is_some()
            || self.answers.is_some()
            || self.terminals.is_asking()
    }

    fn typed(&mut self, context: &Context) -> Option<Typed> {
        if self.terminals.has_keyboard(context) {
            return None;
        }
        if self.is_asking() || self.view.is_steering() || self.view.is_dragging() {
            return None;
        }
        let writing = context.text_edit_focused();
        let plays_here = self.play.is_some();
        let in_browser = self.browser.has_keyboard();
        let is_picking = self.details.picking.is_some();
        let in_script = self.details.script.has_keyboard(context);
        let in_graph = self.is_open(Panel::Graph) && self.graph.has_keyboard();
        let escape_is_free = self.escape_is_free(context) && self.menu.is_none();
        let alone = context.input(|input| input.modifiers.is_none());
        let may_stop = plays_here && escape_is_free && alone && !writing;
        acts::typed(context, |act| {
            (!is_picking || !matches!(act, Act::Stop | Act::SelectNothing))
                && (act != Act::Stop || may_stop)
                && (!writing || act.works_while_writing() || (in_script && act.is_of_history()))
                && (!in_browser || act.works_in_the_browser())
                && (!in_graph || act.works_in_the_browser())
                && (act != Act::SelectNothing || (escape_is_free && !plays_here))
        })
    }

    fn keep_title(&mut self, context: &Context) {
        let title = match &self.project {
            Some(project) => {
                let star = if project.has_unsaved_changes() {
                    "*"
                } else {
                    ""
                };
                let name = &project.folder().about().name;
                format!("{star}{} - {name} - {}", project.file(), crate::TITLE)
            }
            None => crate::TITLE.to_string(),
        };
        if title != self.title {
            context.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn change_project(&mut self, context: &Context) {
        let Some(root) = self.switching.clone() else {
            return;
        };
        if self.leaving != Leaving::No {
            self.switching = None;
            return;
        }
        let unsaved = match &mut self.project {
            Some(project) => {
                let is_finished = finished(
                    &mut self.details,
                    &mut self.material,
                    &mut self.carried,
                    &mut self.graph,
                    project,
                );
                !is_finished || project.has_unsaved_changes()
            }
            None => false,
        };
        let busy = self.project.is_some() && self.terminals.is_busy();
        let name = root.file_name().unwrap_or(root.as_os_str());
        let name = name.to_string_lossy();
        let answer = if unsaved {
            let asks = format!("Save the changes before opening {name}?");
            let answers = ["Save and Open", "Open Without Saving", "Stay"];
            question(context, &asks, &what_is_lost(busy), answers)
        } else if busy {
            let asks = format!("Open {name}?");
            question(context, &asks, STILL_RUNS, ["", "Open", "Stay"])
        } else {
            Some(Answer::GoOn)
        };
        let go_on = match answer {
            None => return,
            Some(Answer::Save) => self.save(),
            Some(Answer::GoOn) => true,
            Some(Answer::Stay) => false,
        };
        self.switching = None;
        if !go_on {
            return;
        }
        self.open_or_ask(&root);
        context.request_repaint();
    }

    pub(crate) fn open_now(&mut self, root: &Path) {
        self.said = Some(match OpenProject::open(root) {
            Ok(mut project) => {
                let wanted = self.opens_with.take();
                let shown = wanted.map_or(Ok(()), |file| project.show_level(&file));
                self.take_project(Some(project));
                match shown {
                    Ok(()) => Said::Done(format!("Opened {}", root.display())),
                    Err(reason) => Said::Failed(reason),
                }
            }
            Err(reason) => Said::Failed(reason),
        });
    }

    fn button(&self, ui: &mut Ui, act: Act, icon: &str) -> bool {
        let known = act.known();
        let can = self.can(act);
        let response = ui.add_enabled(can.is_ok(), icons::button(ui, icon));
        icons::name(ui, &response, known.name);
        match can {
            Ok(about) => response.on_hover_text(format!("{about} ({})", known.keys_text(ui.ctx()))),
            Err(reason) => response.on_disabled_hover_text(reason),
        }
        .clicked()
    }

    fn menus(&mut self, ui: &mut Ui) -> Option<Order> {
        let mut chosen = None;
        let look = look::of(ui.ctx());
        Bar::top("menus")
            .exact_size(look.sizes.menu)
            .show_separator_line(false)
            .frame(look.bar(look.colors.bar))
            .show(ui, |ui| {
                MenuBar::new().ui(ui, |ui| {
                    ui.menu_button("File", |ui| chosen = self.file_menu(ui).or(chosen.take()));
                    ui.menu_button("Edit", |ui| chosen = self.edit_menu(ui).or(chosen.take()));
                    ui.menu_button("View", |ui| chosen = self.view_menu(ui).or(chosen.take()));
                    ui.menu_button("Add", |ui| chosen = self.add_menu(ui).or(chosen.take()));
                    ui.menu_button("Window", |ui| self.window_menu(ui));
                    ui.menu_button("Terminal", |ui| {
                        if self.terminals.menu(ui) {
                            self.show_terminals();
                        }
                    });
                    ui.menu_button("Help", |ui| chosen = self.help_menu(ui).or(chosen.take()));
                    ui.with_layout(Flow::right_to_left(Align::Center), |ui| {
                        let version = ui.button(concat!("Tickora ", env!("CARGO_PKG_VERSION")));
                        if version.on_hover_text(Act::About.known().about).clicked() {
                            chosen = Some(Order::Act(Act::About));
                        }
                    });
                });
            });
        chosen
    }

    fn leave(&mut self, context: &Context) {
        let wants_to = context.input(|input| input.viewport().close_requested());
        let busy = (wants_to || self.leaving == Leaving::Asking) && self.terminals.is_busy();
        let mut unsaved = self
            .project
            .as_ref()
            .is_some_and(OpenProject::has_unsaved_changes);
        if wants_to && self.leaving != Leaving::Yes {
            if let Some(project) = &mut self.project {
                let is_finished = finished(
                    &mut self.details,
                    &mut self.material,
                    &mut self.carried,
                    &mut self.graph,
                    project,
                );
                unsaved = !is_finished || project.has_unsaved_changes();
            }
            if !unsaved && !busy {
                return;
            }
            context.send_viewport_cmd(ViewportCommand::CancelClose);
            self.leaving = Leaving::Asking;
        }
        if self.leaving != Leaving::Asking {
            return;
        }
        let answer = if unsaved {
            let about = what_is_lost(busy);
            let answers = ["Save and Leave", "Leave Without Saving", "Stay"];
            question(context, "Save the changes before leaving?", &about, answers)
        } else {
            let answers = ["", "Leave", "Stay"];
            question(context, "Leave the editor?", STILL_RUNS, answers)
        };
        let next = match answer {
            None => Leaving::Asking,
            Some(Answer::Save) if self.save() => Leaving::Yes,
            Some(Answer::GoOn) => Leaving::Yes,
            Some(Answer::Save | Answer::Stay) => Leaving::No,
        };
        self.leaving = next;
        if next == Leaving::Yes {
            self.link = None;
            context.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn change_level(&mut self, context: &Context) {
        let Some(project) = &mut self.project else {
            return;
        };
        if let Some(file) = self.browser.take_level()
            && file != *project.file()
            && self.details.finish(project)
        {
            self.opening = Some(file);
        }
        let Some(file) = self.opening.clone() else {
            return;
        };
        if self.leaving != Leaving::No {
            self.opening = None;
            return;
        }
        let answer = if project.is_unsaved(project.file()) {
            question(
                context,
                &format!("Save the changes before opening {file}?"),
                "Without saving, they stay in the editor until you save or leave.",
                ["Save and Open", "Open Without Saving", "Stay"],
            )
        } else {
            Some(Answer::GoOn)
        };
        let go_on = match answer {
            None => return,
            Some(Answer::Save) => self.save(),
            Some(Answer::GoOn) => true,
            Some(Answer::Stay) => false,
        };
        self.opening = None;
        if go_on {
            self.show_level(&file);
            context.request_repaint();
        }
    }

    pub fn show_level(&mut self, file: &AssetPath) {
        let Some(project) = &mut self.project else {
            return;
        };
        let before = project.file().clone();
        self.said = Some(match project.show_level(file) {
            Ok(()) => Said::Done(format!("Opened {file}")),
            Err(reason) => Said::Failed(reason),
        });
        self.change_level_from(before);
    }

    fn tray_rows(&self, room: f32, between: f32) -> Vec<Vec<usize>> {
        let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
        let mut left = room;
        for (tray, width) in self.tray_widths.iter().enumerate() {
            if *width > left && rows.last().is_some_and(|row| !row.is_empty()) {
                rows.push(Vec::new());
                left = room;
            }
            left -= width + between;
            rows.last_mut().expect("there is a row").push(tray);
        }
        rows
    }

    fn tray(&mut self, ui: &mut Ui, tray: Tray) -> Option<Order> {
        let acts: &[(Act, &str)] = match tray {
            Tray::File => &[(Act::Save, icons::SAVE)],
            Tray::History => &[(Act::Undo, icons::UNDO), (Act::Redo, icons::REDO)],
            Tray::Tools(group) => {
                let fills = group == Group::Shown && self.play.is_some();
                let shown = ui.add_enabled_ui(!fills, |ui| self.tools.show(ui, group));
                shown.response.on_disabled_hover_text(GAME_FILLS_THE_VIEW);
                &[]
            }
            Tray::Play => &[
                (Act::Play, icons::PLAY),
                (Act::PlayApart, icons::PLAY_APART),
                (Act::Stop, icons::STOP),
            ],
        };
        let mut pressed = None;
        for (act, icon) in acts {
            if self.button(ui, *act, icon) {
                pressed = Some(Order::Act(*act));
            }
        }
        pressed
    }

    fn toolbar(&mut self, ui: &mut Ui) -> Option<Order> {
        let mut pressed = None;
        let look = look::of(ui.ctx());
        let (height, between) = (look.sizes.toolbar, look.sizes.between_trays);
        let bar = look.bar(look.colors.panel);
        let rows = self.tray_rows(ui.available_width() - bar.inner_margin.sum().x, between);
        let widths = self.tray_widths;
        Bar::top("toolbar")
            .exact_size(height * rows.len() as f32)
            .show_separator_line(false)
            .frame(bar)
            .show(ui, |ui| {
                let place = ui.max_rect();
                ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                    node.set_role(Role::Toolbar);
                    node.set_label("Toolbar");
                    node.set_bounds(egui::accesskit::Rect {
                        x0: place.left().into(),
                        y0: place.top().into(),
                        x1: place.right().into(),
                        y1: place.bottom().into(),
                    });
                });
                for (at, row) in rows.iter().enumerate() {
                    let top = place.top() + height * at as f32;
                    let mut left = place.left();
                    for (nth, tray) in row.iter().enumerate() {
                        if nth > 0 {
                            let middle = left - between / 2.0;
                            let line = ui.visuals().widgets.noninteractive.bg_stroke;
                            let ends = (top + 8.0)..=(top + height - 8.0);
                            ui.painter().vline(middle, ends, line);
                        }
                        let room =
                            Rect::from_min_size(pos2(left, top), vec2(f32::INFINITY, height));
                        let flow = Flow::left_to_right(Align::Center);
                        let builder = UiBuilder::new().id_salt(tray).max_rect(room).layout(flow);
                        let mut inside = ui.new_child(builder);
                        pressed = self.tray(&mut inside, TRAYS[*tray]).or(pressed.take());
                        let width = inside.min_rect().width().ceil();
                        self.tray_widths[*tray] = width;
                        left += width + between;
                    }
                }
            });
        if self.tray_widths != widths {
            ui.ctx().request_discard("the toolbar has new widths");
            ui.ctx().request_repaint();
        }
        Bar::top("seam")
            .exact_size(1.0)
            .show_separator_line(false)
            .frame(Frame::new().fill(look.colors.gap))
            .show(ui, |_| {});
        pressed
    }

    fn window_menu(&mut self, ui: &mut Ui) {
        for panel in Panel::ALL.into_iter().chain(Panel::ON_REQUEST) {
            let mut open = self.is_open(panel);
            let about = "Show or close this panel";
            if ui
                .checkbox(&mut open, panel.name())
                .on_hover_text(about)
                .clicked()
            {
                if open {
                    self.open(panel);
                } else {
                    self.close(panel);
                }
                ui.close();
            }
        }
        ui.separator();
        let about = "Put every panel back in its first place";
        if ui.button("Reset Layout").on_hover_text(about).clicked() {
            self.reset_layout();
        }
    }

    fn status(&self, ui: &mut Ui) -> bool {
        let look = look::of(ui.ctx());
        let mut show = false;
        Bar::bottom("status")
            .exact_size(look.sizes.status)
            .show_separator_line(false)
            .frame(look.bar(look.colors.bar))
            .show(ui, |ui| {
                ui.with_layout(Flow::left_to_right(Align::Center), |ui| {
                    let warn = ui.visuals().warn_fg_color;
                    let mut warnings = self.warnings();
                    let mut problems = [
                        self.theme_problem.as_deref(),
                        self.file.problem(),
                        self.settings.problem(),
                        self.memory.problem(),
                        self.stops.problem(),
                        self.link_problem(),
                        self.project.as_ref().and_then(OpenProject::backup_problem),
                    ]
                    .into_iter()
                    .flatten();
                    if let Some(message) = self.message(warn) {
                        ui.label(message);
                        if self.can_show_agent_step() {
                            let undo = Act::Undo.known().keys_text(ui.ctx());
                            let button = ui.small_button("Show");
                            let button = button.on_hover_text(format!(
                                "Select what the agent changed and go to it. {undo} takes it back"
                            ));
                            show = button.clicked();
                        }
                    } else if let Some(problem) = problems.next() {
                        ui.colored_label(warn, problem);
                    } else if warnings.is_empty() {
                        ui.weak("Ready");
                    }
                    warnings.extend(problems.map(str::to_string));
                    if !warnings.is_empty() {
                        let count = match warnings.len() {
                            1 => "1 warning".to_string(),
                            count => format!("{count} warnings"),
                        };
                        let sign = icons::text(icons::WARNING, look.sizes.small_icon);
                        ui.label(sign.color(warn));
                        let shown = ui.colored_label(warn, count);
                        shown.on_hover_text(warnings.join("\n"));
                    }
                    match self.links() {
                        0 => {}
                        1 => {
                            ui.weak("Agent linked");
                        }
                        count => {
                            ui.weak(format!("{count} agents linked"));
                        }
                    }
                });
            });
        show
    }

    fn message(&self, warn: Color32) -> Option<RichText> {
        if let Some(speed) = self.view.flying_speed() {
            let speed = format!("Camera speed {:.1} m/s", speed / 100.0);
            return Some(RichText::new(speed).weak());
        }
        let says = self.view.says().map(RichText::new);
        if says.is_some() && self.view.is_dragging() {
            return says;
        }
        if let Some(picking) = &self.details.picking {
            return Some(RichText::new(picking.says()));
        }
        let refused = self.details.refused();
        let refused = refused.or_else(|| self.material.refused());
        let refused = refused.or_else(|| self.graph.refused());
        if let Some(reason) = refused.or_else(|| self.carried.refused()) {
            return Some(RichText::new(format!("Not changed: {reason}")).color(warn));
        }
        let baking = self.project.as_ref().filter(|project| project.is_baking());
        if let Some(project) = baking
            && !matches!(self.said, Some(Said::Failed(_)))
        {
            return Some(RichText::new(project.light_says()));
        }
        let in_view = self.play.as_ref().map(playing);
        let game = in_view.or_else(|| self.apart.as_ref().map(playing_apart));
        match (&self.said, game) {
            (Some(Said::Failed(reason)), _) => Some(RichText::new(reason).color(warn)),
            (Some(Said::Done(what)), Some(game)) => {
                Some(RichText::new(format!("{what}. {game}")).weak())
            }
            (None, Some(game)) => Some(RichText::new(game).weak()),
            (Some(Said::Done(what)), None) => says.or(Some(RichText::new(what).weak())),
            (None, None) => says,
        }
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

impl EditorApp {
    fn choose_folder(&mut self, context: &Context, frame: &eframe::Frame) {
        if let Some((_, answers)) = &self.answers {
            match answers.try_recv() {
                Err(TryRecvError::Empty) => {
                    self.folder_for = None;
                    return;
                }
                answer => {
                    let wanted = self.answers.take().map(|(wanted, _)| wanted);
                    self.folder_for = wanted;
                    self.take_folder(answer.ok().flatten());
                    context.request_repaint();
                }
            }
            return;
        }
        let Some(wanted) = self.folder_for.take() else {
            return;
        };
        let title = match wanted {
            FolderFor::NewProject => "Choose where the new project goes",
            FolderFor::OpenProject => "Choose the folder of a project",
        };
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_title(title)
            .set_can_create_directories(true)
            .set_parent(frame);
        let near = self
            .settings
            .recent()
            .first()
            .and_then(|root| root.parent());
        if let Some(near) = near {
            dialog = dialog.set_directory(near);
        }
        let choosing = dialog.pick_folder();
        let (tell, answers) = std::sync::mpsc::channel();
        let context = context.clone();
        std::thread::spawn(move || {
            let folder = pollster::block_on(choosing);
            let _ = tell.send(folder.map(|folder| folder.path().to_path_buf()));
            context.request_repaint();
        });
        self.answers = Some((wanted, answers));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    Save,
    GoOn,
    Stay,
}

fn what_is_lost(with_a_program: bool) -> String {
    let lost = "Without saving, they are lost.";
    if with_a_program {
        format!("{lost} {STILL_RUNS}")
    } else {
        lost.to_string()
    }
}

pub(crate) fn question(
    context: &Context,
    asks: &str,
    about: &str,
    answers: [&str; 3],
) -> Option<Answer> {
    let mut answer = None;
    let asked = modal(context, "question").show(context, |ui| {
        ui.set_width(look::of(ui.ctx()).sizes.question);
        ui.strong(asks);
        ui.label(about);
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            let kinds = [Answer::Save, Answer::GoOn, Answer::Stay];
            let answers = answers.into_iter().zip(kinds);
            for (words, kind) in answers.filter(|(words, _)| !words.is_empty()) {
                if ui.button(words).clicked() {
                    answer = Some(kind);
                }
            }
        });
    });
    answer.or(asked.should_close().then_some(Answer::Stay))
}

pub(crate) fn kept_in(folder: &Path) -> String {
    let folder = folder.file_name().unwrap_or_default();
    format!("{}/{}", play::KEPT_IN, folder.to_string_lossy())
}

fn playing(play: &Play) -> String {
    let keys = if play.has_the_keyboard() {
        "Shift+F1 gives the mouse back, Esc stops"
    } else {
        "Click it to play. Steps and most settings you change act at once"
    };
    format!("Playing {}. {keys}", play.file())
}

fn playing_apart(apart: &Apart) -> String {
    let file = apart.file();
    if apart.is_ending() {
        return format!("Ending {file}");
    }
    let who = match apart.by() {
        Author::Agent => "The agent started ",
        _ => "Playing ",
    };
    format!(
        "{who}{file} in its own window. The Stop button ends it. \
         Changes to the level show at the next Play"
    )
}

pub(crate) fn run(project: &mut OpenProject, deed: Deed) -> Result<Option<String>, String> {
    let file = project.file().clone();
    let commands = deed.edits.into_iter();
    let commands = commands.map(|edit| Command::new(&file, edit)).collect();
    project
        .run(Author::Person, &deed.name, commands)
        .map(|step| step.map(|step| step.name().to_string()))
        .map_err(|refusal| refusal.error.to_string())
}

impl eframe::App for EditorApp {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.show(ui);
        self.choose_folder(ui.ctx(), frame);
        if self.has_lost_its_graphics() {
            self.leave_without_graphics(ui.ctx());
        }
    }

    fn on_exit(&mut self) {
        self.link = None;
        if let Some(project) = &mut self.project {
            if self.leaving == Leaving::Yes || !project.has_unsaved_changes() {
                project.leave_unsaved_work();
            } else {
                project.keep_unsaved_work();
            }
        }
        self.file.keep(&self.seen);
        self.memory.save();
        self.terminals.end_all();
    }
}

impl Drop for EditorApp {
    fn drop(&mut self) {
        if std::thread::panicking()
            && let Some(project) = &mut self.project
        {
            project.keep_unsaved_work();
        }
    }
}
