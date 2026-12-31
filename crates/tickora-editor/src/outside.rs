use std::sync::Arc;
use std::time::Duration;

use egui::Context;
use tickora_assets::set::MESH_ENDINGS;
use tickora_audio::import::ENDINGS as SOUND_ENDINGS;
use tickora_core::path::AssetPath;
use tickora_level::{MakesReady, News, Wakes};
use tickora_project::{Clash, Keep, MATERIAL_ENDING};

use crate::app::{EditorApp, Said};
use crate::backups::Asks;
use crate::content::is_a_table;
use crate::open::OpenProject;
use crate::play::Play;

const SECONDS_BETWEEN_LOOKS: f64 = 1.0;
const SECONDS_WHILE_UNSETTLED: f64 = 0.25;
const MOST_NAMED: usize = 3;
const READS_ONCE: &str = "This game reads its files once, when its program starts";
const STAYS_WHILE_IT_PLAYS: &str = "It stays as it was until the game ends";
const UNDONE_IS_KEPT: &str = "What you had undone is in File > Backups";

pub(crate) fn what_counts_later(file: &AssetPath) -> &'static str {
    if file.has_ending(&MESH_ENDINGS) {
        "It is seen now; what is solid and how long it moves change at the next Play"
    } else {
        "It is heard now; how long the game waits for it changes at the next Play"
    }
}

fn named(files: &[AssetPath]) -> String {
    let names: Vec<&str> = files.iter().map(AssetPath::as_str).collect();
    match names.len() {
        0 => "the assets".to_string(),
        1..=MOST_NAMED => names.join(" and "),
        count => format!("{count} files"),
    }
}

pub(crate) fn also_undone(words: String, is_kept: bool) -> String {
    if is_kept {
        format!("{words}. {UNDONE_IS_KEPT}")
    } else {
        words
    }
}

impl EditorApp {
    fn watch_assets(&mut self, context: &Context) {
        let now = context.input(|input| input.time);
        let device = self
            .graphics
            .as_ref()
            .map(|graphics| graphics.device.clone());
        let Some(project) = &mut self.project else {
            return;
        };
        if !project.assets().has_a_background() {
            let makes_ready = device.map(|device| -> MakesReady {
                Arc::new(move |pictures| device.make_ready(pictures))
            });
            project.read_in_the_background(makes_ready);
        }
        project.keep_deleted_assets(self.play.is_some());
        let is_early = now - self.assets_seen_at < SECONDS_WHILE_UNSETTLED;
        if self.looks_by_frames && !project.assets().is_at_work() && is_early {
            return;
        }
        self.assets_seen_at = now;
        let wakes = || -> Wakes {
            let context = context.clone();
            Box::new(move || context.request_repaint())
        };
        let news = project.look_at_assets(wakes());
        if !self.looks_by_frames && !project.assets().is_at_work() {
            project.look_at_assets(wakes());
        }
        if project.others_changed() {
            self.texts_change_until = now + SECONDS_BETWEEN_LOOKS;
        }
        if let Some(news) = news {
            self.tell_of_assets(&news);
            context.request_repaint();
        }
    }

    pub fn wait_for_assets(&mut self) {
        self.looks_by_frames = true;
        let news = self.project.as_mut().and_then(OpenProject::wait_for_assets);
        if let Some(news) = news {
            self.tell_of_assets(&news);
        }
    }

    pub(crate) fn read_assets_at_once(&mut self) {
        if let Some(project) = &mut self.project {
            project.keep_deleted_assets(false);
            project.read_assets_again();
        }
    }

    fn tell_of_assets(&mut self, news: &News) {
        let takes_files = self.play.as_ref().is_none_or(Play::takes_files);
        let is_later = self
            .play
            .as_mut()
            .filter(|_| takes_files)
            .is_some_and(|play| play.count_later(&news.files));
        let first = news
            .files
            .iter()
            .find(|file| file.has_ending(&MESH_ENDINGS) || file.has_ending(&SOUND_ENDINGS));
        let mut words = format!("Read {} again", named(&news.files));
        if let Some(first) = first.filter(|_| is_later) {
            words = format!("{words}. {}", what_counts_later(first));
        }
        if !takes_files {
            words = format!("{words}. {READS_ONCE}");
        }
        let is_kept = self.has_just_said_undone_is_kept();
        if let Some(broken) = news.broken.first() {
            self.said = Some(Said::Failed(also_undone(broken.clone(), is_kept)));
        } else if !news.files.is_empty() {
            self.said = Some(Said::Done(also_undone(words, is_kept)));
        }
    }

