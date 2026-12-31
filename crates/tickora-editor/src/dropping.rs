use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

use egui::{Align2, Context, Event, FontId, Id, LayerId, Order, Pos2, StrokeKind};
use tickora_assets::made_by_blender;
use tickora_core::path::AssetPath;
use tickora_level::LevelView;
use tickora_project::ObjectId;

use crate::app::{Answer, EditorApp, Said, question, run};
use crate::arriving::{Arrived, Clashing, Kind, Plan, plan};
use crate::backups::shortened;
use crate::blender::{Blender, News, State};
use crate::content::ContentFile;
use crate::look;
use crate::open::OpenProject;
use crate::placing::{Carried, Placing};
use crate::selection::Selection;
use crate::sight::Sight;

const SECONDS_FOR_THE_MOUSE: f64 = 0.4;
const SECONDS_TO_BE_READ: f64 = 30.0;
const PIXELS_BETWEEN: f32 = 90.0;
const LOOKS_EVERY: Duration = Duration::from_millis(50);
const PLAYING: &str = "Files can be dropped once the game has ended";
const WAY_BACK: &str = "File > Take Back Dropped Files undoes it";

struct Dropped {
    files: Vec<PathBuf>,
    since: f64,
}

#[derive(Clone, Copy)]
struct Spot {
    at: Pos2,
    sight: Sight,
}

struct Asked {
    plan: Plan,
    clashes: Vec<AssetPath>,
    spot: Option<Spot>,
}

struct Copying {
    answer: Receiver<Result<Arrived, String>>,
    spot: Option<Spot>,
    refused: Vec<String>,
}

struct ToPlace {
    file: AssetPath,
    source: Option<AssetPath>,
    spot: Spot,
    until: f64,
}

#[derive(Default)]
pub(crate) struct Dropping {
    dropped: Option<Dropped>,
    asked: Option<Asked>,
    copying: Option<Copying>,
    to_place: Vec<ToPlace>,
    placed: Vec<ObjectId>,
    last: Option<Arrived>,
    reveals: Option<AssetPath>,
    pub blender: Blender,
}

impl Dropping {
    pub fn is_asking(&self) -> bool {
        self.asked.is_some()
    }

    pub fn can_take_back(&self) -> bool {
        self.last.as_ref().is_some_and(|last| last.count() > 0)
    }

    pub fn is_busy(&self) -> bool {
        self.dropped.is_some()
            || self.copying.is_some()
            || !self.to_place.is_empty()
            || self.blender.is_working()
    }

    pub fn forget_project(&mut self) {
        self.blender.forget_project();
        let blender = std::mem::take(&mut self.blender);
        *self = Dropping {
            blender,
            ..Dropping::default()
        };
    }
}

fn moved_to(context: &Context) -> Option<Pos2> {
    context.input(|input| {
        input.events.iter().rev().find_map(|event| match event {
            Event::PointerMoved(at) => Some(*at),
            _ => None,
        })
    })
}

fn is_read(project: &OpenProject, file: &AssetPath) -> bool {
    let path = project.folder().root().join(file.as_str());
    let Ok(about) = std::fs::metadata(&path) else {
        return false;
    };
    let mut known = project.assets().files().iter();
    known
        .any(|it| it.path == path && it.bytes == about.len() && it.changed == about.modified().ok())
}

fn counted(count: usize) -> String {
    match count {
        1 => "1 file".to_string(),
        count => format!("{count} files"),
    }
}

impl EditorApp {
    pub fn drop_files(&mut self, files: Vec<PathBuf>) {
        if files.is_empty() {
            return;
        }
        let since = self.context.input(|input| input.time);
        let dropped = self.dropping.dropped.get_or_insert(Dropped {
            files: Vec::new(),
            since,
        });
        dropped.files.extend(files);
        dropped.since = since;
        self.context.request_repaint();
    }

    pub fn use_blender(&mut self, blender: Blender) {
        self.dropping.blender = blender;
    }

    pub fn is_busy_with_files(&self) -> bool {
        self.dropping.is_busy()
    }

