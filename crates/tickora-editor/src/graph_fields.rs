use egui::{Rect, RichText, Ui, vec2};
use tickora_core::path::AssetPath;
use tickora_project::graph::{FASTEST, LONGEST_BLEND, Step};
use tickora_project::{Hundredths, Type, Unit, Value};

use crate::details::{Details, words};
use crate::fields::{BoxSpot, Entry, Slot, Target, title};
use crate::graph_edits::{self, Slot as Part};
use crate::graph_menu::{self, Actor};
use crate::graph_view::LINE;
use crate::look;
use crate::when::{LONGEST_WAIT, Listable, combo, searched};

const SHARE_OF_A_LABEL: f32 = 0.38;
const BETWEEN: f32 = 2.0;

#[derive(Default)]
pub(crate) struct Cast {
    pub actors: Vec<Actor>,
    pub functions: Vec<String>,
}

pub(crate) struct Pen<'a> {
    pub form: &'a mut Details,
    pub file: &'a AssetPath,
    pub function: &'a str,
    pub cast: &'a Cast,
}

impl Listable for Actor {
    fn label(&self) -> &str {
        &self.label
    }

    fn kind(&self) -> &str {
        &self.kind
    }
}

fn told_wrong(ui: &Ui, text: &str) -> RichText {
    RichText::new(text).color(ui.visuals().warn_fg_color)
}

fn object(
    ui: &mut Ui,
    place: Rect,
    label: &str,
    cast: &Cast,
    (step, now): (&Step, &str),
) -> Option<Step> {
    let known = cast.actors.iter().find(|actor| actor.id == now);
    let shown = match known {
        Some(actor) => RichText::new(&actor.label),
        None => told_wrong(ui, now),
    };
    let mut new = None;
    combo(ui, place, label, shown, |ui| {
        for actor in searched(ui, &cast.actors) {
            let step = match step {
                Step::Do { action, .. } => {
                    let same = actor.actions.iter().find(|it| it.name == *action);
                    let action = same.or(actor.actions.first());
                    action.map(|action| graph_menu::told_to(actor, action))
                }
                Step::Ask {
                    reading, compared, ..
                } => {
                    let same = actor.readings.iter().find(|it| it.name == *reading);
                    let asked = same.or(actor.readings.first());
                    asked.map(|asked| match graph_menu::asked(actor, asked) {
                        Step::Ask {
                            object,
                            reading,
                            compared: Some(first),
                        } => Step::Ask {
                            object,
                            reading,
                            compared: compared.clone().or(Some(first)),
                        },
                        step => step,
                    })
                }
                _ => None,
            };
            let Some(step) = step else {
                continue;
            };
            let entry = ui.selectable_label(actor.id == now, &actor.label);
            if entry.on_hover_text(title(&actor.kind)).clicked() {
                new = Some(step);
                ui.close();
            }
        }
    });
    new
}

fn deed(ui: &mut Ui, place: Rect, label: &str, cast: &Cast, step: &Step) -> Option<Step> {
    let (object, now) = match step {
        Step::Do { object, action } => (object, action),
        Step::Ask {
            object, reading, ..
        } => (object, reading),
        _ => return None,
    };
    let known = cast.actors.iter().find(|actor| actor.id == *object);
    let choices: Vec<(&str, &str, Step)> = match (known, step) {
        (Some(actor), Step::Do { .. }) => {
            let actions = actor.actions.iter();
            let choice = |it: &'_ tickora_project::Word| graph_menu::told_to(actor, it);
            actions
                .map(|it| (it.name.as_str(), it.help.as_str(), choice(it)))
                .collect()
        }
        (Some(actor), _) => {
            let readings = actor.readings.iter();
            readings
                .map(|it| {
                    let step = graph_menu::asked(actor, it);
                    (it.name.as_str(), it.help.as_str(), step)
                })
                .collect()
        }
        (None, _) => Vec::new(),
    };
    let shown = if choices.iter().any(|(name, ..)| name == now) {
        RichText::new(title(now))
    } else {
        told_wrong(ui, &title(now))
    };
    let mut new = None;
    combo(ui, place, label, shown, |ui| {
        for (name, help, step) in choices {
            let entry = ui.selectable_label(name == now, title(name));
            if entry.on_hover_text(help).clicked() && name != now {
                new = Some(step);
                ui.close();
            }
        }
    });
    new
}

