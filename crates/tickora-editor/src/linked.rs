use egui::Context;
use tickora_link::{Listener, Made, Opened, What, answer};
use tickora_project::{Author, Json, Step};

use crate::acts::Act;
use crate::app::{EditorApp, Said};
use crate::orders::Order;
use crate::selection::Selection;

const TAKEN: &str = "Another editor has this project open, so an agent works with that one";
const NO_PROJECT: &str = "the editor has no project open";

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

fn refused(why: &str) -> Json {
    let members = vec![
        ("ok".to_string(), Json::Flag(false)),
        ("why".to_string(), Json::Text(why.to_string())),
    ];
    Json::Object(members)
}

impl EditorApp {
    pub fn with_link(mut self) -> EditorApp {
        self.link_agents();
        self
    }

    pub fn link_agents(&mut self) {
        self.links_wanted = true;
        self.listen();
    }

    pub(crate) fn listen(&mut self) {
        self.link = None;
        self.link_problem = None;
        self.agent = None;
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
        let Some(listener) = &self.link else {
            return;
        };
        let mut left = None;
        while let Some(asked) = listener.take() {
            let Some(project) = &mut self.project else {
                asked.answer(refused(NO_PROJECT));
                continue;
            };
            let before = project.file().clone();
            let (reply, made) = answer(project, &asked.request);
            asked.answer(reply);
            if *project.file() != before {
                left.get_or_insert(before);
            }
            if let Some(made) = made {
                self.said = Some(Said::Done(words(&made)));
                self.agent = matches!(made.what, What::Ran | What::Redid).then_some(made);
                context.request_repaint();
            }
        }
        if let Some(before) = left {
            self.change_level_from(before);
        }
    }

    pub fn agent_step(&self) -> Option<&Made> {
        let last = self.project.as_ref()?.project().done().next_back()?;
        self.agent
            .as_ref()
            .filter(|made| last.by() == Author::Agent && last.name() == made.name)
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
