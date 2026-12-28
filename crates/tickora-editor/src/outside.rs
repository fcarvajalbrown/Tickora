use egui::Context;
use tickora_project::{Clash, Keep};

use crate::app::{EditorApp, Said};
use crate::backups::Asks;

const SECONDS_BETWEEN_LOOKS: f64 = 1.0;

impl EditorApp {
    pub(crate) fn watch_files(&mut self, context: &Context) {
        let now = context.input(|input| input.time);
        let is_busy = self.play.is_some()
            || self.is_asking()
            || self.view.is_dragging()
            || self.view.is_steering()
            || self.details.is_changing()
            || self.details.script.is_writing()
            || self.material.is_changing()
            || self.carried.is_changing();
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
        let said = match project.take_outside(outside, keep) {
            Ok(None) => return false,
            Ok(Some(what)) => Said::Done(format!("Read {what} again")),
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
        let clashes = outside.clashes();
        if !clashes.is_empty() && clashes != seen {
            self.safety.asks.push(Asks::Outside(clashes.to_vec()));
            return;
        }
        self.take(outside, keep);
    }
}
