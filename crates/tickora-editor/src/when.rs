use egui::containers::menu::{MenuButton, MenuConfig};
use egui::{
    Align2, Checkbox, ComboBox, PopupCloseBehavior, Rect, Response, RichText, ScrollArea, Sense,
    TextEdit, TextStyle, Ui, UiBuilder, vec2,
};
use tickora_project::{Hundredths, Kind, Level, Object, ObjectId, Type, Unit, Value, Word, a};
use tickora_script::rows::{Row, Whom};
use tickora_script::wiring::{self, Change, Happening, Owner, Steps, Wiring};

use crate::details::{Details, call, words};
use crate::fields::{Entry, Slot, Target, shown_name, target_name, title};
use crate::icons;
use crate::look;
use crate::open::OpenProject;

pub(crate) const WHEN: &str = "When Something Happens";
pub(crate) const REACHED: &str = "Changed By";
const TALLEST_LIST: f32 = 320.0;
const MANY: usize = 12;
const FIRST_WAIT: Hundredths = Hundredths::whole(1);
const LONGEST_WAIT: Hundredths = Hundredths::whole(3_600);
const FIRST_WORDS: &str = "...";
const OBJECT_SHARE: f32 = 0.55;
const SHARE_OF_A_NAME: f32 = 0.62;
const COMMON: [&str; 2] = ["switch_on", "switch_off"];

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Step {
    Add(Row),
    Remove(usize),
    Put(usize, Row),
    Earlier(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Deal {
    Event(Change),
    Step(usize, Step),
}

pub(crate) struct Asked {
    owner: Target,
    deal: Deal,
    name: String,
}

pub(crate) struct Wired {
    at: u64,
    target: Target,
    happenings: Vec<Told>,
    reached: Vec<Reached>,
    to_choose: Vec<String>,
    things: Vec<Thing>,
    own_actions: Vec<Word>,
    endings: Vec<Word>,
}

struct Told {
    happening: Happening,
    also: Vec<String>,
    troubles: Vec<Option<String>>,
    tells: Vec<Option<ObjectId>>,
}

struct Reached {
    from: Target,
    who: String,
    says: String,
}

#[derive(Clone)]
struct Thing {
    id: ObjectId,
    called: String,
    label: String,
    kind: String,
    actions: Vec<Word>,
}

fn owner(target: &Target) -> Owner {
    match target {
        Target::World => Owner::Level,
        Target::Object(id) => Owner::Object(id.clone()),
    }
}

fn target(owner: &Owner) -> Target {
    match owner {
        Owner::Level => Target::World,
        Owner::Object(id) => Target::Object(id.clone()),
    }
}

fn whose(level: &Level, target: &Target) -> String {
    match target {
        Target::World => "the level".to_string(),
        object => target_name(level, object),
    }
}

fn actions(kind: &Kind) -> Vec<Word> {
    let all = kind.actions().iter().cloned();
    let (common, own): (Vec<Word>, Vec<Word>) =
        all.partition(|word| COMMON.contains(&word.name.as_str()));
    own.into_iter().chain(common).collect()
}

fn things(project: &OpenProject, level: &Level, but: &Target) -> Vec<Thing> {
    let kinds = project.project().kinds();
    let thing = |object: &Object| {
        let actions = kinds.get(object.kind()).map(actions)?;
        let called = wiring::called(level, object);
        let name = shown_name(object);
        let label = if called == name {
            name.to_string()
        } else {
            format!("{name} ({called})")
        };
        (!actions.is_empty()).then(|| Thing {
            id: object.id().clone(),
            called,
            label,
            kind: object.kind().to_string(),
            actions,
        })
    };
    let is_other = |object: &&Object| *but != Target::Object(object.id().clone());
    let mut things: Vec<Thing> = level.objects().filter(is_other).filter_map(thing).collect();
    things.sort_by_key(|thing| thing.label.to_lowercase());
    things
}

fn said(row: &Row) -> String {
    match row {
        Row::Do { whom, action } => {
            let action = title(action);
            match whom {
                Whom::Me => format!("{action} Itself"),
                Whom::Level => format!("The Player: {}", ending(&action)),
                Whom::Object(name) => format!("{action} {name}"),
            }
        }
        Row::Say(_) => "Show Words".to_string(),
        Row::Wait(_) | Row::After { .. } => "Wait".to_string(),
    }
}

fn ending(action: &str) -> &str {
    match action {
        "Win" => "Wins",
        "Lose" => "Loses",
        other => other,
    }
}

fn kind_of<'a>(project: &'a OpenProject, chosen: &Target) -> Option<&'a Kind> {
    let kinds = project.project().kinds();
    match chosen {
        Target::World => Some(kinds.world()),
        Target::Object(id) => kinds.get(project.level()?.object(id)?.kind()),
    }
}

