use std::collections::BTreeSet;

use egui::style::ScrollStyle;
use egui::{Button, ComboBox, Context, Key, ScrollArea, Sense, TextEdit, Ui, vec2};
use tickora_core::path::AssetPath;
use tickora_project::member_text::{members, with_member, without_member};
use tickora_project::ways::unknown_items;
use tickora_project::{
    Command, Edit, Hundredths, ITEM_ENDING, ITEM_FOLDER, ITEM_MEMBERS, Item, Json, METER_ENDING,
    METER_FOLDER, METER_MEMBERS, MODELS, Meter, Project, SOUNDS, Type, Unit, Value, deletion,
    item_file, items_of, meter_file, meters_of,
};

use crate::details::{Details, call};
use crate::fields::{Entry, Section, Slot, Target};
use crate::files::Files;
use crate::material::{SCROLL_BAR, mistake_at, run_text};
use crate::open::OpenProject;
use crate::{items, look, meters};

pub(crate) const ANY: Type = Type::Fixed {
    min: Hundredths::MIN,
    max: Hundredths::MAX,
};
pub(crate) const PERCENT: Type = Type::Fixed {
    min: Hundredths::ZERO,
    max: Hundredths::whole(100),
};
const LONGEST_NAME: usize = 40;
const FORMAT: &str = "format";
const NEW_MODEL: &str = "Model of the New Item";
const GONE: &str = "It is no longer in the project";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    Item,
    Meter,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Row(Vec<(String, Json)>);

pub(crate) struct Rows {
    pub member: &'static str,
    pub title: &'static str,
    pub help: &'static str,
    pub noun: &'static str,
    pub rows: Vec<Vec<Entry>>,
    pub asks_for_words: bool,
    pub why_not: Option<&'static str>,
    pub note: Option<&'static str>,
}

pub(crate) enum Part {
    Section(Section),
    Rows(Rows),
}

#[derive(Default)]
pub(crate) struct Known {
    pub items: Vec<String>,
    pub meters: Vec<String>,
    told: Vec<String>,
}

enum Want {
    New,
    Rename(String),
    Delete { name: String, used: Vec<String> },
    Words(&'static str),
}

struct Asking {
    want: Want,
    words: String,
    model: String,
    fresh: bool,
}

enum Ask {
    Make {
        name: String,
        text: String,
    },
    Rename {
        from: String,
        to: String,
    },
    Delete(String),
    Add {
        file: AssetPath,
        member: &'static str,
        noun: &'static str,
        words: Option<String>,
    },
    Remove {
        file: AssetPath,
        member: &'static str,
        noun: &'static str,
        at: usize,
    },
}

#[derive(Clone, Copy, PartialEq)]
enum Said {
    Nothing,
    Yes,
    No,
}

pub struct CarriedPanel {
    thing: Thing,
    shown: Option<AssetPath>,
    before: Option<AssetPath>,
    form: Details,
    asking: Option<Asking>,
    asks: Vec<Ask>,
    refused: Option<String>,
    note: Option<String>,
    known: Option<(u64, Known)>,
}

pub struct Carried {
    pub items: CarriedPanel,
    pub meters: CarriedPanel,
}

pub(crate) fn words_of(json: &Json) -> String {
    json.text().unwrap_or_default().to_string()
}

pub(crate) fn number_of(json: &Json) -> Option<Hundredths> {
    match ANY.read(json) {
        Ok(Value::Fixed(number)) => Some(number),
        _ => None,
    }
}

pub(crate) fn object<const N: usize>(members: [(&str, Json); N]) -> Json {
    let members = members.into_iter();
    Json::Object(members.map(|(name, it)| (name.to_string(), it)).collect())
}

pub(crate) fn plain_name(words: &str) -> Result<String, String> {
    let parts = words.split(|letter: char| !letter.is_alphanumeric());
    let parts: Vec<String> = parts
        .filter(|part| !part.is_empty())
        .map(str::to_lowercase)
        .collect();
    let name = parts.join("_");
    let begins_well = name.starts_with(|letter: char| letter.is_ascii_lowercase());
    if begins_well && name.is_ascii() && name.len() <= LONGEST_NAME {
        return Ok(name);
    }
    Err(format!(
        "Write a name with the letters a to z and digits, a letter first, up to {LONGEST_NAME}"
    ))
}

fn read(takes: &Type, json: Option<&Json>) -> Option<Value> {
    match (takes, json?) {
        (Type::Choice(_) | Type::Asset { .. }, Json::Text(text)) => Some(Value::Text(text.clone())),
        (takes, json) => takes.read(json).ok(),
    }
}

pub(crate) fn needed(
    key: impl Into<String>,
    label: &str,
    help: &str,
    takes: Type,
    json: Option<&Json>,
) -> Entry {
    let nothing = match takes {
        Type::Fixed { .. } => Value::Fixed(Hundredths::ZERO),
        _ => Value::Text(String::new()),
    };
    Entry {
        default: None,
        ..entry(key, label, help, takes, json, nothing)
    }
}

pub(crate) fn entry(
    key: impl Into<String>,
    label: &str,
    help: &str,
    takes: Type,
    json: Option<&Json>,
    usual: Value,
) -> Entry {
    Entry {
        slot: Slot::Setting(key.into()),
        label: label.to_string(),
        help: help.to_string(),
        unit: Unit::None,
        value: read(&takes, json).unwrap_or_else(|| usual.clone()),
        takes,
        default: Some(usual),
    }
}

pub(crate) fn section(title: &str, help: &str, entries: Vec<Entry>) -> Part {
    Part::Section(Section {
        title: title.to_string(),
        help: help.to_string(),
        entries,
        unknown: Vec::new(),
    })
}

impl Row {
    pub fn of(json: &Json) -> Row {
        match json {
            Json::Object(members) => Row(members.clone()),
            _ => Row::default(),
        }
    }

