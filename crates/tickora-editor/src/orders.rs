use std::path::PathBuf;

use egui::{Context, OpenUrl, Popup, ViewportCommand};
use tickora_core::path::AssetPath;
use tickora_link::ManyDeletes;
use tickora_project::{
    Author, Backup, COPIED_ASIDE_CM, NewLevel, Object, ObjectId, Value, copied_level, new_level,
};

use crate::acts::Act;
use crate::app::{EditorApp, Said, finished};
use crate::clip;
use crate::deeds::{self, Deed};
use crate::fields::Target;
use crate::light::Light;
use crate::linked::named;
use crate::look::ThemeFile;
use crate::moves::MouseStyle;
use crate::naming::Naming;
use crate::open::OpenProject;
use crate::outside::also_undone;
use crate::panel::Panel;
use crate::placing;
use crate::selection::Selection;
use crate::shades::Shade;
use crate::tools::Tool;
use crate::windows::Window;

const FRAMES_A_PASTE_MAY_TAKE: u64 = 30;
const NO_PROJECT: &str = "No project is open";
pub(crate) const GAME_FILLS_THE_VIEW: &str = "The game fills the view until it stops";
const NOTHING_SELECTED: &str = "Nothing is selected";

#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Act(Act),
    Open(PathBuf),
    Forget(PathBuf),
    Level(AssetPath),
    Add {
        kind: String,
        file: Option<AssetPath>,
    },
    Mouse(MouseStyle),
    Look(String),
    AgentDeletes(ManyDeletes),
    Visit(&'static str),
    CopyText(String),
    BringBack(Backup),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderFor {
    NewProject,
    OpenProject,
}

fn mesh(object: &Object) -> Option<&str> {
    match object
        .settings()
        .written()
        .find(|(name, _)| *name == "mesh")
    {
        Some((_, Value::Text(file))) => Some(file),
        _ => None,
    }
}

impl EditorApp {
    pub(crate) fn follow(&mut self, context: &Context, order: Order) {
        match order {
            Order::Act(act) => {
                self.act(context, act);
            }
            Order::Open(root) => self.wish_project(root),
            Order::Forget(root) => self.settings.forget(&root),
            Order::Level(file) => self.wish_level(file),
            Order::Add { kind, file } => self.add(&kind, file.as_ref()),
            Order::Mouse(style) => {
                self.tools.mouse = style;
                self.settings.change(|settings| settings.mouse = style);
            }
            Order::Look(name) => {
                if let Ok(theme) = ThemeFile::named(&name) {
                    theme.look().clone().apply(context);
                    self.settings.change(|settings| settings.look = Some(name));
                }
            }
            Order::AgentDeletes(many) => {
                self.guard.many = many;
                self.settings
                    .change(|settings| settings.agent_deletes = many);
            }
            Order::Visit(address) => context.open_url(OpenUrl::new_tab(address)),
            Order::CopyText(text) => context.copy_text(text),
            Order::BringBack(backup) => self.ask_to_bring_back(backup),
        }
        context.request_repaint();
    }

    fn chosen(&self) -> Vec<Object> {
        let level = self.project.as_ref().and_then(OpenProject::level);
        level.map_or_else(Vec::new, |level| deeds::chosen(&self.selection, level))
    }

    fn fail(&mut self, reason: impl Into<String>) -> bool {
        self.said = Some(Said::Failed(reason.into()));
        false
    }

    fn does(&mut self, deed: Result<Deed, String>, selection: Option<Selection>) -> bool {
        let Some(project) = &mut self.project else {
            return false;
        };
        match deed.and_then(|deed| crate::app::run(project, deed)) {
            Ok(done) => {
                self.said = done.map(Said::Done);
                if let Some(selection) = selection {
                    self.selection = selection;
                }
                true
            }
            Err(reason) => self.fail(reason),
        }
    }

    fn step_cm(&self) -> f64 {
        let place = self.tools.place;
        if place.on {
            place.step
        } else {
            COPIED_ASIDE_CM
        }
    }

    pub(crate) fn finish_details(&mut self) -> bool {
        self.details.forget_refusal();
        match &mut self.project {
            Some(project) => finished(
                &mut self.details,
                &mut self.material,
                &mut self.carried,
                &mut self.graph,
                project,
            ),
            None => true,
        }
    }

    pub(crate) fn act(&mut self, context: &Context, act: Act) -> bool {
        if self.can(act).is_err() || !self.finish_details() {
            return false;
        }
        match act {
            Act::NewProject => self.begin_a_project(),
            Act::OpenProject => self.folder_for = Some(FolderFor::OpenProject),
            Act::NewLevel => self.naming = Some(Naming::new_level()),
            Act::SaveAs => {
                let level = self.project.as_ref().and_then(OpenProject::level);
                self.naming = level.map(|level| Naming::save_as(&level.name));
            }
            Act::Backups => {
                self.list_backups();
                self.dialog = Some(Window::Backups);
            }
            Act::TakeBackDropped => return self.take_back_dropped_files(),
            Act::Exit => context.send_viewport_cmd(ViewportCommand::Close),
            Act::Save => return self.save(),
            Act::Play => return self.start_the_game(),
            Act::PlayApart => return self.start_the_game_apart(),
            Act::Stop => self.stop_the_game(),
            Act::Undo | Act::Redo | Act::RedoToo => self.go_in_history(act),
            Act::Copy => return self.copy(context),
            Act::Cut => {
                let objects = self.chosen();
                return self.copy(context) && {
                    let mut deed = deeds::delete(&objects);
                    deed.name = deeds::named("Cut", &objects);
                    self.does(Ok(deed), None)
                };
            }
            Act::Paste | Act::PasteHere => {
                let here = if act == Act::PasteHere {
                    self.here()
                } else {
                    None
                };
                self.paste_at = here.map(|here| (here, context.cumulative_pass_nr()));
                context.send_viewport_cmd(ViewportCommand::RequestPaste);
            }
            Act::Duplicate => {
                let objects = self.chosen();
                if let Some(project) = &self.project
                    && let Some(level) = project.level()
                {
                    let kinds = project.project().kinds();
                    let (deed, copies) = deeds::copy(&objects, level, kinds, self.step_cm());
                    return self.does(Ok(deed), Some(copies));
                }
            }
            Act::Delete => return self.does(Ok(deeds::delete(&self.chosen())), None),
            Act::Drop => {
                if let Some(project) = &self.project {
                    let deed = deeds::drop_to_floor(&self.chosen(), project);
                    return self.does(deed, None);
                }
            }
            Act::SnapToGrid => {
                let deed = deeds::snap(&self.chosen(), self.tools.place.step);
                return self.does(deed, None);
            }
            Act::ResetShape => {
                if let Some(project) = &self.project {
                    let deed = deeds::reset_shape(&self.chosen(), project.project().kinds());
                    return self.does(Ok(deed), None);
                }
            }
            Act::Rename => {
                self.open(Panel::Details);
                self.bring_forward(Panel::Details);
                self.selection = Selection::only(self.selection.main().cloned());
                if let Some(target) = self.selection.main() {
                    self.details.rename(context, target);
                }
            }
            Act::SelectAll => self.select_where(|_, _| true),
            Act::SelectNothing => self.selection = Selection::default(),
            Act::SelectKind => self.select_where(|main, object| main.kind() == object.kind()),
            Act::SelectMesh => self.select_where(|main, object| mesh(main) == mesh(object)),
            Act::GoTo => {
                let ids: Vec<ObjectId> = self.chosen().iter().map(|it| it.id().clone()).collect();
                if let Some(project) = &self.project {
                    self.view.frame(project, &ids);
                }
            }
            Act::Hide => {
                let ids: Vec<ObjectId> = self.chosen().iter().map(|it| it.id().clone()).collect();
                self.turn_eye(ids, true);
            }
            Act::ShowAll => {
                if let Some(project) = &mut self.project {
                    project.show_everything();
                }
            }
            Act::BakeLight => return self.bake_the_light(context),
            Act::Browse => {
                let objects = self.chosen();
                if let Some(file) = objects.last().and_then(mesh) {
                    self.browser.reveal(&format!("assets/{file}"));
                    self.open(Panel::ContentBrowser);
                    self.bring_forward(Panel::ContentBrowser);
                }
            }
            Act::MoveTool => self.tools.tool = Tool::Move,
            Act::TurnTool => self.tools.tool = Tool::Turn,
            Act::SizeTool => self.tools.tool = Tool::Size,
            Act::Lit
            | Act::Unlit
            | Act::Wireframe
            | Act::LitWireframe
            | Act::Triangles
            | Act::LightOnly
            | Act::Culling
            | Act::Cost => {
                self.tools.shade = Shade::of(act).unwrap_or_default().or_lit();
            }
            Act::Collision | Act::Triggers | Act::Senses | Act::Minds | Act::OneMind => {
                if let Some(on) = self.tools.marks.switch(act) {
                    *on = !*on;
                }
            }
            Act::Grid => self.tools.grid = !self.tools.grid,
            Act::Icons => self.tools.icons = !self.tools.icons,
            Act::Preferences => self.dialog = Some(Window::Preferences),
            Act::Keys => self.dialog = Some(Window::Keys),
            Act::About => self.dialog = Some(Window::About),
        }
        true
    }

    pub(crate) fn save(&mut self) -> bool {
        if !self.finish_details() {
            return false;
        }
        self.safety.undone_is_kept = false;
        self.read_files_again(true);
        let is_kept = self.safety.undone_is_kept;
        if self.safety.is_asking() {
            return false;
        }
        let Some(project) = &mut self.project else {
            return false;
        };
        match project.save() {
            Ok(files) => {
                let saved = files.first().map(|first| match files.len() {
                    1 => format!("Saved {first}"),
                    count => format!("Saved {count} files"),
                });
                let saved = saved.map(|words| Said::Done(also_undone(words, is_kept)));
                self.said = saved.or_else(|| self.says_undone_is_kept());
                true
            }
            Err(reason) => self.fail(reason),
        }
    }

    fn go_in_history(&mut self, act: Act) {
        let Some(project) = &mut self.project else {
            return;
        };
        let before = project.file().clone();
        self.said = if act == Act::Undo {
            let step = project.undo();
            step.map(|step| Said::Done(format!("Undone: {}", named(step))))
        } else {
            let step = project.redo();
            step.map(|step| Said::Done(format!("Done again: {}", named(step))))
        };
        if *project.file() != before {
            self.change_level_from(before);
        }
    }

    fn copy(&mut self, context: &Context) -> bool {
        let Some(project) = &self.project else {
            return false;
        };
        let objects = self.chosen();
        match clip::text(&objects, project.project().kinds()) {
            Ok(text) => {
                context.copy_text(text);
                self.said = Some(Said::Done(deeds::named("Copied", &objects)));
                true
            }
            Err(reason) => self.fail(reason),
        }
    }

    pub(crate) fn paste(&mut self, context: &Context, text: &str) -> bool {
        let now = context.cumulative_pass_nr();
        let asked = self.paste_at.take();
        let asked = asked.filter(|(_, then)| now.saturating_sub(*then) < FRAMES_A_PASTE_MAY_TAKE);
        let here = asked.map(|(here, _)| here);
        let Some(project) = self.project.as_ref() else {
            return false;
        };
        let snap = self.tools.place;
        let made = clip::read(text, project.project().kinds())
            .and_then(|objects| clip::paste(&objects, project, here, self.step_cm(), snap));
        match made {
            Ok((deed, selection)) => self.does(Ok(deed), Some(selection)),
            Err(reason) => self.fail(reason),
        }
    }

    fn here(&mut self) -> Option<tickora_level::Surface> {
        self.place.take().or_else(|| self.view.surface_ahead())
    }

    fn add(&mut self, kind: &str, file: Option<&AssetPath>) {
        if !self.finish_details() {
            return;
        }
        let (Some(here), Some(project)) = (self.here(), &self.project) else {
            self.fail("Open the Viewport to add something to the level");
            return;
        };
        match placing::add(kind, file, project, here, self.tools.place) {
            Ok((deed, id)) => {
                self.does(Ok(deed), Some(Selection::of([id])));
            }
            Err(reason) => {
                self.fail(reason);
            }
        }
    }

    fn select_where(&mut self, is_wanted: impl Fn(&Object, &Object) -> bool) {
        let Some(project) = &self.project else {
            return;
        };
        let Some(level) = project.level() else {
            return;
        };
        let main = match self.selection.main() {
            Some(Target::Object(id)) => level.object(id),
            _ => None,
        };
        let seen = level
            .objects()
            .filter(|object| !project.is_hidden(object.id()));
        let ids = seen.filter(|object| is_wanted(main.unwrap_or(object), object));
        let mut ids: Vec<ObjectId> = ids.map(|object| object.id().clone()).collect();
        if let Some(main) = main
            && let Some(at) = ids.iter().position(|id| id == main.id())
        {
            let main = ids.remove(at);
            ids.push(main);
        }
        self.selection = Selection::of(ids);
    }

    pub(crate) fn turn_eye(&mut self, ids: Vec<ObjectId>, hide: bool) {
        let Some(project) = &mut self.project else {
            return;
        };
        if hide {
            self.selection.let_go(&ids);
            project.hide(ids);
        } else {
            project.show(&ids);
        }
    }

    pub(crate) fn name_level(&mut self, naming: &Naming) -> Result<(), String> {
        let project = self.project.as_mut().ok_or(NO_PROJECT)?;
        let before = project.file().clone();
        let NewLevel {
            file,
            step,
            commands,
        } = if naming.is_a_copy() {
            copied_level(project.project(), &before, naming.name())?
        } else {
            new_level(project.project(), naming.name())?
        };
        project
            .run(Author::Person, &step, commands)
            .map_err(|refusal| refusal.to_string())?;
        project.show_level(&file)?;
        let saved = if naming.is_a_copy() {
            project.save_level(&file)
        } else {
            Ok(())
        };
        self.change_level_from(before);
        self.said = Some(match saved {
            Ok(()) if naming.is_a_copy() => Said::Done(format!("Saved {file}")),
            Ok(()) => Said::Done(format!("{file} is new and not saved yet")),
            Err(reason) => Said::Failed(reason),
        });
        Ok(())
    }

    pub(crate) fn is_on(&self, act: Act) -> Option<bool> {
        if let Some(shade) = Shade::of(act) {
            return Some(self.tools.shade == shade);
        }
        match act {
            Act::Collision => Some(self.tools.marks.collision),
            Act::Triggers => Some(self.tools.marks.triggers),
            Act::Senses => Some(self.tools.marks.senses),
            Act::Minds => Some(self.tools.marks.minds),
            Act::OneMind => Some(self.tools.marks.one_mind),
            Act::Grid => Some(self.tools.grid),
            Act::Icons => Some(self.tools.icons),
            Act::MoveTool => Some(self.tools.tool == Tool::Move),
            Act::TurnTool => Some(self.tools.tool == Tool::Turn),
            Act::SizeTool => Some(self.tools.tool == Tool::Size),
            _ => None,
        }
    }

    pub(crate) fn can(&self, act: Act) -> Result<String, &str> {
        use crate::acts::Needs;
        let known = act.known();
        let fine = Ok(known.about.to_string());
        if known.needs == Needs::Nothing {
            return fine;
        }
        let project = self.project.as_ref().ok_or(NO_PROJECT)?;
        match act {
            Act::NewLevel => return fine,
            Act::Backups if project.backups().is_none() => {
                return Err("This editor keeps no backups");
            }
            Act::Backups => return fine,
            Act::TakeBackDropped if !self.dropping.can_take_back() => {
                return Err("No files were dropped since the project was opened");
            }
            Act::TakeBackDropped => return fine,
            Act::Play | Act::PlayApart if self.is_playing() => return Err("The game is running"),
            Act::Play | Act::PlayApart => return self.cannot_play.as_deref().map_or(fine, Err),
            Act::Stop if self.is_ending_apart() => return Err("The game is ending"),
            Act::Stop if !self.is_playing() => return Err("The game is not running"),
            Act::Stop => return fine,
            _ if act.changes_the_view() && !act.is_for_the_game() && self.play.is_some() => {
                return Err(GAME_FILLS_THE_VIEW);
            }
            _ => {}
        }
        let level = project.level().ok_or("No level is open")?;
        if known.needs == Needs::Objects && self.selection.objects(level).next().is_none() {
            return Err(NOTHING_SELECTED);
        }
        let changing = self.details.is_changing();
        match act {
            Act::Save if !changing && !project.has_unsaved_changes() => Err("Everything is saved"),
            Act::Undo if changing => Ok("Undo".to_string()),
            Act::Undo => match project.project().done().next_back() {
                Some(step) => Ok(format!("Undo: {}", named(step))),
                None => Err("There is nothing to undo"),
            },
            Act::Redo | Act::RedoToo => match project.project().undone().next() {
                Some(step) => Ok(format!("Redo: {}", named(step))),
                None => Err("There is nothing to redo"),
            },
            Act::BakeLight if project.is_baking() => Err("The light is being baked"),
            Act::BakeLight if *project.light_now() == Light::NoBox => {
                Err("There is no light box: add one and lay it around a room")
            }
            Act::ShowAll if !project.hides_something() => Err("Nothing is hidden"),
            Act::SelectAll if level.objects().len() == 0 => Err("This level is empty"),
            Act::Browse | Act::SelectMesh => {
                let main = self.selection.objects(level).next_back();
                main.and_then(mesh).map_or(Err("It has no model"), |_| fine)
            }
            _ => fine,
        }
    }

    pub(crate) fn escape_is_free(&self, context: &Context) -> bool {
        !Popup::is_any_open(context)
            && !self.details.is_in_use()
            && self.dialog.is_none()
            && self.naming.is_none()
            && self.making.is_none()
    }
}