impl Wired {
    fn of(project: &OpenProject, chosen: &Target) -> Option<Wired> {
        let (level, file) = (project.level()?, project.file());
        let wiring = Wiring::of(project.project(), file)?;
        let me = owner(chosen);
        let happenings = wiring.happenings(&me).into_iter().map(|happening| {
            let rows = match &happening.steps {
                Steps::Rows(rows) => rows.as_slice(),
                _ => &[],
            };
            let also = happening.also_run_by.iter();
            let tells = rows.iter().map(|row| match row {
                Row::Do {
                    whom: Whom::Object(name),
                    ..
                } => wiring::find(level, name).ok().map(|it| it.id().clone()),
                _ => None,
            });
            Told {
                tells: tells.collect(),
                troubles: rows.iter().map(|row| wiring.trouble(&me, row)).collect(),
                also: also.map(|it| whose(level, &target(it))).collect(),
                happening,
            }
        });
        let links = wiring.links();
        let mine = |link: &&wiring::Link| Target::Object(link.to.clone()) == *chosen;
        let reached = links.iter().filter(mine).map(|link| {
            let from = target(&link.from);
            Reached {
                who: whose(level, &from),
                says: format!("{}: {}", title(&link.when), title(&link.action)),
                from,
            }
        });
        Some(Wired {
            at: project.revision(),
            target: chosen.clone(),
            happenings: happenings.collect(),
            reached: reached.collect(),
            to_choose: wiring.to_choose().iter().map(ToString::to_string).collect(),
            things: things(project, level, chosen),
            own_actions: kind_of(project, chosen).map(actions).unwrap_or_default(),
            endings: project.project().kinds().world().actions().to_vec(),
        })
    }
}

fn changed(mut rows: Vec<Row>, step: Step) -> Vec<Row> {
    match step {
        Step::Add(row) => rows.push(row),
        Step::Put(at, row) if at < rows.len() => rows[at] = row,
        Step::Remove(at) if at < rows.len() => {
            rows.remove(at);
        }
        Step::Earlier(at) if at > 0 && at < rows.len() => rows.swap(at, at - 1),
        _ => {}
    }
    rows
}

fn rows_at(project: &OpenProject, owner: &Owner, place: usize) -> Result<Vec<Row>, String> {
    let gone = "this event is no longer there";
    let wiring = Wiring::of(project.project(), project.file()).ok_or("no level is open")?;
    let happenings = wiring.happenings(owner);
    let mut mine = happenings.into_iter().filter(|it| it.place == Some(place));
    match mine.next().ok_or(gone)?.steps {
        Steps::Rows(rows) => Ok(rows),
        _ => Err("these steps cannot be changed here".to_string()),
    }
}

fn run(project: &mut OpenProject, chosen: &Target, deal: Deal, name: &str) -> Result<(), String> {
    let me = owner(chosen);
    let change = match deal {
        Deal::Event(change) => change,
        Deal::Step(place, step) => Change::Steps {
            place,
            rows: changed(rows_at(project, &me, place)?, step),
        },
    };
    let commands = Wiring::of(project.project(), project.file())
        .ok_or("no level is open")?
        .commands(&me, change)?;
    project
        .run(tickora_project::Author::Person, name, commands)
        .map(|_| ())
        .map_err(|refusal| refusal.to_string())
}

