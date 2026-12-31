use egui::{
    Align, Color32, ComboBox, Context, Grid, Label, Layout, RichText, ScrollArea, Ui, vec2,
};
use tickora_assets::reading::{READINGS_FILE, UNIT_CM, UP};
use tickora_core::path::AssetPath;
use tickora_project::folder::ASSET_FOLDER;
use tickora_project::member_text::{with_member, without_member};
use tickora_project::{Json, Table};
use tickora_render::{Reading, Up};

use crate::app::{EditorApp, Said};
use crate::icons;
use crate::windows::modal;

const TABLE_WIDTH: f32 = 720.0;
const MOST_ROWS_SHOWN: usize = 500;
const AS_THE_FILE_SAYS: &str = "As the file says";
const UPS: [(Option<Up>, &str); 3] = [
    (None, AS_THE_FILE_SAYS),
    (Some(Up::Y), "Y is up"),
    (Some(Up::Z), "Z is up"),
];
const UNITS: [(Option<f64>, &str); 7] = [
    (None, AS_THE_FILE_SAYS),
    (Some(100.0), "1 m"),
    (Some(1.0), "1 cm"),
    (Some(0.1), "1 mm"),
    (Some(2.54), "1 inch"),
    (Some(30.48), "1 foot"),
    (Some(91.44), "1 yard"),
];

fn named<T: Copy + PartialEq>(all: &[(Option<T>, &str)], now: Option<T>) -> String {
    let known = all.iter().find(|(value, _)| *value == now);
    known.map_or("Another", |(_, name)| *name).to_string()
}

fn choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    label: &str,
    about: &str,
    all: &[(Option<T>, &str)],
    now: &mut Option<T>,
) {
    ui.weak(label);
    let shown = ComboBox::from_id_salt(label)
        .selected_text(named(all, *now))
        .show_ui(ui, |ui| {
            for (value, name) in all {
                ui.selectable_value(now, *value, *name);
            }
        });
    icons::name(ui, &shown.response, label);
    shown.response.on_hover_text(about);
}

pub(crate) fn how_it_is_read(ui: &mut Ui, now: Reading) -> Option<Reading> {
    let mut wanted = now;
    ui.horizontal(|ui| {
        choice(
            ui,
            "Way up",
            "Choose another one when the model lies on its side",
            &UPS,
            &mut wanted.up,
        );
        choice(
            ui,
            "One step is",
            "Choose another one when the model is too large or too small",
            &UNITS,
            &mut wanted.unit_cm,
        );
    });
    (wanted != now).then_some(wanted)
}

fn written(text: &str, model: &str, reading: Reading) -> Result<String, String> {
    let text = if text.trim().is_empty() { "{}\n" } else { text };
    let changed = if reading.is_usual() {
        without_member(text, model)
    } else {
        let up = reading.up.map(|up| Json::Text(up.word().to_string()));
        let unit = reading.unit_cm.map(|unit| Json::Number(unit.to_string()));
        let members = [(UP, up), (UNIT_CM, unit)].into_iter();
        let members = members.filter_map(|(name, value)| Some((name.to_string(), value?)));
        with_member(text, model, &Json::Object(members.collect()))
    };
    changed.map_err(|mistake| {
        format!(
            "{READINGS_FILE} line {}: {}; mend it first",
            mistake.line, mistake.reason
        )
    })
}

fn grid(ui: &mut Ui, table: &Table) {
    Grid::new("table").striped(true).show(ui, |ui| {
        for column in table.columns() {
            ui.strong(column);
        }
        ui.end_row();
        for row in table.rows().iter().take(MOST_ROWS_SHOWN) {
            for cell in row {
                ui.add(Label::new(cell.to_string()).truncate());
            }
            ui.end_row();
        }
    });
}

fn mistakes(ui: &mut Ui, color: Color32, told: &[String]) {
    for mistake in told {
        ui.label(RichText::new(mistake).color(color));
    }
}

impl EditorApp {
    pub(crate) fn show_the_table(&mut self, context: &Context) {
        if let Some(file) = self.browser.take_table() {
            self.table = Some(file);
            context.request_repaint();
        }
        let Some(file) = &self.table else {
            return;
        };
        let text = self.project.as_ref().and_then(|it| it.project().text(file));
        let mut closed = false;
        let shown = modal(context, "table").show(context, |ui| {
            let room = ui.ctx().content_rect().size() - vec2(60.0, 60.0);
            ui.set_width(TABLE_WIDTH.min(room.x));
            ui.strong(file.as_str());
            let warn = ui.visuals().warn_fg_color;
            match text.map(Table::read) {
                None => mistakes(ui, warn, &["This table is gone".to_string()]),
                Some(Err(reason)) => mistakes(ui, warn, &[format!("It cannot be read: {reason}")]),
                Some(Ok(table)) => {
                    let count = table.names().len();
                    ui.weak(format!(
                        "{count} rows. A script reads one with cell(table, row, column). Change it in any spreadsheet or text editor; it is read again at once"
                    ));
                    mistakes(ui, warn, table.mistakes());
                    ui.add_space(6.0);
                    ScrollArea::both()
                        .max_height((room.y - 160.0).max(80.0))
                        .auto_shrink([false, true])
                        .show(ui, |ui| grid(ui, &table));
                    if count > MOST_ROWS_SHOWN {
                        ui.weak(format!("and {} more", count - MOST_ROWS_SHOWN));
                    }
                }
            }
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                closed = ui.button("Close").on_hover_text("Close (Esc)").clicked();
            });
        });
        if closed || shown.should_close() {
            self.table = None;
        }
    }

    pub(crate) fn follow_how_models_are_read(&mut self) {
        let Some((model, reading)) = self.browser.take_reading() else {
            return;
        };
        self.said = Some(match self.read_model_as(&model, reading) {
            Ok(()) => Said::Done(format!("{model} is read another way, in every level")),
            Err(reason) => Said::Failed(reason),
        });
    }

    pub fn read_model_as(&mut self, model: &AssetPath, reading: Reading) -> Result<(), String> {
        let project = self.project.as_ref().ok_or("No project is open")?;
        let inside = format!("{ASSET_FOLDER}/{READINGS_FILE}");
        let path = project.folder().root().join(&inside);
        let failed = |error: std::io::Error| format!("{inside} cannot be written: {error}");
        let text = match std::fs::read_to_string(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            read => read.map_err(failed)?,
        };
        let text = written(&text, model.as_str(), reading)?;
        let fresh = path.with_extension(format!("json-{}", std::process::id()));
        std::fs::write(&fresh, text)
            .and_then(|()| std::fs::rename(&fresh, &path))
            .map_err(failed)?;
        self.assets_seen_at = f64::NEG_INFINITY;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_of_one_model_leaves_the_others_as_they_are() {
        let z_up = Reading {
            up: Some(Up::Z),
            unit_cm: Some(2.54),
        };
        let one = written("", "meshes/a.obj", z_up).unwrap();
        let two = written(&one, "meshes/b.glb", z_up).unwrap();
        let plain: String = two.split_whitespace().collect();
        assert!(plain.contains("\"unit_cm\":2.54") && two.contains("meshes/a.obj"));
        let back = written(&two, "meshes/a.obj", Reading::default()).unwrap();
        assert!(!back.contains("meshes/a.obj") && back.contains("meshes/b.glb"));
        assert!(written("[", "meshes/a.obj", z_up).is_err());
    }
}