    pub fn into_json(self) -> Json {
        Json::Object(self.0)
    }

    pub fn get(&self, name: &str) -> Option<&Json> {
        let found = self.0.iter().rev().find(|(known, _)| known == name);
        found.map(|(_, value)| value)
    }

    pub fn set(&mut self, name: &str, value: Option<Json>) {
        let at = self.0.iter().position(|(known, _)| known == name);
        match (at, value) {
            (Some(at), Some(value)) => self.0[at].1 = value,
            (Some(at), None) => drop(self.0.remove(at)),
            (None, Some(value)) => self.0.push((name.to_string(), value)),
            (None, None) => {}
        }
    }

    pub fn rows(&self, member: &str, read: impl Fn(usize, &Row) -> Vec<Entry>) -> Vec<Vec<Entry>> {
        let Some(Json::List(rows)) = self.get(member) else {
            return Vec::new();
        };
        let rows = rows.iter().enumerate();
        let rows = rows.map(|(at, row)| match row {
            Json::Object(_) => read(at, &Row::of(row)),
            _ => Vec::new(),
        });
        rows.collect()
    }
}

fn choice(names: &[String], now: Option<&Json>) -> Type {
    let mut names = names.to_vec();
    let now = now.map(words_of).unwrap_or_default();
    if !now.is_empty() && !names.contains(&now) {
        names.push(now);
    }
    Type::Choice(names)
}

impl Known {
    fn of(project: &Project) -> Known {
        let names = |thing: Thing| -> Vec<String> {
            let files = project.texts().map(|(file, _)| file);
            let names = files.filter_map(|file| thing.name(file));
            names.map(str::to_string).collect()
        };
        Known {
            items: names(Thing::Item),
            meters: names(Thing::Meter),
            told: told(project),
        }
    }

    pub fn item_choice(&self, now: Option<&Json>) -> Type {
        choice(&self.items, now)
    }

    pub fn meter_choice(&self, now: Option<&Json>) -> Type {
        choice(&self.meters, now)
    }

    fn told_of(&self, file: &AssetPath) -> impl Iterator<Item = &str> {
        let own = self.told.iter();
        own.filter_map(move |told| told.strip_prefix(file.as_str()))
            .map(|told| told.trim_start_matches(':').trim_start())
    }
}

pub(crate) fn told(project: &Project) -> Vec<String> {
    let (items, unread_items) = items_of(project);
    let (meters, unread_meters) = meters_of(project);
    let own = unread_items.into_iter().chain(unread_meters);
    let own = own.chain(items.warnings(&meters));
    let placed = project.levels().flat_map(|(file, level)| {
        let unknown = unknown_items(level, project.kinds(), &items).into_iter();
        unknown.map(move |warning| format!("{file}: {warning}"))
    });
    own.map(|warning| warning.to_string())
        .chain(placed)
        .collect()
}

impl Thing {
    pub fn of(file: &AssetPath) -> Option<Thing> {
        let mut all = [Thing::Item, Thing::Meter].into_iter();
        all.find(|thing| thing.name(file).is_some())
    }

    fn word(self) -> &'static str {
        match self {
            Thing::Item => "item",
            Thing::Meter => "meter",
        }
    }