pub(crate) fn grant(project: &mut OpenProject, asked: Asked) -> Result<(), String> {
    let level = project.level().ok_or("no level is open")?;
    let name = format!("{} {}", asked.name, whose(level, &asked.owner));
    run(project, &asked.owner, asked.deal, &name)
}

pub(crate) fn write_step(
    project: &mut OpenProject,
    chosen: &Target,
    (place, at): (usize, usize),
    value: Option<&Value>,
) -> Result<(), String> {
    let rows = rows_at(project, &owner(chosen), place)?;
    let row = match (rows.get(at), value) {
        (Some(Row::Say(_)), Some(Value::Text(text))) => Row::Say(text.clone()),
        (Some(Row::Wait(_)), Some(Value::Fixed(seconds))) => Row::Wait(*seconds),
        (Some(Row::After { run, .. }), Some(Value::Fixed(seconds))) => Row::After {
            seconds: *seconds,
            run: run.clone(),
        },
        _ => return Err("this step is no longer there".to_string()),
    };
    let level = project.level().ok_or("no level is open")?;
    let name = format!("Set {} of {}", said(&row), whose(level, chosen));
    run(
        project,
        chosen,
        Deal::Step(place, Step::Put(at, row)),
        &name,
    )
}

fn entry(place: usize, at: usize, row: &Row, label: String) -> Option<Entry> {
    let (takes, unit, value) = match row {
        Row::Say(text) => (Type::Text, Unit::None, Value::Text(text.clone())),
        Row::Wait(seconds) | Row::After { seconds, .. } => (
            Type::Fixed {
                min: Hundredths::ZERO,
                max: LONGEST_WAIT,
            },
            Unit::Seconds,
            Value::Fixed(*seconds),
        ),
        Row::Do { .. } => return None,
    };
    Some(Entry {
        slot: Slot::Step(place, at),
        label,
        help: String::new(),
        takes,
        unit,
        value,
        default: None,
    })
}

fn searched<'a>(ui: &mut Ui, things: &'a [Thing]) -> Vec<&'a Thing> {
    if things.len() <= MANY {
        return things.iter().collect();
    }
    let id = ui.scope_id().with("search");
    let mut wanted: String = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    let field = TextEdit::singleline(&mut wanted).hint_text("Search");
    let field = ui.add(field.id(id.with("field")));
    if ui.memory(|memory| memory.focused().is_none()) {
        field.request_focus();
    }
    call(ui, &field, "Search the objects");
    ui.data_mut(|data| data.insert_temp(id, wanted.clone()));
    let wanted = wanted.trim().to_lowercase();
    let fits = |thing: &&Thing| {
        thing.label.to_lowercase().contains(&wanted)
            || title(&thing.kind).to_lowercase().contains(&wanted)
    };
    things.iter().filter(fits).collect()
}

fn icon_button(ui: &mut Ui, place: Rect, icon: &str, label: &str, about: &str) -> bool {
    let look = look::of(ui.ctx());
    let button = ui.interact(place, ui.scope_id().with((label, "button")), Sense::click());
    let color = if button.hovered() || button.has_focus() {
        look.colors.bright_text
    } else {
        look.colors.quiet_text
    };
    icons::draw(
        ui.painter(),
        place.center(),
        look.sizes.small_icon,
        icon,
        color,
    );
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    button.on_hover_text(about).clicked()
}

fn combo(
    ui: &mut Ui,
    place: Rect,
    label: &str,
    now: RichText,
    list: impl FnOnce(&mut Ui),
) -> Response {
    let builder = UiBuilder::new().max_rect(place).id_salt(label);
    let shown = ui.scope_builder(builder, |ui| {
        ui.spacing_mut().button_padding.y = 0.0;
        ui.spacing_mut().interact_size.y = place.height();
        ComboBox::from_id_salt(label)
            .width(place.width())
            .height(TALLEST_LIST)
            .truncate()
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .selected_text(now)
            .show_ui(ui, list)
            .response
    });
    call(ui, &shown.inner, label);
    shown.inner
}

