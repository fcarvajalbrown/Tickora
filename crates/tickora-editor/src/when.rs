use std::collections::{BTreeMap, BTreeSet};

use egui::containers::menu::{MenuButton, MenuConfig};
use egui::{
    Align2, Checkbox, ComboBox, PopupCloseBehavior, Rect, Response, RichText, ScrollArea, Sense,
    TextEdit, TextStyle, Ui, UiBuilder, vec2,
};
use tickora_core::path::AssetPath;
use tickora_core::rng::Rng;
use tickora_project::graph::GraphFile;
use tickora_project::{
    Author, Command, Edit, Hundredths, Items, Kind, Level, Object, ObjectId, Type, Unit, Value,
    Warning, Word, a, graph_of, items_of, missing_item, script_of,
};
use tickora_script::rows::{Fact, Row, Script, Test, Whom};
use tickora_script::wiring::{self, Change, Happening, Owner, Steps, Wiring};

use crate::details::{Details, call, words};
use crate::fields::{Entry, Slot, Spot, Target, shown_name, target_name, title};
use crate::graph_edits::{self, Act};
use crate::icons;
use crate::look;
use crate::open::OpenProject;
use crate::picking::{Picking, Wants};

pub(crate) const WHEN: &str = "When Something Happens";
pub(crate) const REACHED: &str = "Changed By";
pub(crate) const TALLEST_LIST: f32 = 320.0;
pub(crate) const MANY: usize = 12;
const FIRST_WAIT: Hundredths = Hundredths::whole(1);
pub(crate) const LONGEST_WAIT: Hundredths = Hundredths::whole(3_600);
const FIRST_WORDS: &str = "...";
const OBJECT_SHARE: f32 = 0.55;
const SHARE_OF_ONLY_IF: f32 = 0.2;
const SHARE_OF_A_NAME: f32 = 0.62;
const POINT_AT: &str = "Click it in the view";
const REMEMBER: &str = "Remember";
const IS_ON: &str = "is_on";
const COMMON: [&str; 2] = ["switch_on", "switch_off"];

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Step {
    Add(Option<usize>, Row),
    Remove(Spot),
    Put(Spot, Row),
    Earlier(Spot),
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
    own_facts: Vec<Word>,
    endings: Vec<Word>,
    earlier: Vec<Earlier>,
    remembered: BTreeSet<String>,
    drawn: BTreeSet<String>,
    items: Items,
}

const MOST_TO_CHOOSE: u32 = 5;

struct Earlier {
    owner: Owner,
    place: usize,
    label: String,
    is_shown_as: Option<String>,
}

struct Told {
    happening: Happening,
    also: Vec<String>,
    memory: String,
    troubles: BTreeMap<Spot, String>,
    speaks_of: BTreeMap<Spot, ObjectId>,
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
    facts: Vec<Word>,
}