    pub fn name(self, file: &AssetPath) -> Option<&str> {
        let (folder, ending) = match self {
            Thing::Item => (ITEM_FOLDER, ITEM_ENDING),
            Thing::Meter => (METER_FOLDER, METER_ENDING),
        };
        let name = file.as_str().strip_prefix(folder)?;
        name.strip_suffix(ending).filter(|name| !name.is_empty())
    }

    fn file(self, name: &str) -> Result<AssetPath, String> {
        AssetPath::new(&match self {
            Thing::Item => item_file(name),
            Thing::Meter => meter_file(name),
        })
    }

    fn knows(self, member: &str) -> bool {
        let mut known = match self {
            Thing::Item => ITEM_MEMBERS.iter(),
            Thing::Meter => METER_MEMBERS.iter(),
        };
        member == FORMAT || known.any(|(name, _)| *name == member)
    }

    fn check(self, project: &Project, name: &str, text: &str) -> Result<(), String> {
        match self {
            Thing::Item => {
                let item = Item::read(text.as_bytes()).map_err(|error| error.to_string())?;
                items_of(project).0.add(name, item)
            }
            Thing::Meter => {
                let meter = Meter::read(text.as_bytes()).map_err(|error| error.to_string())?;
                meters_of(project).0.add(name, meter)
            }
        }
    }

    fn accept(
        self,
        project: &Project,
        name: &str,
        [before, after]: [&str; 2],
    ) -> Result<(), String> {
        let checked = self.check(project, name, after);
        if self.check(project, name, before).is_ok() {
            checked
        } else {
            Ok(())
        }
    }

    fn parts(self, whole: &Row, known: &Known) -> Vec<Part> {
        match self {
            Thing::Item => items::parts(whole, known),
            Thing::Meter => meters::parts(whole),
        }
    }

    fn change_row(
        self,
        project: &OpenProject,
        (member, inner): (&str, &str),
        row: &mut Row,
        value: Option<Json>,
    ) -> Result<(), String> {
        match self {
            Thing::Item => {
                items::change_row(member, row, inner, value);
                Ok(())
            }
            Thing::Meter => {
                let endings = SOUNDS.map(str::to_string);
                let first_sound = || {
                    let sounds = project.files_to_add(&endings).into_iter();
                    sounds.map(|file| file.to_string()).next()
                };
                meters::change_row(row, inner, value, first_sound)
            }
        }
    }
}

fn whole_of(text: &str) -> Result<Row, String> {
    let held = members(text).map_err(|it| format!("line {}: {}", it.line, it.reason))?;
    Ok(Row(held
        .into_iter()
        .map(|it| (it.name, it.value))
        .collect()))
}

fn with(text: &str, member: &str, value: Option<Json>) -> Result<String, String> {
    let changed = match value {
        Some(value) => with_member(text, member, &value),
        None => without_member(text, member),
    };
    changed.map_err(|it| format!("line {}: {}", it.line, it.reason))
}

fn with_list(
    text: &str,
    member: &str,
    change: impl FnOnce(&mut Vec<Json>) -> Result<(), String>,
) -> Result<String, String> {
    let mut rows = match whole_of(text)?.get(member) {
        None => Vec::new(),
        Some(Json::List(rows)) => rows.clone(),
        Some(other) => return Err(format!("{member:?} is {}, not a list", other.what())),
    };
    change(&mut rows)?;
    with(text, member, (!rows.is_empty()).then_some(Json::List(rows)))
}

fn changed(
    thing: Thing,
    project: &OpenProject,
    text: &str,
    key: &str,
    value: Option<&Value>,
) -> Result<String, String> {
    let json = value.map(|value| match value {
        Value::Lines(lines) => Json::Text(lines.join("\n")),
        value => value.to_json(),
    });
    let mut parts = key.splitn(3, '.');
    let member = parts.next().unwrap_or_default();
    let (Some(at), Some(inner)) = (parts.next(), parts.next()) else {
        let is_nothing = |json: &Json| json.text().is_some_and(str::is_empty);
        return with(text, member, json.filter(|json| !is_nothing(json)));
    };
    let at = at.parse::<usize>().map_err(|error| error.to_string())?;
    with_list(text, member, |rows| {
        let own = rows.get_mut(at).ok_or("That row is no longer there")?;
        let mut row = Row::of(own);
        thing.change_row(project, (member, inner), &mut row, json)?;
        *own = row.into_json();
        Ok(())
    })
}

