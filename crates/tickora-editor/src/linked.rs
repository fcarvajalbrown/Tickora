use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use egui::{Button, Context, Key};
use tickora_core::path::AssetPath;
use tickora_link::{
    Answered, COUNTED_TOGETHER, Guard, Listener, Made, Opened, PlayOrder, Playing, Question,
    Questions, Request, Rule, What, answer, deletes, refused,
};
use tickora_project::{Author, Command, Json, ObjectId, Step};

use crate::acts::Act;
use crate::app::{EditorApp, Played, Said, finished, kept_in};
use crate::look;
use crate::open::OpenProject;
use crate::orders::Order;
use crate::outside::also_undone;
use crate::play::seed_from_the_clock;
use crate::returning::coming;
use crate::selection::Selection;
use crate::windows::modal;

const APART_SECONDS: f64 = 0.5;
const KEPT_FIRST: &str =
    "What is here now is kept as a backup first, with what is not saved yet: File > Backups...";
const TAKEN: &str = "Another editor has this project open, so an agent works with that one";
const RUNNING: &str = "the game is running";
const STARTED_APART: &str = "Play in its own window";
const NOT_ALLOWED: &str = "the person does not let an agent delete that many objects at once";
const TO_READ: &str = "tickora_read_backups still tells what is in the backup.";
const STILL_WRITING: &str = "what the person is writing does not fit yet";
const NO_PROJECT: &str = "the editor has no project open";

pub(crate) type Told = ((u64, u64), Result<Vec<String>, String>);

fn may_bring_back(project: &OpenProject, name: &str, guard: &Guard) -> Result<(), String> {
    let gone = coming(project, name)?.taken_away(project.project());
    guard.check_not_held_back(&gone)?;
    if guard.many.rule == Rule::Deny {
        let checked = guard.check(gone.len());
        checked.map_err(|stopped| stopped.why(TO_READ))?;
    }
    Ok(())
}

pub(crate) fn named(step: &Step) -> String {
    match step.by() {
        Author::Person => step.name().to_string(),
        Author::Agent => format!("Agent: {}", step.name()),
        Author::Outside => format!("From outside: {}", step.name()),
    }
}

fn words(made: &Made) -> String {
    match (made.what, made.touched.len()) {
        (What::Ran, _) => format!("Agent: {}", made.name),
        (What::Undid, _) => format!("Agent took back: {}", made.name),
        (What::Redid, _) => format!("Agent did again: {}", made.name),
        (What::Saved, 1) => "Agent saved 1 file".to_string(),
        (What::Saved, count) => format!("Agent saved {count} files"),
    }
}

impl EditorApp {
    pub fn with_link(mut self) -> EditorApp {
        self.link_agents();
        self
    }

    pub fn let_agents_ask_again_after(&mut self, rests: Duration) {
        self.questions = Questions::resting(rests);
    }

    pub fn link_agents(&mut self) {
        self.links_wanted = true;
        self.listen();
    }

    pub(crate) fn listen(&mut self) {
        self.link = None;
        self.link_problem = None;
        self.agent = None;
        self.questions.forget();
        self.guard.forget();
        self.shows_question = None;
        self.told_of_question = None;
        let (true, Some(project)) = (self.links_wanted, &self.project) else {
            return;
        };
        let context = self.context.clone();
        let wake = move || context.request_repaint();
        match Listener::open(project.folder().root(), wake) {
            Ok(Opened::Listening(listener)) => self.link = Some(listener),
            Ok(Opened::Taken) => self.link_problem = Some(TAKEN.to_string()),
            Err(reason) => self.link_problem = Some(reason),
        }
    }

    pub(crate) fn is_open_elsewhere(&self) -> bool {
        self.link_problem.as_deref() == Some(TAKEN)
    }

    pub fn links(&self) -> usize {
        self.link.as_ref().map_or(0, Listener::links)
    }

    pub(crate) fn link_problem(&self) -> Option<&str> {
        self.link_problem.as_deref()
    }

    pub(crate) fn serve_link(&mut self, context: &Context) {
        if std::mem::take(&mut self.starts_play) {
            self.start_for_the_agent();
        }
        while let Some(asked) = self.link.as_ref().and_then(Listener::take) {
            let reply = match &asked.request {
                Request::Ask { about, again } => self.take_question(about, *again),
                Request::Play(order) => self.play_for_the_agent(*order),
                Request::Debug(asked) => self.debug_for_the_agent(asked),
                request => self.answer_the_agent(request),
            };
            asked.answer(reply);
            context.request_repaint();
        }
    }

