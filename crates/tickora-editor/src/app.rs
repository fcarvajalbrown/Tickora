use std::collections::BTreeMap;
use std::path::Path;

use egui::accesskit::Role;
use egui::{
    Align, Button, Color32, Context, Frame, Id, Key, KeyboardShortcut, Layout as Flow, MenuBar,
    Modal, Modifiers, Panel as Bar, Rect, RichText, Ui, UiBuilder, ViewportCommand, pos2, vec2,
};
use egui_dock::{DockArea, DockState};
use tickora_app::pacing::TICK_RATE;
use tickora_core::path::AssetPath;
use tickora_project::{Author, Command, ObjectId};

use crate::apart::{self, Apart, Shown};
use crate::browser::Browser;
use crate::canvas::Graphics;
use crate::deeds::{self, Deed};
use crate::details::Details;
use crate::dock::{self, Panels};
use crate::fields::Target;
use crate::game::LinkedGame;
use crate::icons;
use crate::layout::{Layout, LayoutFile, WindowPlace};
use crate::look::{self, ThemeFile};
use crate::open::OpenProject;
use crate::outliner::Outliner;
use crate::panel::Panel;
use crate::play::{self, End, Play, seed_from_the_clock};
use crate::selection::Selection;
use crate::small::SmallPictures;
use crate::tools::{Group, Tool, Tools};
use crate::view::View;

const QUIET_BEFORE_SAVING: f64 = 0.5;
const SHIFT_COMMAND: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const UNDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
const REDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);
const COPY: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::D);
const DELETE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Delete);
const DROP: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::End);
const COPIED_ASIDE_CM: f64 = 10.0;
const LIT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::ALT, Key::Num4);
const UNLIT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::ALT, Key::Num3);
const PLAY: KeyboardShortcut = KeyboardShortcut::new(Modifiers::ALT, Key::P);
const PLAY_APART: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::ALT.plus(Modifiers::SHIFT), Key::P);
const UNSEEN: Shown = Shown::Unseen { ticks: 60 };
const STOP: KeyboardShortcut = KeyboardShortcut::new(Modifiers::SHIFT, Key::Escape);
const REDO_TOO: KeyboardShortcut = KeyboardShortcut::new(SHIFT_COMMAND, Key::Z);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Save,
    Undo,
    Redo,
    Copy,
    Delete,
    Drop,
    Play,
    PlayApart,
    Stop,
}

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

enum Said {
    Done(String),
    Failed(String),
}

