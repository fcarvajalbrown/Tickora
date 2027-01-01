use std::path::{Path, PathBuf};

use egui::{Context, ScrollArea, Ui, vec2};
use tickora_project::{BACKUP_FOLDER, Conversion, ConversionNote};

use crate::app::{EditorApp, Said};
use crate::windows::modal;

const WIDTH: f32 = 720.0;
const TALLEST_LIST: f32 = 320.0;
const MARGIN: f32 = 60.0;

pub(crate) enum Converting {
    Asks { root: PathBuf, found: Conversion },
    Done { backup: String, found: Conversion },
}

fn name_of(root: &Path) -> String {
    let name = root.file_name().unwrap_or(root.as_os_str());
    name.to_string_lossy().into_owned()
}

fn list(ui: &mut Ui, title: &str, notes: &[ConversionNote]) {
    if notes.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.strong(title);
    for note in notes {
        ui.label(note.to_string());
    }
}

fn lists(ui: &mut Ui, title: &str, found: &Conversion) {
    ScrollArea::vertical()
        .max_height(TALLEST_LIST)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            list(ui, title, found.changes());
            list(ui, "What stays as it is", found.left());
        });
}

fn ask(ui: &mut Ui, root: &Path, found: &Conversion) -> Option<bool> {
    ui.strong(format!("Convert {}?", name_of(root)));
    ui.label(format!(
        "An older Tickora made this project. To open it, {} of its files have to change. A copy of the whole project, without its assets, is kept in {BACKUP_FOLDER} first.",
        found.files().len()
    ));
    lists(ui, "What changes", found);
    ui.add_space(8.0);
    let mut answer = None;
    ui.horizontal(|ui| {
        if ui.button("Convert and Open").clicked() {
            answer = Some(true);
        }
        let cancel = ui.button("Do Not Open");
        if cancel.on_hover_text("Nothing is changed (Esc)").clicked() {
            answer = Some(false);
        }
    });
    answer
}

fn tell(ui: &mut Ui, backup: &str, found: &Conversion) -> bool {
    ui.strong("The project was converted");
    ui.label(format!(
        "As it was before, it is kept in {BACKUP_FOLDER}/{backup}. That copy is never removed by itself."
    ));
    lists(ui, "What changed", found);
    ui.add_space(8.0);
    ui.button("Close").on_hover_text("Close (Esc)").clicked()
}

impl EditorApp {
    pub(crate) fn open_or_ask(&mut self, root: &Path) {
        match Conversion::look(root) {
            Ok(found) if found.is_needed() => {
                let root = root.to_path_buf();
                self.converting = Some(Converting::Asks { root, found });
            }
            Ok(_) => self.open_now(root),
            Err(reason) => {
                self.opens_with = None;
                let reason = format!("{} cannot be opened: {reason}", root.display());
                self.said = Some(Said::Failed(reason));
            }
        }
    }

    pub(crate) fn ask_to_convert(&mut self, context: &Context) {
        let Some(converting) = self.converting.take() else {
            return;
        };
        let room = context.content_rect().size() - vec2(MARGIN, MARGIN);
        let (mut answer, mut is_read) = (None, false);
        let shown = modal(context, "converting").show(context, |ui| {
            ui.set_width(WIDTH.min(room.x));
            match &converting {
                Converting::Asks { root, found } => answer = ask(ui, root, found),
                Converting::Done { backup, found } => is_read = tell(ui, backup, found),
            }
        });
        let closes = shown.should_close();
        match converting {
            Converting::Asks { root, found } if answer == Some(true) => {
                self.convert_and_open(&root, found);
                context.request_repaint();
            }
            Converting::Asks { root, .. } if closes || answer == Some(false) => {
                self.opens_with = None;
                let words = format!("{} was not opened and not changed", root.display());
                self.said = Some(Said::Done(words));
            }
            Converting::Done { .. } if closes || is_read => {}
            waiting => self.converting = Some(waiting),
        }
    }

    fn convert_and_open(&mut self, root: &Path, found: Conversion) {
        match found.convert() {
            Ok(backup) => {
                let backup = backup.name().to_string();
                self.open_now(root);
                self.converting = Some(Converting::Done { backup, found });
            }
            Err(reason) => {
                self.opens_with = None;
                let reason = format!("{} is not converted: {reason}", root.display());
                self.said = Some(Said::Failed(reason));
            }
        }
    }
}