    pub(crate) fn tend_the_files(&mut self, context: &Context) {
        self.show_where_files_go(context);
        let new: Vec<PathBuf> = context.input(|input| {
            let dropped = input.raw.dropped_files.iter();
            dropped.map(|file| file.path().to_path_buf()).collect()
        });
        self.drop_files(new);
        self.take_what_was_dropped(context);
        self.ask_about_clashes(context);
        self.follow_the_copying(context);
        self.show_what_came();
        self.tend_blender(context);
        self.place_what_is_ready(context);
        if self.dropping.is_busy() {
            context.request_repaint_after(LOOKS_EVERY);
        }
    }

    fn show_where_files_go(&self, context: &Context) {
        let count = context.input(|input| input.raw.hovered_files.len());
        if count == 0 {
            return;
        }
        let look = look::of(context);
        let layer = LayerId::new(Order::Foreground, Id::unique("files above"));
        let painter = context.layer_painter(layer);
        let words = match (&self.project, self.play.is_some()) {
            (None, _) => "Open a project first".to_string(),
            (_, true) => PLAYING.to_string(),
            _ => format!(
                "Drop {} on the 3D view to place it, or elsewhere for {}",
                counted(count),
                self.browser.folder_words()
            ),
        };
        let place = context.content_rect().shrink(4.0);
        painter.rect_stroke(
            place,
            look.round(),
            (2.0, look.colors.chosen_row),
            StrokeKind::Inside,
        );
        let font = FontId::proportional(18.0);
        let galley = painter.layout_no_wrap(words, font, look.colors.text);
        let at = Align2::CENTER_TOP.anchor_size(place.center_top(), galley.size());
        let at = at.translate(egui::vec2(0.0, 48.0));
        painter.rect_filled(at.expand(10.0), look.round(), look.colors.panel);
        painter.galley(at.min, galley, look.colors.text);
    }

    fn take_what_was_dropped(&mut self, context: &Context) {
        let Some(dropped) = &self.dropping.dropped else {
            return;
        };
        let now = context.input(|input| input.time);
        let at = moved_to(context);
        if at.is_none() && now - dropped.since < SECONDS_FOR_THE_MOUSE {
            return;
        }
        if self.is_asking() || self.dropping.copying.is_some() {
            return;
        }
        let Some(dropped) = self.dropping.dropped.take() else {
            return;
        };
        let Some(project) = &self.project else {
            self.said = Some(Said::Failed("Open a project first".to_string()));
            return;
        };
        if self.play.is_some() {
            self.said = Some(Said::Failed(PLAYING.to_string()));
            return;
        }
        let place = self.view.place();
        let is_above = |at: &Pos2| place.is_some_and(|place| place.contains(*at));
        let spot = at.filter(is_above).and_then(|at| {
            let sight = self.view.sight()?;
            Some(Spot { at, sight })
        });
        let plan = plan(self.browser.folder(), &dropped.files);
        if plan.groups.is_empty() {
            self.said = Some(Said::Failed(plan.refused.join(". ")));
            return;
        }
        let clashes = plan.clashes(project.folder().root());
        let asked = Asked {
            plan,
            clashes,
            spot,
        };
        if asked.clashes.is_empty() {
            self.copy_files(context, asked, Clashing::Replace);
        } else {
            self.dropping.asked = Some(asked);
        }
    }

    fn ask_about_clashes(&mut self, context: &Context) {
        let Some(asked) = &self.dropping.asked else {
            return;
        };
        let names = shortened(asked.clashes.iter().map(ToString::to_string));
        let about = format!(
            "{names}\nA replaced file is kept, and {WAY_BACK}. To keep both, the new one gets a number."
        );
        let asks = match asked.clashes.len() {
            1 => "A file of this name is there already. Replace it?".to_string(),
            count => format!("{count} files of these names are there already. Replace them?"),
        };
        let answers = ["Replace", "Keep Both", "Cancel"];
        let clashing = match question(context, &asks, &about, answers) {
            None => return,
            Some(Answer::Save) => Some(Clashing::Replace),
            Some(Answer::GoOn) => Some(Clashing::KeepBoth),
            Some(Answer::Stay) => None,
        };
        let asked = self.dropping.asked.take();
        match (asked, clashing) {
            (Some(asked), Some(clashing)) => self.copy_files(context, asked, clashing),
            _ => self.said = Some(Said::Done("Nothing was copied".to_string())),
        }
        context.request_repaint();
    }