fn action_menu(ui: &mut Ui, actions: &[Word]) -> Option<String> {
    let mut chosen = None;
    for action in actions {
        let button = ui.button(title(&action.name)).on_hover_text(&action.help);
        if button.clicked() {
            chosen = Some(action.name.clone());
        }
    }
    chosen
}

impl Details {
    fn ask(&mut self, chosen: &Target, deal: Deal, name: String) {
        self.asked.push(Asked {
            owner: chosen.clone(),
            deal,
            name,
        });
    }

    pub(crate) fn wire(&mut self, ui: &mut Ui, project: &OpenProject, chosen: &Target) {
        let is_known = |wired: &Wired| wired.at == project.revision() && wired.target == *chosen;
        if !self.wired.as_ref().is_some_and(is_known) {
            self.wired = Wired::of(project, chosen);
        }
        let Some(wired) = self.wired.take() else {
            return;
        };
        let kind = kind_of(project, chosen);
        let events = kind.map_or(&[][..], Kind::events);
        if !events.is_empty() || !wired.happenings.is_empty() {
            let about = "What it does to other things when something happens to it";
            if self.heading(ui, WHEN, about) {
                self.events(ui, project, chosen, kind, &wired);
                ui.add_space(look::of(ui.ctx()).sizes.between_high);
            }
        }
        if !wired.reached.is_empty() {
            let about = "What tells this object to do something";
            if self.heading(ui, REACHED, about) {
                self.reached(ui, &wired.reached);
            }
        }
        self.wired = Some(wired);
    }

