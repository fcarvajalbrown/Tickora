use egui::Context;

use crate::app::{EditorApp, Said};

const SECONDS_BETWEEN_LOOKS: f64 = 1.0;

impl EditorApp {
    pub(crate) fn watch_files(&mut self, context: &Context) {
        let now = context.input(|input| input.time);
        let is_busy = self.play.is_some()
            || self.view.is_dragging()
            || self.view.is_steering()
            || self.details.is_changing()
            || self.material.is_changing();
        if is_busy || now - self.files_seen_at < SECONDS_BETWEEN_LOOKS {
            return;
        }
        self.files_seen_at = now;
        if self.read_files_again() {
            context.request_repaint();
        }
    }

    pub(crate) fn read_files_again(&mut self) -> bool {
        let Some(project) = &mut self.project else {
            return false;
        };
        self.said = Some(match project.read_again() {
            Ok(None) => return false,
            Ok(Some(what)) => Said::Done(format!("Read {what} again")),
            Err(reason) => Said::Failed(reason),
        });
        true
    }
}