fn shown(value: Option<&Value>) -> String {
    match value {
        None => "the usual".to_string(),
        Some(Value::Text(text)) => format!("{text:?}"),
        Some(Value::Lines(lines)) => format!("{:?}", lines.join("\n")),
        Some(value) => value.to_json().compact(),
    }
}

pub(crate) fn write(
    project: &mut OpenProject,
    file: &AssetPath,
    slot: &Slot,
    label: &str,
    value: Option<&Value>,
    began: Option<&str>,
) -> Result<(), String> {
    let (Slot::Setting(key), Some(thing)) = (slot, Thing::of(file)) else {
        return Err("is no value of an item or a meter".to_string());
    };
    let name = thing.name(file).unwrap_or_default();
    let yours = || format!("You wrote {}", shown(value));
    let text = project.project().text(file);
    let text = text.ok_or_else(|| format!("{GONE}. {}", yours()))?;
    let member = key.split('.').next().unwrap_or_default();
    let held = |text: &str| Some(whole_of(text).ok()?.get(member)?.clone());
    if began.is_some_and(|began| held(began) != held(text)) {
        return Err(format!(
            "{label} of {name} was changed by somebody else at the same time, and that stays. {}",
            yours()
        ));
    }
    let after = changed(thing, project, text, key, value)?;
    thing.accept(project.project(), name, [text, &after])?;
    let does = if value.is_some() { "Set" } else { "Reset" };
    run_text(project, file, &format!("{does} {label} of {name}"), after)
}

impl Asking {
    fn new(want: Want, words: &str) -> Asking {
        Asking {
            want,
            words: words.to_string(),
            model: String::new(),
            fresh: true,
        }
    }

    fn field(&mut self, ui: &mut Ui, label: &str) -> Said {
        let field = TextEdit::singleline(&mut self.words)
            .hint_text(label.to_string())
            .desired_width(f32::INFINITY);
        let field = ui.add(field);
        call(ui, &field, label);
        if std::mem::take(&mut self.fresh) {
            field.request_focus();
        }
        let pressed = |key: Key| field.lost_focus() && ui.input(|input| input.key_pressed(key));
        match (pressed(Key::Enter), pressed(Key::Escape)) {
            (true, _) => Said::Yes,
            (_, true) => Said::No,
            _ => Said::Nothing,
        }
    }

    fn model(&mut self, ui: &mut Ui, files: &mut Files, project: &OpenProject) {
        let endings = MODELS.map(str::to_string);
        let now = Json::Text(self.model.clone());
        let model = needed("model", NEW_MODEL, "", Type::asset(&MODELS), Some(&now));
        let size = vec2(ui.available_width(), look::of(ui.ctx()).sizes.field);
        let (place, _) = ui.allocate_exact_size(size, Sense::hover());
        let wants = (endings.as_slice(), false);
        let chosen = files.show(ui, place, &model, wants, false, project);
        ui.advance_cursor_after_rect(place);
        if let Some(chosen) = chosen {
            self.model = chosen;
        }
    }

    fn new_file(&self, thing: Thing) -> Result<(String, String), String> {
        let name = plain_name(&self.words)?;
        let label = self.words.trim();
        let text = match thing {
            Thing::Item if self.model.is_empty() => return Err("Choose a model".to_string()),
            Thing::Item => items::new_text(label, &self.model),
            Thing::Meter => meters::new_text(label),
        };
        Ok((name, text))
    }
}

fn buttons(ui: &mut Ui, yes: &str, said: Said) -> Said {
    let mut said = said;
    ui.horizontal(|ui| {
        if ui.button(yes).clicked() {
            said = Said::Yes;
        }
        if ui.button("Cancel").clicked() {
            said = Said::No;
        }
    });
    said
}

fn told_name<T>(ui: &mut Ui, thing: Thing, found: &Result<T, String>, name: Option<&str>) {
    let warning = look::of(ui.ctx()).colors.warning;
    let file = name.and_then(|name| thing.file(name).ok());
    match (found, file) {
        (Err(reason), _) => ui.colored_label(warning, reason),
        (Ok(_), file) => ui.weak(file.map(|file| file.to_string()).unwrap_or_default()),
    };
}

impl CarriedPanel {
    fn new(thing: Thing) -> CarriedPanel {
        CarriedPanel {
            thing,
            shown: None,
            before: None,
            form: Details::default(),
            asking: None,
            asks: Vec::new(),
            refused: None,
            note: None,
            known: None,
        }
    }