    fn reached(&mut self, ui: &mut Ui, reached: &[Reached]) {
        for one in reached {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(look::of(ui.ctx()).sizes.between_wide);
                let button = ui.small_button(&one.who);
                if button.on_hover_text("Select it").clicked() {
                    self.goes_to = Some(one.from.clone());
                }
                ui.label(&one.says);
            });
        }
        ui.add_space(look::of(ui.ctx()).sizes.between_high);
    }

    fn events(
        &mut self,
        ui: &mut Ui,
        project: &OpenProject,
        chosen: &Target,
        kind: Option<&Kind>,
        wired: &Wired,
    ) {
        let events = kind.map_or(&[][..], Kind::events);
        for told in &wired.happenings {
            let event = events.iter().find(|it| it.name == told.happening.when);
            ui.push_id((told.happening.place, &told.happening.run), |ui| {
                self.happening(ui, project, chosen, wired, told, event);
            });
        }
        ui.horizontal(|ui| {
            ui.add_space(look::of(ui.ctx()).sizes.between_wide);
            let button = ui.menu_button("+ Add an event", |ui| {
                for event in events {
                    let words = format!("{}: {}", title(&event.name), lower(&event.help));
                    if ui.button(words).clicked() {
                        let when = event.name.clone();
                        let name = format!("Add {} to", title(&when));
                        self.ask(chosen, Deal::Event(Change::Add { when }), name);
                    }
                }
            });
            let about = "Choose what has to happen first, then what is done";
            button.response.on_hover_text(about);
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn happening(
        &mut self,
        ui: &mut Ui,
        project: &OpenProject,
        chosen: &Target,
        wired: &Wired,
        told: &Told,
        event: Option<&Word>,
    ) {
        let look = look::of(ui.ctx());
        let (sizes, warn) = (&look.sizes, ui.visuals().warn_fg_color);
        let happening = &told.happening;
        let when = title(&happening.when);
        let size = vec2(ui.available_width(), sizes.field);
        let (strip, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter()
            .rect_filled(strip, look.round(), look.colors.field);
        let font = TextStyle::Button.resolve(ui.style());
        let left = strip.left_center() + vec2(sizes.between_wide, 0.0);
        let ends = ui.painter().text(
            left,
            Align2::LEFT_CENTER,
            &when,
            font,
            look.colors.bright_text,
        );
        let end = strip.with_min_x(strip.right() - sizes.reset);
        let help = strip
            .with_min_x(ends.right() + sizes.between_wide)
            .with_max_x(end.left());
        let (help_text, color) = match event {
            Some(event) => (lower(&event.help), look.colors.quiet_text),
            None => (
                format!("{} has no such event", a_kind(project, chosen)),
                warn,
            ),
        };
        words(ui, help, &help_text, color).on_hover_text(&help_text);
        let Some(place) = happening.place else {
            indented(ui, |ui| {
                let words = "It comes from the kind of this object, so every one has it";
                ui.weak(words);
            });
            return;
        };
        let label = format!("Remove {when}");
        if icon_button(
            ui,
            end,
            icons::REMOVE,
            &label,
            "Remove this event and its steps",
        ) {
            let name = format!("Remove {when} of");
            self.ask(chosen, Deal::Event(Change::Remove { place }), name);
        }
        indented(ui, |ui| {
            let mut once = happening.once;
            let label = "Only the first time";
            let field = ui.add(Checkbox::new(&mut once, label));
            call(ui, &field, &format!("{when}: {label}"));
            if field.clicked() {
                let name = format!("Set Only the First Time of {when} of");
                self.ask(chosen, Deal::Event(Change::Once { place, once }), name);
            }
        });
        if !told.also.is_empty() {
            indented(ui, |ui| {
                let others = told.also.join(", ");
                ui.weak(format!("Shared with {others}: a change here changes both"));
                let button = ui.small_button("Give this one its own");
                if button.clicked() {
                    let name = format!("Separate {when} of");
                    self.ask(chosen, Deal::Event(Change::Separate { place }), name);
                }
            });
        }
        let run = &happening.run;
        match &happening.steps {
            Steps::Rows(rows) => {
                if rows.is_empty() {
                    indented(ui, |ui| ui.weak("Nothing is done yet"));
                }
                for (at, row) in rows.iter().enumerate() {
                    ui.push_id(at, |ui| {
                        let known = told.tells.get(at).and_then(Option::as_ref);
                        self.step(ui, chosen, wired, (place, at), (row, known), &when);
                    });
                    if let Some(trouble) = told.troubles.get(at).and_then(Option::as_ref) {
                        told_wrong(ui, trouble);
                    }
                }
                indented(ui, |ui| {
                    let stays = PopupCloseBehavior::CloseOnClickOutside;
                    let config = MenuConfig::new().close_behavior(stays);
                    MenuButton::new("+ Do something")
                        .config(config)
                        .ui(ui, |ui| {
                            self.what_to_do(ui, chosen, wired, place);
                            if rows.is_empty() {
                                self.other_steps(ui, chosen, wired, place, run);
                            }
                        });
                });
            }
            Steps::Text { file, line } => {
                let line = line
                    .map(|line| format!(", line {line}"))
                    .unwrap_or_default();
                indented(ui, |ui| {
                    ui.label(format!("{run} is written as text in {file}{line}"));
                });
                self.choose_others(ui, chosen, wired, place, run);
            }
            Steps::Missing => {
                let words = format!("The steps {run:?} are in no script, so nothing is done.");
                told_wrong(ui, &words);
                indented(ui, |ui| {
                    if ui.small_button("Start them here").clicked() {
                        let name = format!("Start {when} of");
                        self.ask(chosen, Deal::Event(Change::Start { place }), name);
                    }
                });
                self.choose_others(ui, chosen, wired, place, run);
            }
            Steps::Unreadable(reason) => {
                told_wrong(ui, reason);
            }
        }
        ui.add_space(sizes.between_high);
    }

    fn choose_others(
        &mut self,
        ui: &mut Ui,
        chosen: &Target,
        wired: &Wired,
        place: usize,
        run: &str,
    ) {
        indented(ui, |ui| self.other_steps(ui, chosen, wired, place, run));
    }

    fn other_steps(
        &mut self,
        ui: &mut Ui,
        chosen: &Target,
        wired: &Wired,
        place: usize,
        run: &str,
    ) {
        let others: Vec<&String> = wired.to_choose.iter().filter(|it| *it != run).collect();
        if others.is_empty() {
            return;
        }
        ui.menu_button("Use steps that exist", |ui| {
            scrolled(ui, |ui| {
                for other in others {
                    if ui.button(other).clicked() {
                        ui.close();
                        let run = other.clone();
                        let name = format!("Use {run} in");
                        self.ask(chosen, Deal::Event(Change::Run { place, run }), name);
                    }
                }
            });
        });
    }

    fn what_to_do(&mut self, ui: &mut Ui, chosen: &Target, wired: &Wired, place: usize) {
        let mut row = None;
        let things = searched(ui, &wired.things);
        if wired.things.is_empty() {
            ui.weak("Place a door, a lamp or a sound first");
        }
        scrolled(ui, |ui| {
            for thing in things {
                let about = title(&thing.kind);
                let menu = ui.menu_button(&thing.label, |ui| action_menu(ui, &thing.actions));
                menu.response.on_hover_text(about);
                if let Some(action) = menu.inner.flatten() {
                    let whom = Whom::Object(thing.called.clone());
                    row = Some(Row::Do { whom, action });
                }
            }
        });
        ui.separator();
        let own = &wired.own_actions;
        if matches!(chosen, Target::Object(_)) && !own.is_empty() {
            let menu = ui.menu_button("This object itself", |ui| action_menu(ui, own));
            if let Some(action) = menu.inner.flatten() {
                let whom = Whom::Me;
                row = Some(Row::Do { whom, action });
            }
        }
        let menu = ui.menu_button("The player", |ui| {
            let mut chosen = None;
            for word in &wired.endings {
                let name = title(&word.name);
                if ui.button(ending(&name)).on_hover_text(&word.help).clicked() {
                    chosen = Some(word.name.clone());
                }
            }
            chosen
        });
        if let Some(action) = menu.inner.flatten() {
            let whom = Whom::Level;
            row = Some(Row::Do { whom, action });
        }
        let about = "Shown to the player for 4 seconds";
        if ui.button("Show words").on_hover_text(about).clicked() {
            row = Some(Row::Say(FIRST_WORDS.to_string()));
        }
        let about = "What stands below it is done later";
        if ui.button("Wait").on_hover_text(about).clicked() {
            row = Some(Row::Wait(FIRST_WAIT));
        }
        if let Some(row) = row {
            ui.close();
            let name = format!("Add {} to", said(&row));
            self.ask(chosen, Deal::Step(place, Step::Add(row)), name);
        }
    }

    fn step(
        &mut self,
        ui: &mut Ui,
        chosen: &Target,
        wired: &Wired,
        (place, at): (usize, usize),
        (row, known): (&Row, Option<&ObjectId>),
        when: &str,
    ) {
        let look = look::of(ui.ctx());
        let sizes = &look.sizes;
        let size = vec2(ui.available_width(), sizes.field);
        let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
        let whole = whole.with_min_x(whole.left() + 2.0 * sizes.between_wide);
        let end = whole.with_min_x(whole.right() - sizes.reset);
        let up = end.translate(vec2(-sizes.reset, 0.0));
        let inner = whole.with_max_x(up.left() - sizes.between_high);
        let split = inner.left() + inner.width() * OBJECT_SHARE;
        let left = inner.with_max_x(split - sizes.between_high);
        let right = inner.with_min_x(split);
        let number = at + 1;
        let label = format!("{when}, step {number}");
        let does = said(row);
        let about = "Remove this step";
        if icon_button(ui, end, icons::REMOVE, &format!("Remove {label}"), about) {
            let name = format!("Remove {does} of");
            self.ask(chosen, Deal::Step(place, Step::Remove(at)), name);
        }
        let about = "Do this step earlier";
        if at > 0 && icon_button(ui, up, icons::EARLIER, &format!("Earlier {label}"), about) {
            let name = format!("Move {does} of");
            self.ask(chosen, Deal::Step(place, Step::Earlier(at)), name);
        }
        let new = match row {
            Row::Do { whom, action } => {
                let known = known.and_then(|id| wired.things.iter().find(|it| it.id == *id));
                told_to(ui, wired, (left, right), &label, (whom, action, known))
            }
            _ => {
                let what = if matches!(row, Row::Say(_)) {
                    "Show words"
                } else {
                    "Wait"
                };
                let narrow = left.with_max_x(left.left() + left.width() * SHARE_OF_A_NAME);
                words(ui, narrow, what, look.colors.text);
                let mut place_of_value = inner.with_min_x(narrow.right() + sizes.between_high);
                if let Row::After { run, .. } = row {
                    place_of_value.max.x = split;
                    let words_place = right.with_min_x(split + sizes.between_high);
                    let then = format!("then {run}");
                    words(ui, words_place, &then, look.colors.quiet_text).on_hover_text(&then);
                }
                if let Some(entry) = entry(place, at, row, label.clone()) {
                    self.value(ui, place_of_value, chosen, &entry);
                }
                None
            }
        };
        if let Some(new) = new {
            let name = format!("Change {does} to {} of", said(&new));
            self.ask(chosen, Deal::Step(place, Step::Put(at, new)), name);
        }
    }
}

fn told_to(
    ui: &mut Ui,
    wired: &Wired,
    (left, right): (Rect, Rect),
    label: &str,
    (whom, action, known): (&Whom, &String, Option<&Thing>),
) -> Option<Row> {
    let warn = ui.visuals().warn_fg_color;
    let now = match (whom, known) {
        (Whom::Me, _) => RichText::new("This object itself"),
        (Whom::Level, _) => RichText::new("The player"),
        (Whom::Object(_), Some(thing)) => RichText::new(&thing.label),
        (Whom::Object(name), None) => RichText::new(name).color(warn),
    };
    let mut new = None;
    combo(ui, left, &format!("{label}: object"), now, |ui| {
        for thing in searched(ui, &wired.things) {
            let is_now = known.is_some_and(|it| it.called == thing.called);
            let entry = ui.selectable_label(is_now, &thing.label);
            if entry.on_hover_text(title(&thing.kind)).clicked() {
                let keeps = thing.actions.iter().find(|it| it.name == *action);
                let word = keeps.or(thing.actions.first());
                new = word.map(|word| Row::Do {
                    whom: Whom::Object(thing.called.clone()),
                    action: word.name.clone(),
                });
                ui.close();
            }
        }
    });
    let actions = match whom {
        Whom::Object(_) => known.map_or(&[][..], |thing| &thing.actions),
        Whom::Level => &wired.endings,
        Whom::Me => &wired.own_actions,
    };
    let shown = |name: &str| match whom {
        Whom::Level => ending(&title(name)).to_string(),
        _ => title(name),
    };
    let can = actions.iter().any(|it| it.name == *action);
    let mut now = RichText::new(shown(action));
    if !can {
        now = now.color(warn);
    }
    combo(ui, right, &format!("{label}: does"), now, |ui| {
        for word in actions {
            let entry = ui.selectable_label(word.name == *action, shown(&word.name));
            if entry.on_hover_text(&word.help).clicked() {
                new = Some(Row::Do {
                    whom: whom.clone(),
                    action: word.name.clone(),
                });
                ui.close();
            }
        }
    });
    new
}

fn a_kind(project: &OpenProject, chosen: &Target) -> String {
    let level = project.level();
    match chosen {
        Target::World => "The level".to_string(),
        Target::Object(id) => level
            .and_then(|level| level.object(id))
            .map_or_else(String::new, |object| a(object.kind())),
    }
}

fn lower(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(char::to_lowercase);
    first.into_iter().flatten().chain(letters).collect()
}

fn indented<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let wide = 2.0 * look::of(ui.ctx()).sizes.between_wide;
    ui.horizontal_wrapped(|ui| {
        ui.add_space(wide);
        add(ui)
    })
    .inner
}

fn told_wrong(ui: &mut Ui, words: &str) {
    let warn = ui.visuals().warn_fg_color;
    let wide = 2.0 * look::of(ui.ctx()).sizes.between_wide;
    ui.horizontal(|ui| {
        ui.add_space(wide);
        ui.vertical(|ui| ui.colored_label(warn, words));
    });
}

fn scrolled(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ScrollArea::vertical()
        .max_height(TALLEST_LIST)
        .show(ui, add);
}
