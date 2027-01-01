use std::collections::BTreeMap;

use egui::{CollapsingHeader, Grid, RichText, ScrollArea, TextEdit, Ui, vec2};
use tickora_app::pacing::TICK_RATE;
use tickora_core::console::quoted;
use tickora_core::debugging::{Caller, Debugger, Mark, Moment, Named, Order, Ran, Spot, Values};
use tickora_core::path::AssetPath;
use tickora_project::graph::GraphFile;
use tickora_project::{Level, ObjectId};
use tickora_script::{line_of, scripts_of};

use crate::details::call;
use crate::fields::Target;
use crate::open::OpenProject;
use crate::play::Play;
use crate::selection::Selection;
use crate::stops::Stops;

const WIDE: f32 = 640.0;
const SIDE: f32 = 0.28;
const MIDDLE: f32 = 0.4;
const AFTER_THE_TICK: &str = "The picture and Values show the end of this tick";
const LATER: &str = "A change counts from the next tick";
const NOT_PLAYING: &str = "Play the level here to see what runs";
const NOT_TOLD: &str = "This game does not tell its values";
const NO_VALUES: &str = "None";
const LEVEL: &str = "level";

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Wish {
    Order(Order),
    Select(Target),
    See(Mark),
    Function(String),
    Mark(Mark),
    TakeAway(Mark),
    Say(String),
    Forget,
}

#[derive(Default)]
pub struct DebuggerPanel {
    only_chosen: bool,
    typed: BTreeMap<String, String>,
    wishes: Vec<Wish>,
    pub(crate) told: Option<Result<String, String>>,
}

pub(crate) fn where_is(mark: &Mark) -> String {
    match &mark.spot {
        Spot::Line(line) => format!("{}, line {line}", mark.file),
        Spot::Box { function, id } => format!("{}, {function}, box {id}", mark.file),
    }
}

pub(crate) fn mark_of(caller: &Caller) -> Option<Mark> {
    Some(Mark {
        file: caller.file.clone(),
        spot: caller.spot.clone()?,
    })
}

pub(crate) fn function_in(
    project: &OpenProject,
    level: &AssetPath,
    function: &str,
) -> Option<Mark> {
    let mut files = scripts_of(project.project(), level);
    files.find_map(|(file, text)| {
        let line = line_of(text, function)?;
        Some(Mark::line(file, line))
    })
}

fn name_of(level: Option<&Level>, object: &str) -> String {
    let id = ObjectId::new(object).ok();
    let known = id.and_then(|id| level?.object(&id));
    known.map_or_else(|| object.to_string(), |it| it.shown_name().to_string())
}

fn target_of(level: Option<&Level>, object: &str) -> Option<Target> {
    if object == LEVEL {
        return Some(Target::World);
    }
    let id = ObjectId::new(object).ok()?;
    level?.object(&id).map(|_| Target::Object(id))
}

fn id_of(target: Option<&Target>) -> Option<String> {
    match target? {
        Target::Object(id) => Some(id.to_string()),
        Target::World => Some(LEVEL.to_string()),
        Target::Material(_) | Target::Carried(_) => None,
    }
}

fn when(tick: u64) -> String {
    format!("{tick} ({:.2} s)", tick as f64 / TICK_RATE as f64)
}

fn order_for(kind: &str, name: &str, before: &str, typed: &str) -> Result<String, String> {
    let typed = typed.trim();
    let plain = typed.trim_matches('"');
    if name.contains('"') || plain.contains('"') {
        return Err("A name or text with a quotation mark cannot be given here".to_string());
    }
    if kind != "item" {
        return Ok(format!("{kind} {} {}", quoted(name), quoted(plain)));
    }
    let count = |text: &str| text.parse::<u32>();
    let wanted = count(typed).map_err(|_| format!("{typed:?} is no count"))?;
    let now = count(before).unwrap_or(0);
    Ok(if wanted >= now {
        format!("give {} {}", quoted(name), wanted - now)
    } else {
        format!("take {} {}", quoted(name), now - wanted)
    })
}

impl DebuggerPanel {
    pub(crate) fn take_wishes(&mut self) -> Vec<Wish> {
        std::mem::take(&mut self.wishes)
    }