    pub fn refused(&self) -> Option<&str> {
        self.refused.as_deref().or_else(|| self.form.refused())
    }

    pub(crate) fn form_mut(&mut self) -> &mut Details {
        &mut self.form
    }

    fn finish(&mut self, project: &mut OpenProject) -> bool {
        self.refused = None;
        self.form.forget_refusal();
        self.form.finish(project)
    }

    pub(crate) fn show_file(&mut self, file: AssetPath) {
        self.shown = Some(file);
        self.before = None;
        self.asking = None;
        self.note = None;
        self.refused = None;
        self.form.forget_refusal();
    }

    fn now(&self, project: &OpenProject) -> Option<AssetPath> {
        let known = [&self.shown, &self.before].into_iter().flatten();
        let mut known = known.filter(|file| project.project().text(file).is_some());
        known.next().cloned()
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, project: &OpenProject) {
        let now = project.revision();
        if self.known.as_ref().is_none_or(|(then, _)| *then != now) {
            self.known = Some((now, Known::of(project.project())));
        }
        let file = self.now(project);
        let text = file.as_ref().and_then(|file| project.project().text(file));
        if !self.form.is_in_use() {
            self.form.began = text.map(str::to_string);
        }
        self.head(ui, project, file.as_ref());
        self.question(ui, project);
        if let Some(note) = &self.note {
            ui.colored_label(look::of(ui.ctx()).colors.warning, note);
        }
        match (file, text) {
            (Some(file), Some(text)) => self.sheet(ui, project, &file, text),
            _ => {
                ui.weak("Choose one above, or make one with New");
            }
        }
    }

    fn head(&mut self, ui: &mut Ui, project: &OpenProject, file: Option<&AssetPath>) {
        let (thing, word) = (self.thing, self.thing.word());
        let own = file.and_then(|file| thing.name(file)).map(str::to_string);
        let now = own.as_deref().unwrap_or("Choose one");
        let mut chosen = None;
        let mut want = None;
        ui.horizontal_wrapped(|ui| {
            let list = ComboBox::from_id_salt((word, "file"))
                .selected_text(now.to_string())
                .truncate()
                .show_ui(ui, |ui| {
                    for (file, _) in project.project().texts() {
                        let Some(name) = thing.name(file) else {
                            continue;
                        };
                        if ui.selectable_label(name == now, name).clicked() {
                            chosen = Some(file.clone());
                        }
                    }
                });
            call(ui, &list.response, &format!("File of the {word}"));
            let about = format!("Make a new {word}");
            if ui.button("New").on_hover_text(about).clicked() {
                want = Some(Asking::new(Want::New, ""));
            }
            let there = own.is_some();
            let about = "Give it another name, and follow the name where it is used";
            let rename = ui.add_enabled(there, Button::new("Rename"));
            let is_renamed = rename.on_hover_text(about).clicked();
            let about = "Take it out of the project. Asks first";
            let delete = ui.add_enabled(there, Button::new("Delete"));
            let is_deleted = delete.on_hover_text(about).clicked();
            let Some(own) = &own else {
                return;
            };
            if is_renamed {
                want = Some(Asking::new(Want::Rename(own.clone()), own));
            }
            if is_deleted {
                let found = items::followed(project.project(), thing, own, "");
                let files = found.commands.iter().map(|it| it.file.to_string());
                let used: BTreeSet<String> = files.chain(found.by_hand).collect();
                let want_gone = Want::Delete {
                    name: own.clone(),
                    used: used.into_iter().collect(),
                };
                want = Some(Asking::new(want_gone, ""));
            }
        });
        if let Some(file) = chosen {
            self.show_file(file);
            ui.ctx().request_repaint();
        }
        if want.is_some() {
            self.asking = want;
            self.note = None;
        }
    }