pub(crate) fn owner(target: &Target) -> Owner {
    match target {
        Target::World | Target::Material(_) | Target::Carried(_) => Owner::Level,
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

pub(crate) fn actions(kind: &Kind) -> Vec<Word> {
    let all = kind.actions().iter().cloned();
    let (common, own): (Vec<Word>, Vec<Word>) =
        all.partition(|word| COMMON.contains(&word.name.as_str()));
    own.into_iter().chain(common).collect()
}

pub(crate) fn facts(kind: &Kind) -> Vec<Word> {
    let facts = wiring::facts(kind).map(|it| Word {
        name: it.name.clone(),
        help: it.help.clone(),
    });
    let (common, own): (Vec<Word>, Vec<Word>) = facts.partition(|word| word.name == IS_ON);
    own.into_iter().chain(common).collect()
}

fn asked(reading: &str, is: bool) -> String {
    let words = reading.replace('_', " ");
    match (reading, words.strip_prefix("is ")) {
        ("is_carried", _) if is => "the player has it".to_string(),
        ("is_carried", _) => "the player does not have it".to_string(),
        (_, Some(what)) if is => format!("is {what}"),
        (_, Some(what)) => format!("is not {what}"),
        (_, None) if is => words,
        (_, None) => format!("not {words}"),
    }
}

fn happened(is: bool) -> &'static str {
    if is {
        "happened before"
    } else {
        "did not happen before"
    }
}

fn carried(least: u32, is: bool) -> String {
    match (least, is) {
        (0..=1, true) => "the player has it".to_string(),
        (0..=1, false) => "the player does not have it".to_string(),
        (_, true) => format!("the player has {least} or more"),
        (_, false) => format!("the player has fewer than {least}"),
    }
}

fn condition(test: &Test) -> String {
    match &test.fact {
        Fact::Carries { item, least } => format!("{}: {}", title(item), carried(*least, test.is)),
        Fact::Remembered(name) => format!("{name} {}", happened(test.is)),
        Fact::Reads { whom, reading } => {
            let whom = match whom {
                Whom::Me => "This object",
                Whom::Level => "The level",
                Whom::Object(name) => name,
            };
            format!("{whom} {}", asked(reading, test.is))
        }
    }
}

fn each(place: usize, rows: &[Row]) -> impl Iterator<Item = (Spot, &Row)> {
    rows.iter().enumerate().flat_map(move |(row, shown)| {
        let spot = move |inside| Spot {
            event: place,
            row,
            inside,
        };
        let within = match shown {
            Row::OnlyIf { otherwise, .. } => otherwise.as_slice(),
            _ => &[],
        };
        let within = within.iter().enumerate();
        std::iter::once((spot(None), shown))
            .chain(within.map(move |(at, row)| (spot(Some(at)), row)))
    })
}

fn spoken_of(row: &Row) -> Option<&str> {
    let whom = match row {
        Row::Do { whom, .. } => whom,
        Row::OnlyIf {
            test:
                Test {
                    fact: Fact::Reads { whom, .. },
                    ..
                },
            ..
        } => whom,
        _ => return None,
    };
    match whom {
        Whom::Object(name) => Some(name),
        Whom::Me | Whom::Level => None,
    }
}

fn things(project: &OpenProject, level: &Level, but: &Target) -> Vec<Thing> {
    let kinds = project.project().kinds();
    let thing = |object: &Object| {
        let kind = kinds.get(object.kind())?;
        let (actions, facts) = (actions(kind), facts(kind));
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
            facts,
        })
    };
    let is_other = |object: &&Object| *but != Target::Object(object.id().clone());
    let mut things: Vec<Thing> = level.objects().filter(is_other).filter_map(thing).collect();
    things.sort_by_key(|thing| thing.label.to_lowercase());
    things
}

pub(crate) fn said(row: &Row) -> String {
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
        Row::Remember(_) => REMEMBER.to_string(),
        Row::OnlyIf { test, .. } => format!("Only If {}", condition(test)),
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
        Target::Material(_) | Target::Carried(_) => None,
    }
}