    fn takes_objects_away(project: &OpenProject, request: &Request) -> bool {
        match request {
            Request::Run { commands, .. } => {
                let commands = Command::read_list(project.project(), commands);
                commands.is_ok_and(|commands| deletes(&commands) > 0)
            }
            Request::Rename { .. } => true,
            Request::Undo => {
                let changes = project.project().done().next_back().map(Step::changes);
                let changes = changes.into_iter().flatten();
                deletes(changes.map(|change| change.undone())) > 0
            }
            Request::Redo => {
                let changes = project.project().undone().next().map(Step::changes);
                let changes = changes.into_iter().flatten();
                deletes(changes.map(|change| change.done())) > 0
            }
            _ => false,
        }
    }

    fn answer_the_agent(&mut self, request: &Request) -> Json {
        let Some(project) = &mut self.project else {
            return refused(NO_PROJECT);
        };
        if Self::takes_objects_away(project, request) {
            finished(
                &mut self.details,
                &mut self.material,
                &mut self.carried,
                &mut self.graph,
                project,
            );
        }
        self.guard.held_back = self.questions.held_back();
        let before = project.file().clone();
        let (reply, made) = answer(project, &mut self.guard, request);
        let is_kept = project.tells_of_kept_undone();
        let left = *project.file() != before;
        if let Some(made) = made {
            self.said = Some(Said::Done(also_undone(words(&made), is_kept)));
            self.agent = matches!(made.what, What::Ran | What::Redid).then_some(made);
        }
        if left {
            self.change_level_from(before);
        }
        reply
    }

    fn take_question(&mut self, about: &Question, again: Option<u64>) -> Json {
        let Some(project) = &self.project else {
            return refused(NO_PROJECT);
        };
        let may = match about {
            Question::PlayInWindow(_) => self.can_play_apart(),
            Question::DeleteObjects { .. } if self.guard.many.rule == Rule::Deny => {
                Err(NOT_ALLOWED.to_string())
            }
            _ => Ok(()),
        };
        self.guard.held_back = self.questions.held_back();
        let fits = |about: &Question| {
            may?;
            match about {
                Question::BringBack(name) => may_bring_back(project, name, &self.guard),
                about => project.what_would_change(about).map(drop),
            }
        };
        self.questions.ask(about, again, fits)
    }

    fn can_play_apart(&self) -> Result<(), String> {
        match &self.cannot_play {
            Some(why) => Err(why.clone()),
            None if self.is_playing() || self.starts_play => Err(RUNNING.to_string()),
            None => Ok(()),
        }
    }

    fn do_as_agreed(&mut self, about: &Question) -> Result<String, String> {
        if let Question::PlayInWindow(level) = about {
            let project = self.project.as_ref().ok_or(NO_PROJECT)?;
            project.what_would_change(about)?;
            self.play_level_apart(level.as_ref(), seed_from_the_clock(), Author::Agent)?;
            return Ok(STARTED_APART.to_string());
        }
        if matches!(about, Question::BringBack(_)) && !self.finish_details() {
            return Err(STILL_WRITING.to_string());
        }
        let project = self.project.as_mut().ok_or(NO_PROJECT)?;
        let done = project.do_as_agreed(about)?;
        if let Question::BringBack(_) = about {
            let step = project.project().done().next_back();
            let step = step.filter(|step| step.by() == Author::Agent);
            let changes = step.into_iter().flat_map(Step::changes);
            let files: BTreeSet<AssetPath> =
                changes.map(|change| change.done().file.clone()).collect();
            self.agent = Some(Made {
                what: What::Ran,
                name: done.clone(),
                touched: files.into_iter().map(|file| (file, None)).collect(),
            });
        }
        if let Question::DeleteObjects { level, .. } = about {
            self.guard.forget();
            self.agent = Some(Made {
                what: What::Ran,
                name: done.clone(),
                touched: vec![(level.clone(), None)],
            });
        }
        Ok(done)
    }