    fn buttons(&mut self, ui: &mut Ui, debugger: &Debugger) {
        let stands = debugger.stands();
        let go = if stands { Order::GoOn } else { Order::Stand };
        let orders = [
            (go, if stands { "Go On" } else { "Stand Still" }, true),
            (Order::NextLine, "Next Line", true),
            (Order::StepOver, "Step Over", true),
            (
                Order::LineBefore,
                "Line Before",
                debugger.has_a_line_before(),
            ),
            (Order::NextTick, "Next Tick", stands),
        ];
        ui.horizontal_wrapped(|ui| {
            for (order, name, can) in orders {
                let button = ui.add_enabled(can, egui::Button::new(name));
                if button.on_hover_text(about(order)).clicked() {
                    self.wishes.push(Wish::Order(order));
                }
            }
            match debugger.now() {
                Some(now) => ui.strong(format!("Stands at {}", where_is(&now.mark))),
                None if stands => ui.strong("The game stands still"),
                None => ui.weak("The game runs"),
            };
        });
    }

    fn moment(&mut self, ui: &mut Ui, level: Option<&Level>, now: &Moment) {
        let cause = &now.cause;
        let object = name_of(level, &cause.object);
        let event = cause.event.as_deref().unwrap_or("a wait or another call");
        let who = cause.who.as_deref().map(|who| name_of(level, who));
        let who = who.map_or_else(String::new, |who| format!(", by {who}"));
        ui.label(format!("In {}, tick {}", now.function, now.tick));
        ui.weak(AFTER_THE_TICK);
        ui.horizontal_wrapped(|ui| {
            ui.weak("Because of");
            if ui.link(&object).clicked()
                && let Some(target) = target_of(level, &cause.object)
            {
                self.wishes.push(Wish::Select(target));
            }
            ui.label(format!("{event}{who}"));
        });
        for caller in now.callers.iter().rev() {
            ui.horizontal_wrapped(|ui| {
                ui.weak("called by");
                let mark = mark_of(caller);
                let place = mark.as_ref().map(where_is);
                let words = place.unwrap_or_else(|| caller.file.clone());
                if ui.link(format!("{}: {words}", caller.function)).clicked()
                    && let Some(mark) = mark
                {
                    self.wishes.push(Wish::See(mark));
                }
            });
        }
        if !now.locals.is_empty() {
            ui.weak("In the function");
            plain_rows(ui, "locals", &now.locals);
        }
        if !now.kept.is_empty() {
            ui.weak("Kept, at this line");
            plain_rows(ui, "kept at the line", &now.kept);
        }
    }

    fn marks(&mut self, ui: &mut Ui, project: &OpenProject, stops: &Stops) {
        for (mark, words) in stops.marks() {
            ui.horizontal_wrapped(|ui| {
                let name = format!("Take away the mark at {}", where_is(mark));
                let button = ui.add(crate::icons::button(ui, crate::icons::REMOVE));
                call(ui, &button, &name);
                if button.on_hover_text("Take this mark away").clicked() {
                    self.wishes.push(Wish::TakeAway(mark.clone()));
                }
                if ui.link(where_is(mark)).clicked() {
                    self.wishes.push(Wish::See(mark.clone()));
                }
                ui.weak(words);
            });
        }
        if stops.marks().len() == 0 {
            ui.weak("Click left of a line number in the Script panel");
        }
        let graphs: Vec<_> = project.project().graphs().collect();
        if graphs.is_empty() {
            return;
        }
        ui.menu_button("Mark a Box of a Graph", |ui| {
            for (file, text) in graphs {
                ui.menu_button(file.as_str(), |ui| self.boxes(ui, stops, file, text));
            }
        });
    }

    fn boxes(&mut self, ui: &mut Ui, stops: &Stops, file: &AssetPath, text: &str) {
        let Ok((graph, _)) = GraphFile::read(text) else {
            ui.weak("This graph cannot be read");
            return;
        };
        for (function, drawn) in &graph.functions {
            ui.menu_button(function, |ui| {
                for id in drawn.boxes.keys() {
                    let mark = Mark::of_a_box(file.as_str(), function, id);
                    if ui.selectable_label(stops.has(&mark), id).clicked() {
                        self.wishes.push(Wish::Mark(mark));
                        ui.close();
                    }
                }
            });
        }
    }

