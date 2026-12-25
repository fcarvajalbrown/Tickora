use egui::{Context, Key, TextEdit};
use tickora_core::path::AssetPath;
use tickora_project::project::{LEVEL_ENDING, LEVEL_FOLDER};

use crate::app::EditorApp;
use crate::windows::modal;
use crate::{icons, look};

pub(crate) struct Naming {
    copies: bool,
    name: String,
    refused: Option<String>,
    fresh: bool,
}

impl Naming {
    pub fn new_level() -> Naming {
        Naming {
            copies: false,
            name: String::new(),
            refused: None,
            fresh: true,
        }
    }

    pub fn save_as(name: &str) -> Naming {
        Naming {
            copies: true,
            name: format!("{name} 2"),
            ..Naming::new_level()
        }
    }

    pub fn is_a_copy(&self) -> bool {
        self.copies
    }

    pub fn name(&self) -> &str {
        self.name.trim()
    }

    pub fn file(&self) -> Result<AssetPath, String> {
        let words = self.name().split(|letter: char| !letter.is_alphanumeric());
        let words: Vec<String> = words
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect();
        if words.is_empty() {
            return Err("Write a name with letters or digits".to_string());
        }
        AssetPath::new(&format!("{LEVEL_FOLDER}{}{LEVEL_ENDING}", words.join("_")))
    }
}

impl EditorApp {
    pub(crate) fn ask_for_a_name(&mut self, context: &Context) {
        let Some(mut naming) = self.naming.take() else {
            return;
        };
        let (title, does) = if naming.copies {
            ("Save Level As", "Save")
        } else {
            ("New Level", "Create")
        };
        let mut confirmed = false;
        let mut cancelled = false;
        let shown = modal(context, "naming").show(context, |ui| {
            let look = look::of(ui.ctx());
            ui.set_width(look.sizes.question);
            ui.strong(title);
            let field = TextEdit::singleline(&mut naming.name)
                .hint_text("Name of the level")
                .desired_width(f32::INFINITY);
            let field = ui.add(field);
            icons::name(ui, &field, "Name of the level");
            if std::mem::take(&mut naming.fresh) {
                field.request_focus();
            }
            if field.changed() {
                naming.refused = None;
            }
            confirmed = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            match (&naming.refused, naming.file()) {
                (Some(reason), _) => ui.colored_label(look.colors.warning, reason),
                (None, Ok(file)) => ui.weak(file.as_str()),
                (None, Err(reason)) => ui.weak(reason),
            };
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                confirmed |= ui
                    .button(does)
                    .on_hover_text(format!("{does} (Enter)"))
                    .clicked();
                cancelled = ui.button("Cancel").on_hover_text("Cancel (Esc)").clicked();
            });
        });
        if confirmed {
            match self.name_level(&naming) {
                Ok(()) => return,
                Err(reason) => {
                    naming.refused = Some(reason);
                    naming.fresh = true;
                    context.request_repaint();
                }
            }
        } else if cancelled || shown.should_close() {
            return;
        }
        self.naming = Some(naming);
    }
}