    fn copy_files(&mut self, context: &Context, asked: Asked, clashing: Clashing) {
        let Some(project) = &self.project else {
            return;
        };
        let root = project.folder().root().to_path_buf();
        let Asked { plan, spot, .. } = asked;
        let refused = plan.refused.clone();
        let (tells, answer) = mpsc::channel();
        let context = context.clone();
        thread::spawn(move || {
            let _ = tells.send(plan.carry_out(&root, clashing));
            context.request_repaint();
        });
        self.dropping.copying = Some(Copying {
            answer,
            spot,
            refused,
        });
    }

    fn follow_the_copying(&mut self, context: &Context) {
        let Some(copying) = &self.dropping.copying else {
            return;
        };
        let done = match copying.answer.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("The files were not copied".to_string()),
            Ok(done) => done,
        };
        let Some(Copying { spot, refused, .. }) = self.dropping.copying.take() else {
            return;
        };
        let arrived = match done {
            Ok(arrived) => arrived,
            Err(reason) => {
                self.said = Some(Said::Failed(reason));
                return;
            }
        };
        let now = context.input(|input| input.time);
        let mut words = match arrived.count() {
            0 => "These files are here already".to_string(),
            count => {
                let folder = arrived.groups.first().map(|(_, file)| file.folder());
                let folder = folder.unwrap_or_default();
                format!("Copied {} to {folder}. {WAY_BACK}", counted(count))
            }
        };
        self.dropping.placed.clear();
        if let Some(spot) = spot {
            let mut beside = 0.0;
            let mut left = 0;
            for (kind, file) in &arrived.groups {
                let (file, source) = match kind {
                    Kind::Model => (Some(file.clone()), None),
                    Kind::Blender => (made_by_blender(file), Some(file.clone())),
                    _ => (None, None),
                };
                let Some(file) = file else {
                    left += 1;
                    continue;
                };
                let mut spot = spot;
                spot.at.x += beside;
                beside += PIXELS_BETWEEN;
                self.dropping.to_place.push(ToPlace {
                    file,
                    source,
                    spot,
                    until: now + SECONDS_TO_BE_READ,
                });
            }
            if left > 0 {
                words = format!("{words}. Only models are placed in the level");
            }
        }
        if let Some((_, file)) = arrived.groups.first() {
            self.dropping.reveals = Some(file.clone());
        }
        for (_, file) in arrived.groups.iter().filter(|(it, _)| *it == Kind::Blender) {
            self.dropping.blender.try_again(file);
        }
        if arrived.count() > 0 {
            self.dropping.last = Some(arrived);
        }
        self.assets_seen_at = f64::NEG_INFINITY;
        self.files_seen_at = f64::NEG_INFINITY;
        self.said = Some(if refused.is_empty() {
            Said::Done(words)
        } else {
            Said::Failed(format!("{words}. {}", refused.join(". ")))
        });
        context.request_repaint();
    }

    fn show_what_came(&mut self) {
        let Some(file) = self.dropping.reveals.clone() else {
            return;
        };
        let made = made_by_blender(&file);
        let mut names = [Some(file), made].into_iter().flatten();
        if let Some(file) = names.find(|file| self.browser.knows(file)) {
            self.dropping.reveals = None;
            self.browser.reveal(file.as_str());
        }
    }

    fn tend_blender(&mut self, context: &Context) {
        let Some(project) = &self.project else {
            return;
        };
        let context = context.clone();
        let wakes = move || context.request_repaint();
        let files = project.assets().files();
        let root = project.folder().root();
        match self.dropping.blender.tend(root, files, wakes) {
            None => {}
            Some(News::Made(file)) => {
                self.assets_seen_at = f64::NEG_INFINITY;
                self.said = Some(Said::Done(format!("Blender made a model of {file}")));
            }
            Some(News::Failed(reason)) => self.said = Some(Said::Failed(reason)),
        }
    }

    pub(crate) fn about_blender(&self) -> Option<String> {
        let file = self.dropping.blender.working_on()?;
        Some(format!("Blender is making a model of {file}"))
    }

    fn place_what_is_ready(&mut self, context: &Context) {
        if self.dropping.to_place.is_empty() || self.is_asking() || self.play.is_some() {
            return;
        }
        let now = context.input(|input| input.time);
        let mut waiting = Vec::new();
        for mut one in std::mem::take(&mut self.dropping.to_place) {
            let blender = one.source.as_ref();
            let blender = blender.and_then(|source| self.dropping.blender.state(source));
            match blender {
                Some(State::Working) => {
                    one.until = now + SECONDS_TO_BE_READ;
                    waiting.push(one);
                    continue;
                }
                Some(State::Failed(_)) => continue,
                None => {}
            }
            match self.place_one(&one) {
                Ok(true) => context.request_repaint(),
                Ok(false) if now < one.until => waiting.push(one),
                Ok(false) => {
                    let words = format!("{} was not read in time, so it is not placed", one.file);
                    self.said = Some(Said::Failed(words));
                }
                Err(reason) => self.said = Some(Said::Failed(reason)),
            }
        }
        self.dropping.to_place = waiting;
    }

    fn place_one(&mut self, one: &ToPlace) -> Result<bool, String> {
        let project = self.project.as_mut().ok_or("No project is open")?;
        if !is_read(project, &one.file) {
            return Ok(false);
        }
        let file = ContentFile::of_a_model(one.file.clone());
        let inside = file.in_assets().ok_or("It is not in the assets folder")?;
        let set = project.assets().set();
        if set.mesh_in(&inside).is_err() {
            return Ok(false);
        }
        if let Some(fault) = set.faults.iter().find(|it| it.file == inside.as_str()) {
            return Err(format!("It is not placed: {fault}"));
        }
        let Some((deed, id)) = ready_to_place(project, file, one.spot, self.tools.place)? else {
            return Err("No level is open, so nothing is placed".to_string());
        };
        let name = run(project, deed)?;
        self.dropping.placed.push(id);
        self.selection = Selection::of(self.dropping.placed.iter().cloned());
        self.said = name.map(|name| Said::Done(format!("{name}. Undo takes it out again")));
        Ok(true)
    }

    pub(crate) fn take_back_dropped_files(&mut self) -> bool {
        let (Some(project), Some(last)) = (&self.project, self.dropping.last.take()) else {
            return false;
        };
        let taken = last.take_back(project.folder().root());
        self.assets_seen_at = f64::NEG_INFINITY;
        self.files_seen_at = f64::NEG_INFINITY;
        self.dropping.to_place.clear();
        self.said = Some(match taken {
            Ok(changed) if changed.is_empty() => {
                let and = if last.has_replaced() {
                    ", and the replaced ones are back"
                } else {
                    ""
                };
                Said::Done(format!("The dropped files are taken back{and}"))
            }
            Ok(changed) => Said::Failed(format!(
                "Changed since, so left as it is: {}",
                shortened(changed.iter().map(ToString::to_string))
            )),
            Err(reason) => Said::Failed(reason),
        });
        true
    }
}

fn ready_to_place(
    project: &OpenProject,
    file: ContentFile,
    spot: Spot,
    snap: crate::tools::Snap,
) -> Result<Option<(crate::deeds::Deed, ObjectId)>, String> {
    let Some(source) = project.source() else {
        return Ok(None);
    };
    let Some(mut placing) = Placing::new(Arc::new(Carried { file }), project) else {
        return Ok(None);
    };
    let view = LevelView::new(source, spot.sight.lens);
    let pixel = spot.sight.pixel(spot.at);
    placing.follow(project, &view, &spot.sight, pixel, snap);
    if let Err(reason) = &placing.placed {
        return Err(reason.clone());
    }
    let id = placing.id.clone();
    Ok(placing.deed().map(|deed| (deed, id)))
}