    fn rows(&mut self, ui: &mut Ui, level: Option<&Level>, chosen: Option<&str>, rows: &[Ran]) {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.only_chosen, "Only the chosen object");
            if ui.small_button("Clear").clicked() {
                self.wishes.push(Wish::Forget);
            }
        });
        let only = chosen.filter(|_| self.only_chosen);
        let rows = rows.iter().rev();
        let rows = rows.filter(|row| only.is_none_or(|only| row.object == only));
        Grid::new("what ran")
            .num_columns(4)
            .striped(true)
            .show(ui, |ui| {
                for name in ["Tick", "Times", "Object", "What"] {
                    ui.weak(name);
                }
                ui.end_row();
                for row in rows {
                    self.row(ui, level, row);
                    ui.end_row();
                }
            });
    }

    fn row(&mut self, ui: &mut Ui, level: Option<&Level>, row: &Ran) {
        ui.monospace(when(row.tick));
        ui.monospace(row.times.to_string());
        let object = name_of(level, &row.object);
        match target_of(level, &row.object) {
            Some(target) => {
                let link = ui.link(object).on_hover_text("Select it in the level");
                if link.clicked() {
                    self.wishes.push(Wish::Select(target));
                }
            }
            None => drop(ui.label(object)),
        }
        ui.horizontal(|ui| {
            if let Some(event) = &row.event {
                ui.label(event);
            }
            if let Some(function) = &row.function {
                let link = ui.link(function).on_hover_text("Show where it is written");
                if link.clicked() {
                    self.wishes.push(Wish::Function(function.clone()));
                }
            }
            let color = ui.visuals().warn_fg_color;
            if row.is_mistake {
                ui.colored_label(color, &row.what);
            } else {
                ui.weak(&row.what);
            }
        });
    }

    fn values(&mut self, ui: &mut Ui, project: &OpenProject, chosen: Option<&str>, all: &Values) {
        ui.weak(LATER);
        match &self.told {
            Some(Ok(said)) => drop(ui.label(said)),
            Some(Err(why)) => drop(ui.colored_label(ui.visuals().warn_fg_color, why)),
            None => {}
        }
        self.readings(ui, project, chosen, all);
        for (title, kind, named) in [
            ("Kept by scripts", "value", &all.kept),
            ("Items carried", "item", &all.items),
            ("Meters", "meter", &all.meters),
        ] {
            ui.add_space(4.0);
            ui.strong(title);
            self.changeable(ui, kind, named);
        }
    }

    fn readings(&mut self, ui: &mut Ui, project: &OpenProject, chosen: Option<&str>, all: &Values) {
        let level = project.level();
        let Some(chosen) = chosen.filter(|chosen| *chosen != LEVEL) else {
            ui.weak("Select an object to read it");
            return;
        };
        ui.strong(format!("Readings of {}", name_of(level, chosen)));
        plain_rows(ui, "readings", &all.readings);
        self.actions(ui, project, chosen);
    }

    fn actions(&mut self, ui: &mut Ui, project: &OpenProject, chosen: &str) {
        let id = ObjectId::new(chosen).ok();
        let object = id.and_then(|id| project.level()?.object(&id));
        let kind = object.and_then(|it| project.project().kinds().get(it.kind()));
        let Some(kind) = kind.filter(|kind| !kind.actions().is_empty()) else {
            return;
        };
        ui.menu_button("Do", |ui| {
            for action in kind.actions() {
                if ui.button(crate::fields::title(&action.name)).clicked() {
                    let order = format!("act {} {}", quoted(chosen), action.name);
                    self.wishes.push(Wish::Say(order));
                    ui.close();
                }
            }
        });
    }

    fn changeable(&mut self, ui: &mut Ui, kind: &str, named: &[Named]) {
        if named.is_empty() {
            ui.weak(NO_VALUES);
            return;
        }
        Grid::new(kind).num_columns(2).show(ui, |ui| {
            for (name, value) in named {
                ui.label(name);
                let key = format!("{kind} {name}");
                let mut text = self.typed.get(&key).unwrap_or(value).clone();
                let field = ui.add(TextEdit::singleline(&mut text).desired_width(120.0));
                call(ui, &field, &key);
                if field.has_focus() {
                    self.typed.insert(key, text);
                } else if field.lost_focus() {
                    self.typed.remove(&key);
                    let is_given = ui.input(|input| input.key_pressed(egui::Key::Enter));
                    if is_given && text != *value {
                        match order_for(kind, name, value, &text) {
                            Ok(order) => self.wishes.push(Wish::Say(order)),
                            Err(why) => self.told = Some(Err(why)),
                        }
                    }
                } else {
                    self.typed.remove(&key);
                }
                ui.end_row();
            }
        });
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        project: &OpenProject,
        selection: &Selection,
        stops: &Stops,
        play: Option<&mut Play>,
    ) {
        let chosen = id_of(selection.main());
        let chosen = chosen.as_deref();
        let Some(play) = play else {
            ui.weak(NOT_PLAYING);
            section(ui, "Marks", |ui| self.marks(ui, project, stops));
            return;
        };
        let values = play.values(chosen);
        let level = project.level();
        let watched = play.watched().clone();
        let debugger = watched.borrow();
        self.buttons(ui, &debugger);
        ui.separator();
        let stand = |panel: &mut DebuggerPanel, ui: &mut Ui| {
            if let Some(now) = debugger.now() {
                section(ui, "Here", |ui| panel.moment(ui, level, now));
            }
            section(ui, "Marks", |ui| panel.marks(ui, project, stops));
        };
        let ran = |panel: &mut DebuggerPanel, ui: &mut Ui| {
            section(ui, "What Ran", |ui| {
                panel.rows(ui, level, chosen, debugger.rows());
            });
        };
        let values = |panel: &mut DebuggerPanel, ui: &mut Ui| {
            section(ui, "Values", |ui| match &values {
                Some(values) => panel.values(ui, project, chosen, values),
                None => drop(ui.weak(NOT_TOLD)),
            });
        };
        if ui.available_width() < WIDE {
            scrolled(ui, "all", |ui| {
                stand(self, ui);
                ran(self, ui);
                values(self, ui);
            });
            return;
        }
        let room = ui.available_size();
        ui.horizontal_top(|ui| {
            let mut column = |share: f32, name: &str, show: &mut dyn FnMut(&mut Ui)| {
                let size = vec2(room.x * share, room.y);
                ui.allocate_ui(size, |ui| {
                    ui.set_min_size(size);
                    ui.set_max_width(size.x);
                    ui.vertical(|ui| scrolled(ui, name, show));
                });
            };
            column(SIDE, "stand", &mut |ui| stand(self, ui));
            column(MIDDLE, "ran", &mut |ui| ran(self, ui));
            column(SIDE, "values", &mut |ui| values(self, ui));
        });
    }
}