    fn question(&mut self, ui: &mut Ui, project: &OpenProject) {
        let is_above = |asking: &mut Asking| !matches!(asking.want, Want::Words(_));
        let Some(mut asking) = self.asking.take_if(is_above) else {
            return;
        };
        let (thing, word) = (self.thing, self.thing.word());
        let mut ask = None;
        let said = match &asking.want {
            Want::New => {
                let said = asking.field(ui, &format!("Name of the {word}"));
                if thing == Thing::Item {
                    asking.model(ui, &mut self.form.files, project);
                }
                let found = asking.new_file(thing);
                let name = found.as_ref().ok().map(|(name, _)| name.as_str());
                told_name(ui, thing, &found, name);
                ask = found.ok().map(|(name, text)| Ask::Make { name, text });
                buttons(ui, "Create", said)
            }
            Want::Rename(from) => {
                let from = from.clone();
                let said = asking.field(ui, &format!("New name of the {word}"));
                let found = plain_name(&asking.words);
                let name = found.as_ref().ok().map(String::as_str);
                told_name(ui, thing, &found, name);
                ask = found.ok().map(|to| Ask::Rename { from, to });
                buttons(ui, "Rename It", said)
            }
            Want::Delete { name, used } => {
                ui.strong(format!("Delete {name}?"));
                if !used.is_empty() {
                    ui.label(format!("It is named in {}", used.join(", ")));
                }
                ui.weak("Undo brings it back");
                ask = Some(Ask::Delete(name.clone()));
                buttons(ui, "Delete It", Said::Nothing)
            }
            Want::Words(_) => Said::No,
        };
        match (said, ask) {
            (Said::No, _) => {}
            (Said::Yes, Some(ask)) => {
                self.asks.push(ask);
                ui.ctx().request_repaint();
            }
            _ => self.asking = Some(asking),
        }
    }

    fn sheet(&mut self, ui: &mut Ui, project: &OpenProject, file: &AssetPath, text: &str) {
        ui.spacing_mut().scroll = ScrollStyle {
            bar_width: SCROLL_BAR,
            ..ScrollStyle::solid()
        };
        ScrollArea::vertical()
            .auto_shrink(false)
            .id_salt(file)
            .show(ui, |ui| match members(text) {
                Err(mistake) => {
                    mistake_at(ui, text, &mistake);
                    ui.weak("Until this is mended the game goes without it. Undo takes back a change from outside");
                }
                Ok(held) => {
                    let held = held.into_iter().map(|it| (it.name, it.value));
                    self.values(ui, project, file, &Row(held.collect()));
                }
            });
    }

    fn values(&mut self, ui: &mut Ui, project: &OpenProject, file: &AssetPath, whole: &Row) {
        let Some((_, known)) = &self.known else {
            return;
        };
        let warning = look::of(ui.ctx()).colors.warning;
        for told in known.told_of(file) {
            ui.colored_label(warning, told);
        }
        let thing = self.thing;
        let target = Target::Carried(file.clone());
        for part in thing.parts(whole, known) {
            match part {
                Part::Section(section) => self.form.form(ui, &target, &[section], project),
                Part::Rows(rows) => self.rows(ui, project, file, &rows),
            }
        }
        let others = whole.0.iter().filter(|(name, _)| !thing.knows(name));
        let others = others.map(|(name, value)| (name.clone(), value.compact()));
        let others: Vec<(String, String)> = others.collect();
        if !others.is_empty() {
            let section = Section {
                title: "Other Lines".to_string(),
                help: "Lines of the file that change nothing here. They stay as they are"
                    .to_string(),
                entries: Vec::new(),
                unknown: others,
            };
            self.form.form(ui, &target, &[section], project);
        }
    }

    fn rows(&mut self, ui: &mut Ui, project: &OpenProject, file: &AssetPath, rows: &Rows) {
        if !self.form.heading(ui, rows.title, rows.help) {
            return;
        }
        let (member, noun) = (rows.member, rows.noun);
        let target = Target::Carried(file.clone());
        if let Some(note) = rows.note {
            ui.weak(note);
        }
        for (at, entries) in rows.rows.iter().enumerate() {
            let number = at + 1;
            ui.horizontal(|ui| {
                ui.strong(format!("{noun} {number}"));
                let remove = format!("Remove {noun} {number}");
                if ui.small_button(remove).clicked() {
                    self.asks.push(Ask::Remove {
                        file: file.clone(),
                        member,
                        noun,
                        at,
                    });
                    ui.ctx().request_repaint();
                }
            });
            if entries.is_empty() {
                ui.weak("This one cannot be read");
            }
            self.form.entries(ui, &target, entries, project);
        }
        let add = ui.add_enabled(rows.why_not.is_none(), Button::new(format!("Add {noun}")));
        if let Some(reason) = rows.why_not {
            ui.weak(reason);
        }
        if add.clicked() && rows.asks_for_words {
            self.asking = Some(Asking::new(Want::Words(member), ""));
        } else if add.clicked() {
            self.add(ui, file, rows, None);
        }
        self.words_for_a_row(ui, file, rows);
        ui.add_space(look::of(ui.ctx()).sizes.between_high);
    }