pub struct EditorApp {
    context: Context,
    dock: DockState<Panel>,
    window: WindowPlace,
    file: LayoutFile,
    theme_problem: Option<String>,
    seen: Layout,
    changed_at: f64,
    view: View,
    outliner: Outliner,
    details: Details,
    browser: Browser,
    selection: Selection,
    tools: Tools,
    unlit_in: BTreeMap<AssetPath, bool>,
    project: Option<OpenProject>,
    said: Option<Said>,
    leaving: Leaving,
    opening: Option<AssetPath>,
    graphics: Option<Graphics>,
    game: Option<LinkedGame>,
    cannot_play: Option<String>,
    with_sound: bool,
    play: Option<Play>,
    apart: Option<Apart>,
    shown_apart: Shown,
    tray_widths: [f32; TRAYS.len()],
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
            selection: Selection::default(),
            tools: Tools::default(),
            unlit_in: BTreeMap::new(),
            project: None,
            said: None,
            leaving: Leaving::No,
            opening: None,
            graphics: None,
            game: None,
            cannot_play: None,
            with_sound: false,
            play: None,
            apart: None,
            shown_apart: UNSEEN,
            tray_widths: [0.0; TRAYS.len()],
        }
    }

    pub fn with_graphics(mut self, graphics: Graphics) -> EditorApp {
        let pictures = SmallPictures::with_graphics(graphics.device.clone());
        self.browser = Browser::with_pictures(pictures);
        self.graphics = Some(graphics.clone());
        self.view = View::with_graphics(graphics);
        self
    }

    pub fn with_game(mut self, game: Option<LinkedGame>) -> EditorApp {
        self.game = game;
        self.see_what_can_be_played();
        self
    }

    pub fn play_with_sound(&mut self) {
        self.with_sound = true;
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

    pub fn with_project(mut self, project: Option<OpenProject>) -> EditorApp {
        self.play = None;
        self.apart = None;
        self.project = project;
        self.see_what_can_be_played();
        self.browser.forget_project();
        self.view.forget_project();
        self.unlit_in.clear();
        self.forget_level();
        self
    }

    fn change_level_from(&mut self, before: AssetPath) {
        if let Some(project) = &self.project {
            self.view.change_level(before.clone(), project.file());
            self.unlit_in.insert(before, self.tools.unlit);
            let known = self.unlit_in.get(project.file());
            self.tools.unlit = known.copied().unwrap_or_default();
        }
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

    pub fn apart(&self) -> Option<&Apart> {
        self.apart.as_ref()
    }

    fn is_playing(&self) -> bool {
        self.play.is_some() || self.apart.is_some()
    }

    fn what_to_play(&mut self) -> Result<(&LinkedGame, &OpenProject), String> {
        if let Some(reason) = &self.cannot_play {
            return Err(reason.clone());
        }
        if self.is_playing() {
            return Err("The game is running".to_string());
        }
        let (Some(game), Some(project)) = (&self.game, &mut self.project) else {
            return Err("No project is open".to_string());
        };
        if !self.details.finish(project) {
            return Err("A setting is not finished".to_string());
        }
        Ok((game, project))
    }

    pub fn play_from(&mut self, seed: u64) -> Result<(), String> {
        let (graphics, with_sound) = (self.graphics.clone(), self.with_sound);
        let (game, project) = self.what_to_play()?;
        self.play = Some(Play::begin(game, project, graphics, seed, with_sound)?);
        Ok(())
    }

    pub fn play_apart_from(&mut self, seed: u64) -> Result<(), String> {
        let shown = self.shown_apart;
        let (game, project) = self.what_to_play()?;
        self.apart = Some(Apart::begin(game, project, seed, shown)?);
        Ok(())
    }

    fn stop(&mut self, end: End) {
        let Some(play) = self.play.take() else {
            return;
        };
        let play = play.stop(&self.context);
        self.tell_the_end(play.ticks(), play.folder(), end);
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
        self.apart = None;
        self.tell_the_end(ticks, &folder, end);
    }

    fn tell_the_end(&mut self, ticks: u64, folder: &Path, end: End) {
        let seconds = ticks as f64 / TICK_RATE as f64;
        let folder = folder.file_name().unwrap_or_default();
        let kept = format!("{}/{}", play::KEPT_IN, folder.to_string_lossy());
        self.said = Some(match end {
            End::Stopped => Said::Done(format!("Played for {seconds:.1} s, kept in {kept}")),
            End::Broken(reason) => Said::Failed(format!(
                "The game broke after {seconds:.1} s: {reason}. It is kept in {kept}"
            )),
        });
    }

    fn run_game(&mut self, context: &Context) {
        let asks = self.leaving == Leaving::Asking || self.opening.is_some();
        let Some(play) = &mut self.play else {
            return;
        };
        if asks {
            play.detach(context);
        }
        play.step(context);
        if let Some(end) = play.take_end() {
            self.stop(end);
        }
        context.request_repaint();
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
        self.run_game(ui.ctx());
        self.watch_apart(ui.ctx());
        let typed = self.shortcut(ui.ctx());
        let chosen = self.menus(ui);
        let pressed = self.toolbar(ui);
        if let Some(act) = typed.or(chosen).or(pressed) {
            self.act(act);
        }
        self.show_what_the_game_adds();
        self.status(ui);
        let style = look::of(ui.ctx()).dock(ui.style());
        self.view.begin();
        self.browser.begin();
        if let Some(play) = &mut self.play {
            play.begin_frame();
        }
        DockArea::new(&mut self.dock)
            .style(style)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_inside(
                ui,
                &mut Panels {
                    view: &mut self.view,
                    outliner: &mut self.outliner,
                    details: &mut self.details,
                    browser: &mut self.browser,
                    selection: &mut self.selection,
                    tools: &self.tools,
                    project: self.project.as_ref(),
                    play: self.play.as_mut(),
                },
            );
        if let Some(play) = &mut self.play {
            play.end_frame(ui.ctx());
        }
        self.view.end(ui.ctx(), &mut self.selection);
        if !self.view.is_placing() {
            self.browser.show_carried(ui.ctx());
        }
        self.settle(ui.ctx());
        self.change_level(ui.ctx());
        self.leave(ui.ctx());
        self.watch_window(ui.ctx());
        self.keep_layout(ui.ctx());
    }

    fn show_what_the_game_adds(&mut self) {
        if let (Some(game), Some(project), None) =
            (&self.game, &mut self.project, &self.cannot_play)
        {
            project.add(|source| game.adds(source));
            let is_new = !self.unlit_in.contains_key(project.file());
            if is_new && project.is_too_dark() {
                self.tools.unlit = true;
                let lit = self.context.format_shortcut(&LIT);
                self.said = Some(Said::Done(format!(
                    "This level is dark, so it opens without its lights. {lit} shows them"
                )));
            }
            if is_new {
                self.unlit_in
                    .insert(project.file().clone(), self.tools.unlit);
            }
        }
    }

    fn settle(&mut self, context: &Context) {
        let Some(project) = &mut self.project else {
            return;
        };
        let before = (project.revision(), project.previews());
        self.details.end(context, project);
        if project.revision() != before.0 {
            self.said = None;
        }
        if let Some(deed) = self.view.take_deed() {
            self.said = run(project, deed).err().map(Said::Failed);
        }
        if let Some(reason) = self.view.take_refusal() {
            self.said = Some(Said::Failed(reason));
        }
        let shown = match self.view.dragged() {
            Some(edits) => Some(edits).filter(|edits| !edits.is_empty()),
            None => self.details.preview(),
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

    fn choose_tool(&mut self, context: &Context) {
        context.input_mut(|input| {
            for tool in Tool::ALL {
                if input.consume_key(Modifiers::NONE, tool.key()) {
                    self.tools.tool = tool;
                }
            }
            if input.consume_key(Modifiers::NONE, Key::G) {
                self.tools.icons = !self.tools.icons;
            }
            if input.consume_shortcut(&LIT) {
                self.tools.unlit = false;
            }
            if input.consume_shortcut(&UNLIT) {
                self.tools.unlit = true;
            }
        });
    }

    fn shortcut(&mut self, context: &Context) -> Option<Act> {
        let busy = self.view.flying_speed().is_some() || self.view.is_dragging();
        if self.leaving == Leaving::Asking || self.opening.is_some() || busy {
            return None;
        }
        let writing = context.text_edit_focused();
        let playing = self.is_playing();
        let in_browser = self.browser.has_keyboard();
        if !writing && !in_browser && self.project.is_some() {
            self.choose_tool(context);
        }
        context.input_mut(|input| {
            if input.consume_shortcut(&SAVE) {
                Some(Act::Save)
            } else if playing && input.consume_shortcut(&STOP) {
                Some(Act::Stop)
            } else if !playing && input.consume_shortcut(&PLAY_APART) {
                Some(Act::PlayApart)
            } else if !playing && input.consume_shortcut(&PLAY) {
                Some(Act::Play)
            } else if writing {
                None
            } else if input.consume_shortcut(&REDO_TOO) || input.consume_shortcut(&REDO) {
                Some(Act::Redo)
            } else if input.consume_shortcut(&UNDO) {
                Some(Act::Undo)
            } else if in_browser {
                None
            } else if input.consume_shortcut(&COPY) {
                Some(Act::Copy)
            } else if input.consume_shortcut(&DELETE) {
                Some(Act::Delete)
            } else if input.consume_shortcut(&DROP) {
                Some(Act::Drop)
            } else {
                None
            }
        })
    }

    fn act(&mut self, act: Act) -> bool {
        match act {
            Act::Play | Act::PlayApart => {
                let seed = seed_from_the_clock();
                let begun = match act {
                    Act::Play => self.play_from(seed),
                    _ => self.play_apart_from(seed),
                };
                self.said = begun.err().map(Said::Failed);
                return self.said.is_none();
            }
            Act::Stop => {
                self.stop(End::Stopped);
                if let Some(apart) = &mut self.apart {
                    apart.ask_to_end();
                }
                return true;
            }
            _ => {}
        }
        let Some(project) = &mut self.project else {
            return false;
        };
        self.details.forget_refusal();
        if !self.details.finish(project) {
            return false;
        }
        let before = project.file().clone();
        let said = match act {
            Act::Save => match project.save() {
                Ok(files) => files.first().map(|first| match files.len() {
                    1 => Said::Done(format!("Saved {first}")),
                    count => Said::Done(format!("Saved {count} files")),
                }),
                Err(reason) => Some(Said::Failed(reason)),
            },
            Act::Undo => project
                .undo()
                .map(|step| Said::Done(format!("Undone: {}", step.name()))),
            Act::Redo => project
                .redo()
                .map(|step| Said::Done(format!("Done again: {}", step.name()))),
            Act::Play | Act::PlayApart | Act::Stop => None,
            Act::Copy | Act::Delete | Act::Drop => {
                let Some(level) = project.level() else {
                    return false;
                };
                let objects = deeds::chosen(&self.selection, level);
                if objects.is_empty() {
                    return false;
                }
                let mut selection = self.selection.clone();
                let deed = match act {
                    Act::Copy => {
                        let place = self.tools.place;
                        let aside = if place.on {
                            place.step
                        } else {
                            COPIED_ASIDE_CM
                        };
                        let (deed, copies) = deeds::copy(&objects, level, aside);
                        selection = copies;
                        Ok(deed)
                    }
                    Act::Delete => Ok(deeds::delete(&objects)),
                    _ => deeds::drop_to_floor(&objects, project),
                };
                match deed.and_then(|deed| run(project, deed)) {
                    Ok(done) => {
                        self.selection = selection;
                        done.map(Said::Done)
                    }
                    Err(reason) => Some(Said::Failed(reason)),
                }
            }
        };
        let is_another = *project.file() != before;
        self.said = said;
        if is_another {
            self.change_level_from(before);
        }
        !matches!(self.said, Some(Said::Failed(_)))
    }

    fn can(&self, act: Act) -> Result<String, &str> {
        let project = self.project.as_ref().ok_or("No project is open")?;
        let changing = self.details.is_changing();
        match act {
            Act::Play | Act::PlayApart if self.is_playing() => Err("The game is running"),
            Act::Play | Act::PlayApart => match (&self.cannot_play, act) {
                (Some(reason), _) => Err(reason),
                (None, Act::Play) => Ok("Play the level as it is now".to_string()),
                (None, _) => Ok("Play the level as it is now in a window of its own".to_string()),
            },
            Act::Stop if self.apart.as_ref().is_some_and(Apart::is_ending) => {
                Err("The game is ending")
            }
            Act::Stop if self.is_playing() => Ok("Stop the game".to_string()),
            Act::Stop => Err("The game is not running"),
            Act::Save if changing || project.has_unsaved_changes() => Ok("Save".to_string()),
            Act::Save => Err("Everything is saved"),
            Act::Undo if changing => Ok("Undo".to_string()),
            Act::Undo => match project.project().done().next_back() {
                Some(step) => Ok(format!("Undo: {}", step.name())),
                None => Err("There is nothing to undo"),
            },
            Act::Redo => match project.project().undone().next() {
                Some(step) => Ok(format!("Redo: {}", step.name())),
                None => Err("There is nothing to redo"),
            },
            Act::Copy | Act::Delete | Act::Drop => {
                let level = project.level().ok_or("No level is open")?;
                match self.selection.objects(level).next() {
                    Some(_) => Ok(name(act).to_string()),
                    None => Err("Nothing is selected"),
                }
            }
        }
    }

    fn button(&self, ui: &mut Ui, act: Act, in_menu: bool) -> bool {
        let keys = match act {
            Act::Save => SAVE,
            Act::Undo => UNDO,
            Act::Redo => REDO,
            Act::Copy => COPY,
            Act::Delete => DELETE,
            Act::Drop => DROP,
            Act::Play => PLAY,
            Act::PlayApart => PLAY_APART,
            Act::Stop => STOP,
        };
        let keys = ui.ctx().format_shortcut(&keys);
        let can = self.can(act);
        let button = match icon(act).filter(|_| !in_menu) {
            Some(icon) => icons::button(ui, icon),
            None => Button::new(name(act)).shortcut_text(keys.clone()),
        };
        let response = ui.add_enabled(can.is_ok(), button);
        icons::name(ui, &response, name(act));
        match can {
            Ok(about) => response.on_hover_text(format!("{about} ({keys})")),
            Err(reason) => response.on_disabled_hover_text(reason),
        }
        .clicked()
    }

    fn menus(&mut self, ui: &mut Ui) -> Option<Act> {
        let mut chosen = None;
        let look = look::of(ui.ctx());
        Bar::top("menus")
            .exact_size(look.sizes.menu)
            .show_separator_line(false)
            .frame(look.bar(look.colors.bar))
            .show(ui, |ui| {
                MenuBar::new().ui(ui, |ui| {
                    ui.menu_button("File", |ui| {
                        if self.button(ui, Act::Save, true) {
                            chosen = Some(Act::Save);
                        }
                        ui.separator();
                        if ui.button("Exit").clicked() {
                            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                        }
                    });
                    ui.menu_button("Edit", |ui| {
                        for act in [Act::Undo, Act::Redo] {
                            if self.button(ui, act, true) {
                                chosen = Some(act);
                            }
                        }
                        ui.separator();
                        for act in [Act::Copy, Act::Delete, Act::Drop] {
                            if self.button(ui, act, true) {
                                chosen = Some(act);
                            }
                        }
                    });
                    ui.menu_button("Window", |ui| self.window_menu(ui));
                    ui.menu_button("Help", |ui| {
                        ui.label(concat!("Tickora ", env!("CARGO_PKG_VERSION")));
                    });
                });
            });
        chosen
    }

    fn leave(&mut self, context: &Context) {
        let wants_to = context.input(|input| input.viewport().close_requested());
        if wants_to && self.leaving != Leaving::Yes {
            let unsaved = match &mut self.project {
                Some(project) => !self.details.finish(project) || project.has_unsaved_changes(),
                None => false,
            };
            if !unsaved {
                return;
            }
            context.send_viewport_cmd(ViewportCommand::CancelClose);
            self.leaving = Leaving::Asking;
        }
        if self.leaving != Leaving::Asking {
            return;
        }
        let save = "Save the changes before leaving?";
        let answer = question(
            context,
            save,
            "Without saving, they are lost.",
            ["Save and Leave", "Leave Without Saving", "Stay"],
        );
        let next = match answer {
            None => Leaving::Asking,
            Some(Answer::Save) if self.act(Act::Save) => Leaving::Yes,
            Some(Answer::GoOn) => Leaving::Yes,
            Some(Answer::Save | Answer::Stay) => Leaving::No,
        };
        self.leaving = next;
        if next == Leaving::Yes {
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
            Some(Answer::Save) => self.act(Act::Save),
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

    fn tray(&mut self, ui: &mut Ui, tray: Tray) -> Option<Act> {
        let acts: &[Act] = match tray {
            Tray::File => &[Act::Save],
            Tray::History => &[Act::Undo, Act::Redo],
            Tray::Tools(group) => {
                self.tools.show(ui, group);
                &[]
            }
            Tray::Play => &[Act::Play, Act::PlayApart, Act::Stop],
        };
        let mut pressed = None;
        for act in acts {
            if self.button(ui, *act, false) {
                pressed = Some(*act);
            }
        }
        pressed
    }

    fn toolbar(&mut self, ui: &mut Ui) -> Option<Act> {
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
                        pressed = self.tray(&mut inside, TRAYS[*tray]).or(pressed);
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
        let look = look::of(ui.ctx());
        Bar::bottom("status")
            .exact_size(look.sizes.status)
            .show_separator_line(false)
            .frame(look.bar(look.colors.bar))
            .show(ui, |ui| {
                ui.with_layout(Flow::left_to_right(Align::Center), |ui| {
                    let warn = ui.visuals().warn_fg_color;
                    let mut warnings = self.warnings();
                    let mut problems = [self.theme_problem.as_deref(), self.file.problem()]
                        .into_iter()
                        .flatten();
                    if let Some(message) = self.message(warn) {
                        ui.label(message);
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
                });
            });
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
        if let Some(reason) = self.details.refused() {
            return Some(RichText::new(format!("Not changed: {reason}")).color(warn));
        }
        match &self.said {
            Some(Said::Failed(reason)) => Some(RichText::new(reason).color(warn)),
            _ if let Some(play) = &self.play => Some(RichText::new(playing(play)).weak()),
            _ if let Some(apart) = &self.apart => Some(RichText::new(playing_apart(apart)).weak()),
            Some(Said::Done(what)) => says.or(Some(RichText::new(what).weak())),
            None => says,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Save,
    GoOn,
    Stay,
}

fn question(context: &Context, asks: &str, about: &str, answers: [&str; 3]) -> Option<Answer> {
    let mut answer = None;
    let asked = Modal::new(Id::unique("question")).show(context, |ui| {
        ui.set_width(look::of(ui.ctx()).sizes.question);
        ui.strong(asks);
        ui.label(about);
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            let kinds = [Answer::Save, Answer::GoOn, Answer::Stay];
            for (words, kind) in answers.into_iter().zip(kinds) {
                if ui.button(words).clicked() {
                    answer = Some(kind);
                }
            }
        });
    });
    answer.or(asked.should_close().then_some(Answer::Stay))
}

fn playing(play: &Play) -> String {
    let keys = if play.has_the_keyboard() {
        "Shift+F1 gives the mouse back, Shift+Esc stops"
    } else {
        "Click it to play. Changes to the level show at the next Play"
    };
    format!("Playing {}. {keys}", play.file())
}

fn playing_apart(apart: &Apart) -> String {
    let file = apart.file();
    if apart.is_ending() {
        return format!("Ending {file}");
    }
    format!(
        "Playing {file} in its own window. Shift+Esc here stops it. \
         Changes to the level show at the next Play"
    )
}

fn name(act: Act) -> &'static str {
    match act {
        Act::Save => "Save",
        Act::Undo => "Undo",
        Act::Redo => "Redo",
        Act::Copy => "Copy",
        Act::Delete => "Delete",
        Act::Drop => "Drop to Floor",
        Act::Play => "Play",
        Act::PlayApart => "Play in Window",
        Act::Stop => "Stop",
    }
}

fn icon(act: Act) -> Option<&'static str> {
    match act {
        Act::Save => Some(icons::SAVE),
        Act::Undo => Some(icons::UNDO),
        Act::Redo => Some(icons::REDO),
        Act::Play => Some(icons::PLAY),
        Act::PlayApart => Some(icons::PLAY_APART),
        Act::Stop => Some(icons::STOP),
        Act::Copy | Act::Delete | Act::Drop => None,
    }
}

fn run(project: &mut OpenProject, deed: Deed) -> Result<Option<String>, String> {
    let file = project.file().clone();
    let commands = deed.edits.into_iter();
    let commands = commands.map(|edit| Command::new(&file, edit)).collect();
    project
        .run(Author::Person, &deed.name, commands)
        .map(|step| step.map(|step| step.name().to_string()))
        .map_err(|refusal| refusal.error.to_string())
}

impl eframe::App for EditorApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }

    fn on_exit(&mut self) {
        self.file.keep(&self.seen);
    }
}