fn about(order: Order) -> &'static str {
    match order {
        Order::Stand => "Stop the game where it is",
        Order::GoOn => "Run to the next mark",
        Order::NextLine => "To the next line or box that runs, into a function that is called",
        Order::StepOver => "To the next line or box here, past the functions that this one calls",
        Order::LineBefore => "Back to the line that ran before this one, to read its values",
        Order::NextTick => "Let the game run for a sixtieth of a second",
    }
}

fn section(ui: &mut Ui, name: &str, show: impl FnOnce(&mut Ui)) {
    CollapsingHeader::new(RichText::new(name).strong())
        .id_salt(("debugger", name))
        .default_open(true)
        .show(ui, show);
}

fn scrolled(ui: &mut Ui, name: &str, show: impl FnOnce(&mut Ui)) {
    ScrollArea::both()
        .id_salt(("debugger", name))
        .auto_shrink([false, false])
        .show(ui, show);
}

fn plain_rows(ui: &mut Ui, name: &str, named: &[Named]) {
    if named.is_empty() {
        ui.weak(NO_VALUES);
        return;
    }
    Grid::new(name).num_columns(2).show(ui, |ui| {
        for (name, value) in named {
            ui.label(name);
            ui.monospace(value);
            ui.end_row();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_value_becomes_the_line_the_console_knows() {
        let said = |kind, name, before, typed| order_for(kind, name, before, typed).unwrap();
        assert_eq!(said("value", "bangs", "1", "3"), "value bangs 3");
        assert_eq!(
            said("value", "last word", "\"a\"", "\"b c\""),
            "value \"last word\" \"b c\""
        );
        assert_eq!(said("meter", "fear", "1", "20.5"), "meter fear 20.5");
        assert_eq!(said("item", "oil", "1", "4"), "give oil 3");
        assert_eq!(said("item", "oil", "4", "1"), "take oil 3");
        assert!(order_for("item", "oil", "4", "-1").is_err());
        assert!(order_for("value", "a", "1", "b\"c").is_err());
    }
}