    fn add(&mut self, ui: &Ui, file: &AssetPath, rows: &Rows, words: Option<String>) {
        self.asks.push(Ask::Add {
            file: file.clone(),
            member: rows.member,
            noun: rows.noun,
            words,
        });
        ui.ctx().request_repaint();
    }

    fn words_for_a_row(&mut self, ui: &mut Ui, file: &AssetPath, rows: &Rows) {
        let own = rows.member;
        let is_own = |asking: &mut Asking| matches!(asking.want, Want::Words(it) if it == own);
        let Some(mut asking) = self.asking.take_if(is_own) else {
            return;
        };
        let said = asking.field(ui, "Name of a function");
        ui.weak("It can end the game instead: choose that under Then");
        let found = plain_name(&asking.words);
        if let Err(reason) = &found {
            ui.colored_label(look::of(ui.ctx()).colors.warning, reason);
        }
        match (buttons(ui, "Add It", said), found) {
            (Said::No, _) => {}
            (Said::Yes, Ok(name)) => self.add(ui, file, rows, Some(name)),
            _ => self.asking = Some(asking),
        }
    }

    fn settle(&mut self, context: &Context, project: &mut OpenProject) -> bool {
        let before = project.revision();
        self.form.end(context, project);
        for ask in std::mem::take(&mut self.asks) {
            let done = match ask {
                Ask::Make { name, text } => self.make(project, &name, text),
                Ask::Rename { from, to } => self.rename(project, &from, &to),
                Ask::Delete(name) => self.delete(project, &name),
                Ask::Add {
                    file,
                    member,
                    noun,
                    words,
                } => self.add_row(project, &file, (member, noun), words.as_deref()),
                Ask::Remove {
                    file,
                    member,
                    noun,
                    at,
                } => self.remove_row(project, &file, (member, noun), at),
            };
            self.refused = done.err();
            context.request_repaint();
        }
        project.revision() != before
    }

    fn make(&mut self, project: &mut OpenProject, name: &str, text: String) -> Result<(), String> {
        let (thing, file) = (self.thing, self.thing.file(name)?);
        if project.project().text(&file).is_some() {
            return Err(format!("{file} is already there. Choose another name"));
        }
        thing.check(project.project(), name, &text)?;
        let step = format!("New {} {name}", thing.word());
        run_text(project, &file, &step, text)?;
        self.show_file(file);
        Ok(())
    }

    fn rename(&mut self, project: &mut OpenProject, from: &str, to: &str) -> Result<(), String> {
        let (old, new) = (self.thing.file(from)?, self.thing.file(to)?);
        if old == new {
            return Err(format!("It is called {to} already"));
        }
        if project.project().text(&new).is_some() {
            return Err(format!("{new} is already there. Choose another name"));
        }
        let found = items::followed(project.project(), self.thing, from, to);
        let (own, others): (Vec<Command>, Vec<Command>) =
            found.commands.into_iter().partition(|it| it.file == old);
        let own = own.into_iter().next().map(|command| command.edit);
        let own = match own {
            Some(edit) => edit,
            None => Edit::Text(Some(project.project().text(&old).ok_or(GONE)?.to_string())),
        };
        let gone = Command::new(&old, Edit::Text(None));
        let mut commands = vec![Command::new(&new, own), gone];
        commands.extend(others);
        project.take_away(&old, &format!("Rename {from} to {to}"), commands)?;
        self.show_file(new);
        self.before = Some(old);
        if !found.by_hand.is_empty() {
            let files = found.by_hand.join(", ");
            self.note = Some(format!("{from} may still be named in {files}. Look there"));
        }
        Ok(())
    }

    fn delete(&mut self, project: &mut OpenProject, name: &str) -> Result<(), String> {
        let file = self.thing.file(name)?;
        let commands = deletion(project.project(), &file)?;
        let step = format!("Delete {} {name}", self.thing.word());
        project.take_away(&file, &step, commands)?;
        self.show_file(file);
        Ok(())
    }

    fn put(
        &self,
        project: &mut OpenProject,
        file: &AssetPath,
        does: &str,
        after: impl FnOnce(&OpenProject, &str, &str) -> Result<String, String>,
    ) -> Result<(), String> {
        let name = self.thing.name(file).ok_or(GONE)?;
        let text = project.project().text(file).ok_or(GONE)?;
        let after = after(project, name, text)?;
        self.thing.accept(project.project(), name, [text, &after])?;
        run_text(project, file, &format!("{does} {name}"), after)
    }