    pub(crate) fn ask_for_the_agent(&mut self, context: &Context) {
        let Some(waiting) = self.questions.first() else {
            return;
        };
        let now = context.input(|input| input.time);
        if self.is_asking_for_the_person() {
            self.answered_at = now;
            return;
        }
        let is_busy = context.input(|input| input.pointer.any_down()) || self.view.is_steering();
        if self.shows_question != Some(waiting.number) && is_busy {
            return;
        }
        let left = APART_SECONDS - (now - self.answered_at);
        if self.shows_question.is_none() && left > 0.0 {
            context.request_repaint_after(Duration::from_secs_f64(left));
            return;
        }
        self.shows_question = Some(waiting.number);
        let (about, number) = (waiting.about.clone(), waiting.number);
        let Some(project) = &self.project else {
            return;
        };
        let shown = project.file().clone();
        let at = (number, project.revision());
        let known = self.told_of_question.take();
        let known = known.filter(|(known, _)| *known == at);
        let told = known.unwrap_or_else(|| (at, project.what_would_change(&about)));
        let mut lines = told.1.clone();
        if matches!(about, Question::BringBack(_)) {
            self.told_of_question = Some(told);
        }
        let before = self.guard.recent();
        if let (Question::DeleteObjects { .. }, Ok(lines), true) = (&about, &mut lines, before > 0)
        {
            let minutes = COUNTED_TOGETHER.as_secs() / 60;
            lines.push(format!(
                "It deleted {before} more in the last {minutes} minutes."
            ));
        }
        let makes_backups = project.makes_backups();
        let is_left =
            matches!(&about, Question::DeleteFile(file) if project.is_only_on_the_disk(file));
        let (asks, yes, no) = match about {
            Question::DeleteFile(_) => ("The agent wants to delete:", "Delete", "Keep"),
            Question::DeleteObjects { .. } => {
                ("The agent wants to delete many objects:", "Delete", "Keep")
            }
            Question::Settings(_) => (
                "The agent wants to change the settings of the project:",
                "Change",
                "Leave as It Is",
            ),
            Question::PlayInWindow(_) => (
                "The agent wants to play the game in its own window:",
                "Play",
                "Not Now",
            ),
            Question::BringBack(_) => (
                "The agent wants to bring back a backup:",
                "Bring Back",
                "Not Now",
            ),
        };
        let mut answer = None;
        modal(context, ("the agent asks", number)).show(context, |ui| {
            ui.set_width(look::of(ui.ctx()).sizes.question);
            ui.strong(asks);
            match &lines {
                Ok(lines) => {
                    for line in lines {
                        ui.label(line);
                    }
                }
                Err(reason) => {
                    ui.label(format!("This can no longer be done: {reason}"));
                }
            }
            ui.add_space(4.0);
            ui.weak(match about {
                Question::DeleteFile(_) if is_left => {
                    "It is no longer in the project. It leaves the disk when the project is saved."
                }
                Question::DeleteFile(_) => {
                    "Undo brings it back. It leaves the disk when the project is saved."
                }
                Question::DeleteObjects { .. } => {
                    "Undo brings them back while the editor stays open."
                }
                Question::Settings(_) => {
                    "This is written to tickora.json at once. Undo does not change it back."
                }
                Question::PlayInWindow(_) => {
                    "The window does not take the keyboard. The game waits in it until you click it."
                }
                Question::BringBack(_) => {
                    "Undo takes it back. What is not in the backup stays. The files are written when the project is saved."
                }
            });
            let replaces = matches!(
                about,
                Question::DeleteFile(_) | Question::DeleteObjects { .. } | Question::BringBack(_)
            );
            if replaces && makes_backups {
                ui.weak(KEPT_FIRST);
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(lines.is_ok(), Button::new(yes)).clicked() {
                    answer = Some(true);
                }
                if ui.button(no).clicked() {
                    answer = Some(false);
                }
            });
        });
        if context.input(|input| input.key_pressed(Key::Escape)) {
            answer = Some(false);
        }
        let Some(agreed) = answer else {
            return;
        };
        self.shows_question = None;
        self.answered_at = now;
        let answered = if agreed {
            match self.do_as_agreed(&about) {
                Ok(done) => Answered::Yes(done),
                Err(why) => Answered::Failed(why),
            }
        } else {
            Answered::No
        };
        let now = self.project.as_ref().map(|project| project.file());
        let left = now.is_some_and(|now| *now != shown);
        let plays = matches!(about, Question::PlayInWindow(_));
        let project = self.project.as_mut();
        let is_kept = project.is_some_and(OpenProject::tells_of_kept_undone);
        self.said = match &answered {
            Answered::Yes(_) if plays => self.says_undone_is_kept(),
            Answered::Yes(done) => {
                let words = format!("Agent: {done}");
                Some(Said::Done(also_undone(words, is_kept)))
            }
            Answered::No => Some(Said::Done("The agent was told no".to_string())),
            Answered::Failed(why) => Some(Said::Failed(why.clone())),
        };
        self.questions.settle(answered);
        if left {
            self.change_level_from(shown);
        }
        context.request_repaint();
    }

    fn play_for_the_agent(&mut self, order: PlayOrder) -> Json {
        match order {
            PlayOrder::Start if self.is_asking() => {
                return refused("a question waits for the person in the editor");
            }
            PlayOrder::Start if self.is_playing() => return refused(RUNNING),
            PlayOrder::Start => {
                if let Some(why) = &self.cannot_play {
                    return refused(why);
                }
                self.starts_play = true;
            }
            PlayOrder::Stop if !self.is_playing() => return refused("no game is running"),
            PlayOrder::Stop => self.stop_the_game(),
            PlayOrder::Look => {}
        }
        self.how_it_plays().to_json()
    }

    fn start_for_the_agent(&mut self) {
        if self.is_playing() {
            return;
        }
        let level = self.project.as_ref().map(|it| it.file().to_string());
        if self.start_the_game() {
            let words = "The agent started the game".to_string();
            let words = also_undone(words, self.safety.undone_is_kept);
            self.said = Some(Said::Done(words));
            return;
        }
        let why = match &self.said {
            Some(Said::Failed(why)) => why.clone(),
            _ => "the game did not start".to_string(),
        };
        self.played = Some(Played {
            level: level.unwrap_or_default(),
            ticks: 0,
            kept: None,
            broke: Some(why),
        });
    }

    fn how_it_plays(&self) -> Playing {
        if self.starts_play {
            return Playing {
                is_starting: true,
                ..Playing::default()
            };
        }
        let now = |level: &str, ticks: u64, folder: &Path| Playing {
            is_playing: true,
            level: Some(level.to_string()),
            ticks,
            kept: Some(kept_in(folder)),
            ..Playing::default()
        };
        if let Some(play) = self.play() {
            return now(play.file().as_str(), play.ticks(), play.folder());
        }
        if let Some(apart) = self.apart() {
            return Playing {
                is_in_window: true,
                ..now(apart.file().as_str(), apart.ticks(), apart.folder())
            };
        }
        let Some(played) = &self.played else {
            return Playing::default();
        };
        Playing {
            level: Some(played.level.clone()),
            ticks: played.ticks,
            kept: played.kept.clone(),
            broke: played.broke.clone(),
            ..Playing::default()
        }
    }

    pub fn agent_step(&self) -> Option<&Made> {
        let last = self.project.as_ref()?.project().done().next_back()?;
        self.agent
            .as_ref()
            .filter(|made| last.by() == Author::Agent && last.name() == made.name)
    }

    pub(crate) fn can_show_agent_step(&self) -> bool {
        let here = self.project.as_ref().map(OpenProject::file);
        let is_seen =
            |(file, id): &(AssetPath, Option<ObjectId>)| id.is_some() || here != Some(file);
        self.agent_step()
            .is_some_and(|made| made.touched.iter().any(is_seen))
    }

    pub fn show_agent_step(&mut self, context: &Context) {
        let (Some(made), Some(project)) = (self.agent_step().cloned(), &self.project) else {
            return;
        };
        let here = project.file().clone();
        let elsewhere = made.touched.iter().find(|(file, _)| *file != here);
        let ids = made.touched.iter().filter(|(file, _)| *file == here);
        let ids: Vec<_> = ids.filter_map(|(_, id)| id.clone()).collect();
        if ids.is_empty() {
            if let Some((file, _)) = elsewhere {
                self.wish_level(file.clone());
            }
            return;
        }
        self.selection = Selection::of(ids);
        self.follow(context, Order::Act(Act::GoTo));
    }
}
