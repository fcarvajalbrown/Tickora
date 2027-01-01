use std::collections::BTreeMap;

use egui::{Rect, RichText, Ui, vec2};
use tickora_core::path::AssetPath;
use tickora_project::graph::{Function, Given, Input, Run, Sort, Step, of_an_input};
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
const PICKER: f32 = 30.0;
const WRITTEN_HERE: &str = "Written here";

#[derive(Default)]
pub(crate) struct Signature {
    pub takes: Vec<Input>,
    pub gives: Option<Sort>,
}

#[derive(Default)]
pub(crate) struct Cast {
    pub actors: Vec<Actor>,
    pub functions: Vec<String>,
    pub signatures: BTreeMap<String, Signature>,
}

pub(crate) enum Changed {
    Step(Step),
    Fed { entry: String, from: Option<String> },
}

impl Cast {
    pub fn fill(&self, run: &mut Run) {
        let mut before = std::mem::take(&mut run.with);
        let known = self.signatures.get(&run.function);
        for input in known.iter().flat_map(|known| &known.takes) {
            let first = input.sort.first_value();
            let sort = std::mem::discriminant(&first);
            let is_of_the_sort = |given: &Given| std::mem::discriminant(given) == sort;
            let given = before.remove(&input.name).filter(is_of_the_sort);
            run.with
                .insert(input.name.clone(), given.unwrap_or(first));
        }
    }
}

pub(crate) struct Pen<'a> {
    pub form: &'a mut Details,
    pub file: &'a AssetPath,
    pub function: &'a str,
    pub drawn: &'a Function,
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

fn whom(ui: &mut Ui, place: Rect, label: &str, cast: &Cast, now: &str) -> Option<String> {
    let known = cast.actors.iter().find(|actor| actor.id == now);
    let shown = match known {
        Some(actor) => RichText::new(&actor.label),
        None => told_wrong(ui, now),
    };
    let mut new = None;
    combo(ui, place, label, shown, |ui| {
        for actor in searched(ui, &cast.actors) {
            let entry = ui.selectable_label(actor.id == now, &actor.label);
            if entry.on_hover_text(title(&actor.kind)).clicked() {
                new = Some(actor.id.clone());
                ui.close();
            }
        }
    });
    new.filter(|new| new != now)
}

impl Pen<'_> {
    fn sort_of_an_input(&self, step: &Step, part: Part) -> Option<Sort> {
        let Step::Run(run) = step else {
            return None;
        };
        let name = part.entry(step)?;
        let known = self.cast.signatures.get(&run.function)?;
        let mut takes = known.takes.iter();
        takes.find(|input| input.name == name).map(|it| it.sort)
    }

    fn wanted(&self, step: &Step, part: Part) -> Option<Sort> {
        match part {
            Part::Object => Some(Sort::Object),
            Part::Seconds | Part::Add => Some(Sort::Number),
            Part::Said => Some(Sort::Text),
            Part::Gives => self.drawn.gives,
            Part::With(_) => self.sort_of_an_input(step, part),
            _ => None,
        }
    }

    fn sources(&self, id: &str, wanted: Option<Sort>) -> Vec<(String, String)> {
        let fits = |sort: Sort| wanted.is_none_or(|wanted| wanted == sort);
        let inputs = self.drawn.takes.iter().filter(|input| fits(input.sort));
        let inputs = inputs.map(|input| (of_an_input(&input.name), input.name.clone()));
        let boxes = self.drawn.boxes.iter().filter(|(other, _)| *other != id);
        let given = boxes.filter_map(|(other, one)| {
            let Step::Run(run) = &one.step else {
                return None;
            };
            let gives = self.cast.signatures.get(&run.function)?.gives?;
            fits(gives).then(|| (other.clone(), format!("what {} gives", run.function)))
        });
        inputs.chain(given).collect()
    }

    fn led_into(
        &self,
        ui: &mut Ui,
        line: Rect,
        label: &str,
        (id, step, part): (&str, &Step, Part),
    ) -> (Option<Rect>, Option<Changed>) {
        let Some(entry) = part.entry(step) else {
            return (Some(line), None);
        };
        let now = self.drawn.fed(id, entry);
        let sources = self.sources(id, self.wanted(step, part));
        if sources.is_empty() && now.is_none() {
            return (Some(line), None);
        }
        let (left, right) = line.split_left_right_at_x(line.right() - PICKER);
        let mut new = None;
        let picker = format!("{label}, where from");
        combo(ui, right, &picker, RichText::new(""), |ui| {
            if ui.selectable_label(now.is_none(), WRITTEN_HERE).clicked() {
                new = Some(None);
                ui.close();
            }
            for (source, shown) in &sources {
                let is_it = now == Some(source.as_str());
                if ui.selectable_label(is_it, shown).clicked() {
                    new = Some(Some(source.clone()));
                    ui.close();
                }
            }
        });
        let changed = new.map(|from| Changed::Fed {
            entry: entry.to_string(),
            from,
        });
        let Some(now) = now else {
            return (Some(left), changed);
        };
        let split = left.left() + left.width() * SHARE_OF_A_LABEL;
        let (name, place) = left.split_left_right_at_x(split);
        let look = look::of(ui.ctx());
        let colors = &look.colors;
        words(
            ui,
            name,
            graph_edits::label_of(step, part),
            colors.quiet_text,
        );
        let known = sources.iter().find(|(source, _)| source == now);
        match known {
            Some((_, shown)) => words(ui, place, shown, colors.bright_text),
            None => words(ui, place, now, colors.warning),
        };
        (None, changed)
    }

    pub fn fields(
        &mut self,
        ui: &mut Ui,
        room: Rect,
        id: &str,
        name: &str,
        step: &Step,
    ) -> Option<Changed> {
        let mut new = None;
        ui.push_id(id, |ui| {
            for (row, part) in graph_edits::slots(step).into_iter().enumerate() {
                let top = room.top() + row as f32 * LINE;
                let size = vec2(room.width(), LINE - BETWEEN);
                let line = Rect::from_min_size(egui::pos2(room.left(), top), size);
                let label = format!("{name}: {}", graph_edits::label_of(step, part));
                let (line, led) = self.led_into(ui, line, &label, (id, step, part));
                let changed = line.and_then(|line| {
                    let changed = self.field(ui, line, id, &label, (step, part));
                    changed.map(Changed::Step)
                });
                new = led.or(changed).or(new.take());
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
        words(ui, left, graph_edits::label_of(step, part), quiet);
        let picked = match part {
            Part::Function => listed(ui, place, label, &now, cast.functions.iter().cloned()),
            Part::With(_) if self.sort_of_an_input(step, part) == Some(Sort::Object) => {
                whom(ui, place, label, cast, &now)
            }
            Part::GoesOn => {
                let all = graph_edits::when_it_goes_on().map(str::to_string);
                listed(ui, place, label, &now, all)
            }
            Part::Of => {
                let all = graph_edits::whose_waits().map(str::to_string);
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
        let mut changed = changed.map_err(|reason| self.form.refuse(reason)).ok()?;
        if let (Part::Function, Step::Run(run)) = (part, &mut changed) {
            cast.fill(run);
        }
        Some(changed)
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