fn listed(
    ui: &mut Ui,
    place: Rect,
    label: &str,
    now: &str,
    choices: impl IntoIterator<Item = String>,
) -> Option<String> {
    let choices: Vec<String> = choices.into_iter().collect();
    let shown = if choices.iter().any(|it| it == now) {
        RichText::new(now)
    } else {
        told_wrong(ui, now)
    };
    let mut new = None;
    combo(ui, place, label, shown, |ui| {
        for choice in choices {
            if ui.selectable_label(choice == now, &choice).clicked() {
                new = Some(choice);
                ui.close();
            }
        }
    });
    new.filter(|new| new != now)
}

impl Pen<'_> {
    pub fn fields(
        &mut self,
        ui: &mut Ui,
        room: Rect,
        id: &str,
        name: &str,
        step: &Step,
    ) -> Option<Step> {
        let mut new = None;
        ui.push_id(id, |ui| {
            for (row, part) in graph_edits::slots(step).into_iter().enumerate() {
                let top = room.top() + row as f32 * LINE;
                let size = vec2(room.width(), LINE - BETWEEN);
                let line = Rect::from_min_size(egui::pos2(room.left(), top), size);
                let label = format!("{name}: {}", part.label());
                let changed = self.field(ui, line, id, &label, (step, part));
                new = changed.or(new.take());
            }
        });
        new
    }

    fn field(
        &mut self,
        ui: &mut Ui,
        line: Rect,
        id: &str,
        label: &str,
        (step, part): (&Step, Part),
    ) -> Option<Step> {
        let cast = self.cast;
        let now = graph_edits::shown(step, part);
        match part {
            Part::Object => return object(ui, line, label, cast, (step, &now)),
            Part::Does | Part::Asks => return deed(ui, line, label, cast, step),
            _ => {}
        }
        let split = line.left() + line.width() * SHARE_OF_A_LABEL;
        let (left, place) = line.split_left_right_at_x(split);
        let quiet = look::of(ui.ctx()).colors.quiet_text;
        words(ui, left, part.label(), quiet);
        let picked = match part {
            Part::Function => listed(ui, place, label, &now, cast.functions.iter().cloned()),
            Part::Of => {
                let all = graph_edits::whose_waits().map(str::to_string);
                listed(ui, place, label, &now, all)
            }
            Part::Repeats | Part::InStep => {
                let all = graph_edits::yes_or_no().map(str::to_string);
                listed(ui, place, label, &now, all)
            }
            Part::Is => {
                let all = graph_edits::ways().iter();
                listed(ui, place, label, &now, all.map(|(_, it)| it.to_string()))
            }
            _ => {
                let entry = self.entry(id, label, (step, part), now);
                let target = Target::Carried(self.file.clone());
                self.form.value(ui, place, &target, &entry);
                None
            }
        };
        let changed = graph_edits::put(step, part, &picked?);
        changed.map_err(|reason| self.form.refuse(reason)).ok()
    }

    fn entry(&self, id: &str, label: &str, (step, part): (&Step, Part), now: String) -> Entry {
        let (takes, unit, value) = match step {
            Step::Wait(seconds) => (
                Type::Fixed {
                    min: Hundredths::ZERO,
                    max: LONGEST_WAIT,
                },
                Unit::Seconds,
                Value::Fixed(seconds.hundredths()),
            ),
            Step::Blend(seconds) => (
                Type::Fixed {
                    min: Hundredths::ZERO,
                    max: LONGEST_BLEND,
                },
                Unit::Seconds,
                Value::Fixed(seconds.hundredths()),
            ),
            Step::Play { speed, .. } if part == Part::Speed => (
                Type::Fixed {
                    min: Hundredths::whole(1),
                    max: FASTEST,
                },
                Unit::Percent,
                Value::Fixed(speed.hundredths()),
            ),
            _ => (Type::Text, Unit::None, Value::Text(now)),
        };
        Entry {
            slot: Slot::Box(BoxSpot {
                function: self.function.to_string(),
                id: id.to_string(),
                part,
            }),
            label: label.to_string(),
            help: String::new(),
            takes,
            unit,
            value,
            default: None,
        }
    }
}