impl Wired {
    fn of(project: &OpenProject, chosen: &Target) -> Option<Wired> {
        let (level, file) = (project.level()?, project.file());
        let wiring = Wiring::of(project.project(), file)?;
        let me = owner(chosen);
        let (items, unread) = items_of(project.project());
        let happenings = wiring.happenings(&me).into_iter().map(|happening| {
            let rows = match (&happening.steps, happening.place) {
                (Steps::Rows(rows), Some(_)) => rows.as_slice(),
                _ => &[],
            };
            let place = happening.place.unwrap_or_default();
            let also = happening.also_run_by.iter();
            let speaks_of = |(spot, row)| {
                let found = wiring::find(level, spoken_of(row)?).ok()?;
                Some((spot, found.id().clone()))
            };
            let trouble = |(spot, row)| {
                let trouble = wiring
                    .trouble(&me, row)
                    .or_else(|| no_item(&items, &unread, row));
                Some((spot, trouble?))
            };
            Told {
                speaks_of: each(place, rows).filter_map(speaks_of).collect(),
                troubles: each(place, rows).filter_map(trouble).collect(),
                memory: happening
                    .place
                    .map_or_else(String::new, |place| wiring.name_of_a_memory(&me, place)),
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
            own_facts: kind_of(project, chosen).map(facts).unwrap_or_default(),
            earlier: earlier(&wiring, level),
            remembered: wiring.remembered(),
            drawn: drawn(project),
            items,
            endings: project.project().kinds().world().actions().to_vec(),
        })
    }
}

fn no_item(items: &Items, unread: &[Warning], row: &Row) -> Option<String> {
    let Row::OnlyIf { test, .. } = row else {
        return None;
    };
    let Fact::Carries { item, .. } = &test.fact else {
        return None;
    };
    missing_item(items, unread, item).map(|reason| format!("{reason}. Choose another."))
}

fn earlier(wiring: &Wiring, level: &Level) -> Vec<Earlier> {
    let owners = level.objects().map(|it| Owner::Object(it.id().clone()));
    let owners = std::iter::once(Owner::Level).chain(owners);
    let events = owners.flat_map(|owner| {
        let happenings = wiring.happenings(&owner).into_iter();
        happenings.filter_map(move |it| {
            let Steps::Rows(rows) = it.steps else {
                return None;
            };
            let whose = match &owner {
                Owner::Level => "The level".to_string(),
                object => whose(level, &target(object)),
            };
            Some(Earlier {
                owner: owner.clone(),
                place: it.place?,
                label: format!("{whose}: {}", title(&it.when)),
                is_shown_as: match rows.first() {
                    Some(Row::Remember(name)) => Some(name.clone()),
                    _ => None,
                },
            })
        })
    });
    events.collect()
}

fn changed(mut rows: Vec<Row>, step: Step) -> Vec<Row> {
    let (inside, step) = match step {
        Step::Add(inside, row) => (inside, Step::Add(None, row)),
        Step::Remove(spot) => (spot.inside.map(|_| spot.row), Step::Remove(spot)),
        Step::Earlier(spot) => (spot.inside.map(|_| spot.row), Step::Earlier(spot)),
        Step::Put(spot, row) => (spot.inside.map(|_| spot.row), Step::Put(spot, row)),
    };
    let within = match inside {
        None => &mut rows,
        Some(at) => match rows.get_mut(at) {
            Some(Row::OnlyIf { otherwise, .. }) => otherwise,
            _ => return rows,
        },
    };
    let at = |spot: Spot| spot.inside.unwrap_or(spot.row);
    match step {
        Step::Add(_, row) => within.push(row),
        Step::Put(spot, row) if at(spot) < within.len() => within[at(spot)] = row,
        Step::Remove(spot) if at(spot) < within.len() => {
            within.remove(at(spot));
        }
        Step::Earlier(spot) if at(spot) > 0 && at(spot) < within.len() => {
            within.swap(at(spot), at(spot) - 1);
        }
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

pub(crate) fn row_at(project: &OpenProject, owner: &Owner, spot: Spot) -> Result<Row, String> {
    let rows = rows_at(project, owner, spot.event)?;
    let found = each(spot.event, &rows).find(|(at, _)| *at == spot);
    let row = found.map(|(_, row)| row.clone());
    row.ok_or("this step is no longer there".to_string())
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
    spot: Spot,
    value: Option<&Value>,
) -> Result<(), String> {
    let row = match (row_at(project, &owner(chosen), spot)?, value) {
        (Row::Remember(_), Some(Value::Text(name))) => Row::Remember(name.clone()),
        (Row::Say(_), Some(Value::Text(text))) => Row::Say(text.clone()),
        (Row::Wait(_), Some(Value::Fixed(seconds))) => Row::Wait(*seconds),
        (Row::After { run, .. }, Some(Value::Fixed(seconds))) => Row::After {
            seconds: *seconds,
            run,
        },
        _ => return Err("this step is no longer there".to_string()),
    };
    let level = project.level().ok_or("no level is open")?;
    let name = format!("Set {} of {}", said(&row), whose(level, chosen));
    run(
        project,
        chosen,
        Deal::Step(spot.event, Step::Put(spot, row)),
        &name,
    )
}

fn entry(spot: Spot, row: &Row, label: String) -> Option<Entry> {
    let (takes, unit, value) = match row {
        Row::Say(text) | Row::Remember(text) => (Type::Text, Unit::None, Value::Text(text.clone())),
        Row::Wait(seconds) | Row::After { seconds, .. } => (
            Type::Fixed {
                min: Hundredths::ZERO,
                max: LONGEST_WAIT,
            },
            Unit::Seconds,
            Value::Fixed(*seconds),
        ),
        Row::Do { .. } | Row::OnlyIf { .. } => return None,
    };
    Some(Entry {
        slot: Slot::Step(spot),
        label,
        help: String::new(),
        takes,
        unit,
        value,
        default: None,
    })
}

pub(crate) trait Listable {
    fn label(&self) -> &str;
    fn kind(&self) -> &str;
}

impl Listable for Thing {
    fn label(&self) -> &str {
        &self.label
    }

    fn kind(&self) -> &str {
        &self.kind
    }
}

pub(crate) fn searched<'a, T: Listable>(ui: &mut Ui, things: &'a [T]) -> Vec<&'a T> {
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
    let fits = |thing: &&T| {
        thing.label().to_lowercase().contains(&wanted)
            || title(thing.kind()).to_lowercase().contains(&wanted)
    };
    things.iter().filter(fits).collect()
}

pub(crate) fn icon_button(ui: &mut Ui, place: Rect, icon: &str, label: &str, about: &str) -> bool {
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

pub(crate) fn combo(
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

fn fact_menu(ui: &mut Ui, facts: &[Word]) -> Option<(String, bool)> {
    let mut chosen = None;
    for is in [true, false] {
        for fact in facts {
            let button = ui.button(asked(&fact.name, is)).on_hover_text(&fact.help);
            if button.clicked() {
                chosen = Some((fact.name.clone(), is));
            }
        }
    }
    chosen
}

fn menu(label: &str) -> MenuButton<'_> {
    let stays = PopupCloseBehavior::CloseOnClickOutside;
    MenuButton::new(label).config(MenuConfig::new().close_behavior(stays))
}

#[derive(Clone, Copy)]
struct Listed<'a> {
    chosen: &'a Target,
    wired: &'a Wired,
    told: &'a Told,
    when: &'a str,
}

impl Details {
    pub(crate) fn ask(&mut self, chosen: &Target, deal: Deal, name: String) {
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
        if wired.drawn.contains(run) {
            indented(ui, |ui| {
                ui.label(format!("{run} is drawn as a graph"));
                let about = "See and change its boxes and wires in the Graph panel";
                if ui
                    .small_button("Open the Graph")
                    .on_hover_text(about)
                    .clicked()
                {
                    self.opens_graph = Some(run.clone());
                }
            });
            self.choose_others(ui, chosen, wired, place, run);
            ui.add_space(sizes.between_high);
            return;
        }
        match &happening.steps {
            Steps::Rows(rows) => {
                if rows.is_empty() {
                    indented(ui, |ui| ui.weak("Nothing is done yet"));
                }
                let steps = Listed {
                    chosen,
                    wired,
                    told,
                    when: &when,
                };
                for (at, row) in rows.iter().enumerate() {
                    let spot = Spot {
                        event: place,
                        row: at,
                        inside: None,
                    };
                    self.step(ui, &steps, spot, row);
                    if let Row::OnlyIf { otherwise, .. } = row {
                        self.otherwise(ui, &steps, spot, otherwise);
                    }
                }
                indented(ui, |ui| {
                    menu("+ Do something").ui(ui, |ui| {
                        self.what_to_do(ui, &steps, place, None);
                        if rows.is_empty() {
                            self.other_steps(ui, chosen, wired, place, run);
                        }
                    });
                    let about = "What stands below it is done only then";
                    let (button, _) = menu("+ Only if").ui(ui, |ui| {
                        self.what_to_ask(ui, &steps, place);
                    });
                    button.on_hover_text(about);
                    if rows.is_empty() {
                        self.offer_a_graph(ui, chosen, place, run);
                    }
                });
            }
            Steps::Text { file, line } => {
                let of_line = line.map(|line| format!(", line {line}"));
                let of_line = of_line.unwrap_or_default();
                indented(ui, |ui| {
                    ui.label(format!("{run} is written as text in {file}{of_line}"));
                    self.offer_the_script(ui, Some(file), *line);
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
                indented(ui, |ui| self.offer_the_script(ui, None, None));
            }
        }
        ui.add_space(sizes.between_high);
    }

    fn offer_the_script(&mut self, ui: &mut Ui, file: Option<&String>, line: Option<usize>) {
        let about = "See and change it in the Script panel";
        if ui
            .small_button("Open the Script")
            .on_hover_text(about)
            .clicked()
        {
            self.script
                .open(file.and_then(|it| AssetPath::new(it).ok()), line);
            self.opens_script = true;
        }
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

    fn otherwise(&mut self, ui: &mut Ui, steps: &Listed, spot: Spot, rows: &[Row]) {
        let words = if rows.is_empty() {
            "If not, nothing below is done"
        } else {
            "If not, only this is done:"
        };
        deeper(ui, |ui| ui.weak(words));
        for (at, row) in rows.iter().enumerate() {
            let inside = Some(at);
            self.step(ui, steps, Spot { inside, ..spot }, row);
        }
        deeper(ui, |ui| {
            let offer = if rows.is_empty() {
                "+ If not, do"
            } else {
                "+ And do"
            };
            let label = format!("{}, step {}: if not", steps.when, spot.row + 1);
            let (button, _) = menu(offer).ui(ui, |ui| {
                self.what_to_do(ui, steps, spot.event, Some(spot.row));
            });
            call(ui, &button, &label);
        });
    }

    fn offer_to_point(&mut self, ui: &mut Ui, chosen: &Target, wants: Wants) {
        let about = "Then click a door, a lamp or a sound where it stands";
        if ui.button(POINT_AT).on_hover_text(about).clicked() {
            ui.close();
            self.picking = Some(Picking::new(chosen, wants));
        }
        ui.separator();
    }

    fn what_to_ask(&mut self, ui: &mut Ui, steps: &Listed, place: usize) {
        let (chosen, wired) = (steps.chosen, steps.wired);
        let mut test = None;
        self.offer_to_point(ui, chosen, Wants::Asked { place });
        let things = searched(ui, &wired.things);
        scrolled(ui, |ui| {
            for thing in things {
                let menu = ui.menu_button(&thing.label, |ui| fact_menu(ui, &thing.facts));
                menu.response.on_hover_text(title(&thing.kind));
                if let Some((reading, is)) = menu.inner.flatten() {
                    let whom = Whom::Object(thing.called.clone());
                    let fact = Fact::Reads { whom, reading };
                    test = Some(Test { fact, is });
                }
            }
        });
        ui.separator();
        if matches!(chosen, Target::Object(_)) && !wired.own_facts.is_empty() {
            let own = &wired.own_facts;
            let menu = ui.menu_button("This object itself", |ui| fact_menu(ui, own));
            if let Some((reading, is)) = menu.inner.flatten() {
                let whom = Whom::Me;
                let fact = Fact::Reads { whom, reading };
                test = Some(Test { fact, is });
            }
        }
        if !wired.items.is_empty() {
            ui.menu_button("The player carries", |ui| {
                scrolled(ui, |ui| {
                    for (item, about) in wired.items.iter() {
                        if ui.button(&about.label).on_hover_text(item).clicked() {
                            let fact = Fact::Carries {
                                item: item.clone(),
                                least: 1,
                            };
                            test = Some(Test { fact, is: true });
                        }
                    }
                });
            });
        }
        let mut earlier = None;
        ui.menu_button("Something happened before", |ui| {
            scrolled(ui, |ui| {
                for one in &wired.earlier {
                    let is_this = one.owner == owner(chosen) && one.place == place;
                    let label = if is_this {
                        "This itself, so not the first time"
                    } else {
                        &one.label
                    };
                    if ui.button(label).clicked() {
                        earlier = Some(one);
                    }
                }
                let is_shown = |name: &String| {
                    wired
                        .earlier
                        .iter()
                        .any(|it| it.is_shown_as.as_ref() == Some(name))
                };
                for name in wired.remembered.iter().filter(|name| !is_shown(name)) {
                    if ui.button(name).clicked() {
                        let fact = Fact::Remembered(name.clone());
                        test = Some(Test { fact, is: true });
                    }
                }
            });
        });
        if let Some(earlier) = earlier {
            ui.close();
            let name = format!("Add Only If {} Happened Before to", earlier.label);
            let change = Change::OnlyAfter {
                place,
                of: earlier.owner.clone(),
                happening: earlier.place,
            };
            self.ask(chosen, Deal::Event(change), name);
        }
        if let Some(test) = test {
            ui.close();
            let otherwise = Vec::new();
            let row = Row::OnlyIf { test, otherwise };
            let name = format!("Add {} to", said(&row));
            self.ask(chosen, Deal::Step(place, Step::Add(None, row)), name);
        }
    }

    fn what_to_do(&mut self, ui: &mut Ui, steps: &Listed, place: usize, inside: Option<usize>) {
        let (chosen, wired) = (steps.chosen, steps.wired);
        let mut row = None;
        self.offer_to_point(ui, chosen, Wants::Told { place, inside });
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
        if inside.is_none() && ui.button("Wait").on_hover_text(about).clicked() {
            row = Some(Row::Wait(FIRST_WAIT));
        }
        let about = "So that a later \"Only if\" can ask whether it happened";
        if ui.button("Remember this").on_hover_text(about).clicked() {
            row = Some(Row::Remember(steps.told.memory.clone()));
        }
        if let Some(row) = row {
            ui.close();
            let name = format!("Add {} to", said(&row));
            self.ask(chosen, Deal::Step(place, Step::Add(inside, row)), name);
        }
    }

    fn step(&mut self, ui: &mut Ui, steps: &Listed, spot: Spot, row: &Row) {
        ui.push_id((spot.row, spot.inside), |ui| {
            self.step_line(ui, steps, spot, row);
        });
        if let Some(trouble) = steps.told.troubles.get(&spot) {
            told_wrong(ui, trouble);
        }
    }

    fn step_line(&mut self, ui: &mut Ui, steps: &Listed, spot: Spot, row: &Row) {
        let Listed {
            chosen,
            wired,
            told,
            when,
        } = *steps;
        let place = spot.event;
        let known = told.speaks_of.get(&spot);
        let known = known.and_then(|id| wired.things.iter().find(|it| it.id == *id));
        let depth = if spot.inside.is_some() { 4.0 } else { 2.0 };
        let look = look::of(ui.ctx());
        let sizes = &look.sizes;
        let size = vec2(ui.available_width(), sizes.field);
        let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
        let is_asking = matches!(row, Row::OnlyIf { .. });
        let below = is_asking.then(|| ui.allocate_exact_size(size, Sense::hover()).0);
        let whole = whole.with_min_x(whole.left() + depth * sizes.between_wide);
        let end = whole.with_min_x(whole.right() - sizes.reset);
        let up = end.translate(vec2(-sizes.reset, 0.0));
        let inner = whole.with_max_x(up.left() - sizes.between_high);
        let split = inner.left() + inner.width() * OBJECT_SHARE;
        let left = inner.with_max_x(split - sizes.between_high);
        let right = inner.with_min_x(split);
        let number = spot.row + 1;
        let label = match spot.inside {
            None => format!("{when}, step {number}"),
            Some(at) => format!("{when}, step {number}, if not {}", at + 1),
        };
        let does = said(row);
        let about = "Remove this step";
        if icon_button(ui, end, icons::REMOVE, &format!("Remove {label}"), about) {
            let name = format!("Remove {does} of");
            self.ask(chosen, Deal::Step(place, Step::Remove(spot)), name);
        }
        let about = "Do this step earlier";
        if spot.inside.unwrap_or(spot.row) > 0
            && icon_button(ui, up, icons::EARLIER, &format!("Earlier {label}"), about)
        {
            let name = format!("Move {does} of");
            self.ask(chosen, Deal::Step(place, Step::Earlier(spot)), name);
        }
        let (mut left, right) = match below {
            None => (left, right),
            Some(below) => {
                words(ui, inner, "Only if", look.colors.text);
                let object = inner.left() + inner.width() * SHARE_OF_ONLY_IF;
                let answer = below.with_min_x(object).with_max_x(inner.right());
                (inner.with_min_x(object), answer)
            }
        };
        if matches!(row, Row::Do { .. } | Row::OnlyIf { .. }) {
            let point = left.with_min_x(left.right() - sizes.reset);
            left.max.x = point.left();
            let wants = Wants::Other(spot);
            let is_asked = |it: &Picking| it.is_for(chosen, wants);
            let is_asked = self.picking.as_ref().is_some_and(is_asked);
            let about = "Point at it: then click the thing you mean where it stands";
            let label = format!("{label}: point at it");
            if icon_button(ui, point, icons::POINT_AT, &label, about) {
                self.picking = (!is_asked).then(|| Picking::new(chosen, wants));
            }
        }
        let new = match row {
            Row::OnlyIf { test, otherwise } => {
                let test = tested(ui, wired, (left, right), &label, (test, known));
                test.map(|test| Row::OnlyIf {
                    test,
                    otherwise: otherwise.clone(),
                })
            }
            Row::Do { whom, action } => {
                told_to(ui, wired, (left, right), &label, (whom, action, known))
            }
            _ => {
                let what = match row {
                    Row::Say(_) => "Show words",
                    Row::Remember(_) => REMEMBER,
                    _ => "Wait",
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
                if let Some(entry) = entry(spot, row, label.clone()) {
                    self.value(ui, place_of_value, chosen, &entry);
                }
                None
            }
        };
        if let Some(new) = new {
            let name = format!("Change {does} to {} of", said(&new));
            self.ask(chosen, Deal::Step(place, Step::Put(spot, new)), name);
        }
    }
}

fn tested(
    ui: &mut Ui,
    wired: &Wired,
    (left, right): (Rect, Rect),
    label: &str,
    (test, known): (&Test, Option<&Thing>),
) -> Option<Test> {
    let warn = ui.visuals().warn_fg_color;
    let now = match (&test.fact, known) {
        (Fact::Remembered(name), _) if wired.remembered.contains(name) => RichText::new(name),
        (Fact::Remembered(name), _) => RichText::new(name).color(warn),
        (Fact::Carries { item, .. }, _) => match wired.items.get(item) {
            Some(about) => RichText::new(&about.label),
            None => RichText::new(item).color(warn),
        },
        (Fact::Reads { whom, .. }, known) => match (whom, known) {
            (Whom::Me, _) => RichText::new("This object itself"),
            (Whom::Level, _) => RichText::new("The level").color(warn),
            (Whom::Object(_), Some(thing)) => RichText::new(&thing.label),
            (Whom::Object(name), None) => RichText::new(name).color(warn),
        },
    };
    let mut new = None;
    combo(ui, left, &format!("{label}: object"), now, |ui| {
        for thing in searched(ui, &wired.things) {
            let is_now = known.is_some_and(|it| it.called == thing.called);
            let entry = ui.selectable_label(is_now, &thing.label);
            if entry.on_hover_text(title(&thing.kind)).clicked() {
                let same = |it: &&Word| matches!(&test.fact, Fact::Reads { reading, .. } if *reading == it.name);
                let fact = thing.facts.iter().find(same).or(thing.facts.first());
                new = fact.map(|word| Test {
                    fact: Fact::Reads {
                        whom: Whom::Object(thing.called.clone()),
                        reading: word.name.clone(),
                    },
                    is: test.is,
                });
                ui.close();
            }
        }
        if !wired.remembered.is_empty() {
            ui.separator();
        }
        for name in &wired.remembered {
            let fact = Fact::Remembered(name.clone());
            if ui.selectable_label(test.fact == fact, name).clicked() {
                new = Some(Test { fact, is: test.is });
                ui.close();
            }
        }
        if !wired.items.is_empty() {
            ui.separator();
        }
        for (item, about) in wired.items.iter() {
            let least = match &test.fact {
                Fact::Carries { least, .. } => *least,
                _ => 1,
            };
            let fact = Fact::Carries {
                item: item.clone(),
                least,
            };
            let is_now = test.fact == fact;
            if ui.selectable_label(is_now, &about.label).clicked() {
                new = Some(Test { fact, is: test.is });
                ui.close();
            }
        }
    });
    let answers: Vec<(Fact, String, &str)> = match &test.fact {
        Fact::Remembered(_) | Fact::Carries { .. } => Vec::new(),
        Fact::Reads { whom, .. } => {
            let facts = match whom {
                Whom::Object(_) => known.map_or(&[][..], |thing| &thing.facts),
                Whom::Me => &wired.own_facts,
                Whom::Level => &[],
            };
            let asks = |word: &'_ Word| Fact::Reads {
                whom: whom.clone(),
                reading: word.name.clone(),
            };
            facts
                .iter()
                .map(|word| (asks(word), word.name.clone(), word.help.as_str()))
                .collect()
        }
    };
    let (shown, can) = match &test.fact {
        Fact::Remembered(_) => (happened(test.is).to_string(), true),
        Fact::Carries { least, .. } => (carried(*least, test.is), true),
        Fact::Reads { reading, .. } => (
            asked(reading, test.is),
            answers.iter().any(|(fact, ..)| *fact == test.fact),
        ),
    };
    let mut now = RichText::new(shown);
    if !can {
        now = now.color(warn);
    }
    combo(ui, right, &format!("{label}: is"), now, |ui| {
        let mut offer = |ui: &mut Ui, fact: &Fact, is: bool, words: String, help: &str| {
            let is_now = test.fact == *fact && test.is == is;
            if ui
                .selectable_label(is_now, words)
                .on_hover_text(help)
                .clicked()
            {
                let fact = fact.clone();
                new = Some(Test { fact, is });
                ui.close();
            }
        };
        for is in [true, false] {
            if matches!(test.fact, Fact::Remembered(_)) {
                offer(ui, &test.fact, is, happened(is).to_string(), "");
            }
            if let Fact::Carries { item, least: now } = &test.fact {
                let more = (*now > MOST_TO_CHOOSE).then_some(*now);
                for least in (1..=MOST_TO_CHOOSE).chain(more) {
                    let item = item.clone();
                    let fact = Fact::Carries { item, least };
                    offer(ui, &fact, is, carried(least, is), "");
                }
            }
            for (fact, reading, help) in &answers {
                offer(ui, fact, is, asked(reading, is), help);
            }
        }
    });
    new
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
        Target::Material(file) | Target::Carried(file) => file.to_string(),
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
    pushed_in(ui, 2.0, add)
}

fn deeper<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    pushed_in(ui, 4.0, add)
}

fn pushed_in<R>(ui: &mut Ui, depth: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let wide = depth * look::of(ui.ctx()).sizes.between_wide;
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

pub(crate) struct Drawing {
    owner: Target,
    place: usize,
    name: String,
}

fn drawn(project: &OpenProject) -> BTreeSet<String> {
    let text = graph_of(project.file()).and_then(|file| project.project().script(&file));
    let graph = text.and_then(|text| GraphFile::read(text).ok());
    graph.map_or_else(BTreeSet::new, |(graph, _)| {
        graph.functions.keys().cloned().collect()
    })
}

pub(crate) fn draw(project: &mut OpenProject, drawing: Drawing) -> Result<String, String> {
    let level = project.level().ok_or("no level is open")?;
    let whose = whose(level, &drawing.owner);
    let me = owner(&drawing.owner);
    let file = project.file().clone();
    let graph_file = graph_of(&file).ok_or("no level is open")?;
    let script_file = script_of(&file).ok_or("no level is open")?;
    let wiring = Wiring::of(project.project(), &file).ok_or("no level is open")?;
    let happenings = wiring.happenings(&me);
    let happening = happenings
        .into_iter()
        .find(|it| it.place == Some(drawing.place))
        .ok_or("This event is no longer there")?;
    let name = drawing.name;
    let mut commands = if name == happening.run {
        let text = project.project().script(&script_file).unwrap_or_default();
        let mut script =
            Script::read(script_file.as_str(), text).map_err(|mistake| mistake.to_string())?;
        script.remove(&name).map_err(|it| it.to_string())?;
        let edit = Edit::Script(Some(script.into_text()));
        vec![Command::new(&script_file, edit)]
    } else {
        let run = name.clone();
        let place = drawing.place;
        wiring.commands(&me, Change::Run { place, run })?
    };
    let graph = match project.project().script(&graph_file) {
        Some(text) => GraphFile::read(text)?.0,
        None => GraphFile::default(),
    };
    let new = Act::NewFunction(name.clone());
    let (graph, _) = graph_edits::apply(&graph, "", &new, &mut Rng::from_seed(0))?;
    commands.push(Command::new(&graph_file, Edit::Script(Some(graph.write()))));
    let step = format!("Draw {} of {whose} as a Graph", title(&happening.when));
    project
        .run(Author::Person, &step, commands)
        .map_err(|refusal| refusal.to_string())?;
    Ok(name)
}

impl Details {
    fn offer_a_graph(&mut self, ui: &mut Ui, chosen: &Target, place: usize, run: &str) {
        let about = "Draw what is done with boxes and wires, in place of a list of steps";
        let (button, _) = menu("New function").ui(ui, |ui| {
            let field = TextEdit::singleline(&mut self.graph_name)
                .hint_text(run.to_string())
                .desired_width(look::of(ui.ctx()).sizes.field * 8.0);
            let field = ui.add(field);
            call(ui, &field, "Name of the function");
            if ui.button("Graph").clicked() {
                let typed = std::mem::take(&mut self.graph_name);
                let name = match typed.trim() {
                    "" => run.to_string(),
                    typed => typed.to_string(),
                };
                self.draws = Some(Drawing {
                    owner: chosen.clone(),
                    place,
                    name,
                });
                ui.close();
            }
        });
        button.on_hover_text(about);
    }
}