    fn add_row(
        &self,
        project: &mut OpenProject,
        file: &AssetPath,
        (member, noun): (&str, &str),
        words: Option<&str>,
    ) -> Result<(), String> {
        let does = format!("Add {noun} to");
        let thing = self.thing;
        self.put(project, file, &does, |project, name, text| {
            let row = match thing {
                Thing::Item => {
                    let project = project.project();
                    items::new_row(project, name, member, &Known::of(project))?
                }
                Thing::Meter => meters::new_row(&whole_of(text)?, member, words)?,
            };
            with_list(text, member, |rows| {
                rows.push(row);
                Ok(())
            })
        })
    }

    fn remove_row(
        &self,
        project: &mut OpenProject,
        file: &AssetPath,
        (member, noun): (&str, &str),
        at: usize,
    ) -> Result<(), String> {
        let does = format!("Remove {noun} {} from", at + 1);
        self.put(project, file, &does, |_, _, text| {
            with_list(text, member, |rows| {
                if at < rows.len() {
                    rows.remove(at);
                }
                Ok(())
            })
        })
    }
}

impl Default for Carried {
    fn default() -> Carried {
        Carried {
            items: CarriedPanel::new(Thing::Item),
            meters: CarriedPanel::new(Thing::Meter),
        }
    }
}

impl Carried {
    pub(crate) fn panel_mut(&mut self, thing: Thing) -> &mut CarriedPanel {
        match thing {
            Thing::Item => &mut self.items,
            Thing::Meter => &mut self.meters,
        }
    }

    pub(crate) fn is_changing(&self) -> bool {
        self.items.form.is_changing() || self.meters.form.is_changing()
    }

    pub(crate) fn finish(&mut self, project: &mut OpenProject) -> bool {
        self.items.finish(project) && self.meters.finish(project)
    }

    pub(crate) fn refused(&self) -> Option<&str> {
        self.items.refused().or_else(|| self.meters.refused())
    }

    pub(crate) fn settle(&mut self, context: &Context, project: &mut OpenProject) -> bool {
        let is_item = self.items.settle(context, project);
        let is_meter = self.meters.settle(context, project);
        is_item || is_meter
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_become_a_name_a_file_can_have() {
        assert_eq!(plain_name(" Wet Cloth 2 ").unwrap(), "wet_cloth_2");
        let long = "a".repeat(LONGEST_NAME + 1);
        for bad in ["", " / ", "2 rags", "L\u{e1}mpara", &long] {
            assert!(plain_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_file_knows_what_it_is() {
        let of = |file: &str| Thing::of(&AssetPath::new(file).unwrap());
        assert_eq!(of("items/rag.item.json"), Some(Thing::Item));
        assert_eq!(of("meters/air.meter.json"), Some(Thing::Meter));
        assert_eq!(of("items/air.meter.json"), None);
        assert_eq!(of("assets/materials/rock.material.json"), None);
    }

    #[test]
    fn every_value_of_a_file_has_a_field() {
        let item = r#"{"format": "tickora-item 0", "gives": [{}], "made_from": [{}]}"#;
        let meter = r#"{"format": "tickora-meter 0", "moves": [{"while": "creature_near"}], "marks": [{}], "shows": [{"effect": "sound"}]}"#;
        for (thing, text) in [(Thing::Item, item), (Thing::Meter, meter)] {
            let whole = whole_of(text).unwrap();
            let mut keys = Vec::new();
            for part in thing.parts(&whole, &Known::default()) {
                match part {
                    Part::Section(section) => keys.extend(section.entries),
                    Part::Rows(rows) => keys.extend(rows.rows.into_iter().flatten()),
                }
            }
            let keys: Vec<String> = keys
                .into_iter()
                .map(|entry| match entry.slot {
                    Slot::Setting(key) => key,
                    other => panic!("{other:?}"),
                })
                .collect();
            let known = match thing {
                Thing::Item => ITEM_MEMBERS.map(|(name, _)| name).to_vec(),
                Thing::Meter => METER_MEMBERS.map(|(name, _)| name).to_vec(),
            };
            for member in known {
                let has = |key: &String| key.split('.').next() == Some(member);
                assert!(keys.iter().any(has), "{member} has no field");
            }
            let mut inside = Vec::new();
            for key in keys.iter().filter(|key| key.contains(".0.")) {
                inside.push(key.rsplit('.').next().unwrap());
            }
            let wanted = match thing {
                Thing::Item => "meter by first keep_first second keep_second",
                Thing::Meter => {
                    "while within by at going then words once effect file from to strength"
                }
            };
            assert_eq!(inside.join(" "), wanted);
        }
    }
}