    fn has_just_said_undone_is_kept(&self) -> bool {
        match &self.said {
            Some(Said::Done(words)) => words.ends_with(UNDONE_IS_KEPT),
            _ => false,
        }
    }

    pub(crate) fn says_undone_is_kept(&self) -> Option<Said> {
        let is_kept = self.safety.undone_is_kept;
        is_kept.then(|| Said::Done(UNDONE_IS_KEPT.to_string()))
    }

    pub(crate) fn watch_files(&mut self, context: &Context) {
        let now = context.input(|input| input.time);
        self.watch_assets(context);
        let is_busy = self.is_asking()
            || self.view.is_dragging()
            || self.view.is_steering()
            || self.details.is_changing()
            || self.details.script.is_writing()
            || self.material.is_changing()
            || self.carried.is_changing()
            || self.graph.is_changing();
        let is_changing = now < self.texts_change_until;
        let wait = if is_changing {
            context.request_repaint_after(Duration::from_secs_f64(SECONDS_WHILE_UNSETTLED));
            SECONDS_WHILE_UNSETTLED
        } else {
            SECONDS_BETWEEN_LOOKS
        };
        if is_busy || now - self.files_seen_at < wait {
            return;
        }
        self.files_seen_at = now;
        if self.play.is_some() {
            if self.read_materials_again() {
                context.request_repaint();
            }
        } else if self.read_files_again(false) {
            context.request_repaint();
        }
    }

    fn read_materials_again(&mut self) -> bool {
        let Some(project) = &mut self.project else {
            return false;
        };
        let outside = project.look_outside();
        let materials =
            outside.only(|file| file.as_str().ends_with(MATERIAL_ENDING) || is_a_table(file));
        let deleted: Vec<AssetPath> = materials.deleted().cloned().collect();
        let materials = materials.only(|file| !deleted.contains(file));
        let took = self.take(materials.without_clashes(), Keep::Mine);
        let mut unknown = deleted.iter();
        let unknown = unknown.find(|file| !self.safety.deleted.contains(file));
        if let Some(file) = unknown {
            let words = format!("{file} was deleted. {STAYS_WHILE_IT_PLAYS}");
            let is_kept = self.has_just_said_undone_is_kept();
            self.said = Some(Said::Failed(also_undone(words, is_kept)));
        }
        let is_news = unknown.is_some();
        self.safety.deleted = deleted;
        took || is_news
    }

    pub(crate) fn read_files_again(&mut self, asks_again: bool) -> bool {
        let Some(project) = &mut self.project else {
            return false;
        };
        let outside = project.look_outside();
        let unreadable = outside.unreadable().to_vec();
        let clashes = outside.clashes();
        if !clashes.is_empty() && (asks_again || clashes != self.safety.later) {
            self.safety.asks.push(Asks::Outside(clashes.to_vec()));
            return true;
        }
        if clashes.is_empty() {
            self.safety.later.clear();
        }
        let took = self.take(outside.without_clashes(), Keep::Mine);
        if !took && unreadable != self.safety.unreadable {
            self.said = unreadable.first().cloned().map(Said::Failed);
        }
        let is_news = unreadable != self.safety.unreadable;
        self.safety.unreadable = unreadable;
        took || is_news
    }

    fn take(&mut self, outside: tickora_project::Outside, keep: Keep) -> bool {
        let Some(project) = &mut self.project else {
            return false;
        };
        let before = project.file().clone();
        let taken = project.take_outside(outside, keep);
        let is_kept = project.tells_of_kept_undone();
        self.safety.undone_is_kept |= is_kept;
        let refused = taken.as_ref().err().cloned();
        let is_told = refused.is_some() && refused == self.safety.refused;
        self.safety.refused = refused;
        let said = match taken {
            Ok(None) => return false,
            Err(_) if is_told => return false,
            Ok(Some(what)) => Said::Done(also_undone(format!("Read {what} again"), is_kept)),
            Err(reason) => Said::Failed(reason),
        };
        self.said = Some(said);
        if *project.file() != before {
            self.change_level_from(before);
        }
        true
    }

    pub(crate) fn settle_clashes(&mut self, seen: &[Clash], keep: Keep) {
        let Some(project) = &mut self.project else {
            return;
        };
        let outside = project.look_outside();
        let clashes = outside.clashes().to_vec();
        if !clashes.is_empty() && clashes != seen {
            self.safety.asks.push(Asks::Outside(clashes));
            return;
        }
        self.take(outside, keep);
        if self.safety.refused.is_some() {
            self.safety.later = clashes;
        }
    }
}
