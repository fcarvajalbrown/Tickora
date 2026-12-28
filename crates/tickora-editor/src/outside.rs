use egui::Context;
use tickora_project::{Clash, Keep};

use crate::app::{EditorApp, Said};
use crate::backups::Asks;

const SECONDS_BETWEEN_LOOKS: f64 = 1.0;
const UNDONE_IS_KEPT: &str = "What you had undone is in File > Backups";

pub(crate) fn also_undone(words: String, is_kept: bool) -> String {
    if is_kept {
        format!("{words}. {UNDONE_IS_KEPT}")
    } else {
        words
    }
}

impl EditorApp {
    pub(crate) fn says_undone_is_kept(&self) -> Option<Said> {
        let is_kept = self.safety.undone_is_kept;
        is_kept.then(|| Said::Done(UNDONE_IS_KEPT.to_string()))
    }

    pub(crate) fn watch_files(&mut self, context: &Context) {
        let now = context.input(|input| input.time);
        let is_busy = self.play.is_some()
            || self.is_asking()
            || self.view.is_dragging()
            || self.view.is_steering()
            || self.details.is_changing()
            || self.details.script.is_writing()
            || self.material.is_changing();
        if is_busy || now - self.files_seen_at < SECONDS_BETWEEN_LOOKS {
            return;
        }
        self.files_seen_at = now;
        if self.read_files_again(false) {
            context.request_repaint();
        }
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
