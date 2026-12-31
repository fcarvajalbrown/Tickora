use std::collections::BTreeSet;
use std::fmt::Debug;
use std::hash::Hash;

use egui::color_picker::{Alpha, color_edit_button_hsva};
use egui::ecolor::Hsva;
use egui::style::ScrollStyle;
use egui::{
    Align, Align2, Button, Checkbox, Color32, ComboBox, Context, CornerRadius, CursorIcon, Id, Key,
    Label, Layout as Flow, Margin, Popup, Rect, Response, RichText, Role, ScrollArea, Sense,
    StrokeKind, TextEdit, TextStyle, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use tickora_core::path::AssetPath;
use tickora_project::{Author, Command, Edit, LIGHT_BOX, Object, Type, Unit, Value};
use tickora_script::wiring;

use crate::acts::Act;
use crate::carried;
use crate::fields::{
    Entry, GENERAL, Section, Slot, Target, about, dragged, edit, part_number, part_text, per_point,
    target_name, title, typed, unit_text,
};
use crate::files::{self, Files};
use crate::graph;
use crate::icons;
use crate::leads;
use crate::light::Light;
use crate::look;
use crate::material;
use crate::open::OpenProject;
use crate::picking::Picking;
use crate::selection::Selection;
use crate::several::{DIFFERS, Shared, carried, value_of};
use crate::when::{self, Asked, Drawing, Wired};
use crate::writing::Writing;

const LABEL_SHARE: f32 = 0.36;
const SCROLL_BAR: f32 = 8.0;
const SLOWER: f64 = 0.1;
const WIDEST_SLIDER: f64 = 10_000.0;
const PICKED_DECIMALS: f64 = 10_000.0;

type Part = (usize, &'static str);
const PLACES: [Part; 3] = [(0, "X"), (1, "Y"), (2, "Z")];
const TURNS: [Part; 3] = [(2, "Roll"), (0, "Pitch"), (1, "Yaw")];
const COLORS: [Part; 3] = [(0, "Red"), (1, "Green"), (2, "Blue")];

struct Typing {
    id: Id,
    target: Target,
    others: Vec<Target>,
    entry: Entry,
    part: usize,
    started: String,
    text: String,
}

struct Held {
    target: Target,
    others: Vec<Target>,
    entry: Entry,
    part: usize,
    exact: f64,
    picked: Option<Hsva>,
    keep: bool,
}

struct Wish {
    target: Target,
    others: Vec<Target>,
    slot: Slot,
    label: String,
    value: Option<Value>,
    part: Option<usize>,
}

struct Shown {
    at: (u64, u64),
    main: Target,
    others: Vec<Target>,
    shared: Option<Shared>,
}

#[derive(Default)]
pub struct Details {
    typing: Option<Typing>,
    held: Option<Held>,
    wishes: Vec<Wish>,
    refused: Option<String>,
    closed: BTreeSet<String>,
    others: Vec<Target>,
    shown: Option<Shown>,
    pub(crate) asked: Vec<Asked>,
    pub(crate) wired: Option<Wired>,
    pub(crate) goes_to: Option<Target>,
    pub(crate) picking: Option<Picking>,
    pub(crate) in_game: Vec<String>,
    pub(crate) script: Writing,
    pub(crate) files: Files,
    pub(crate) opens_script: bool,
    pub(crate) began: Option<String>,
    pub(crate) bakes: bool,
    pub(crate) draws: Option<Drawing>,
    pub(crate) opens_graph: Option<String>,
    pub(crate) graph_name: String,
}

impl Typing {
    fn wish(&self) -> Result<Option<Wish>, String> {
        if self.text == self.started {
            return Ok(None);
        }
        let value = typed(&self.entry, self.part, &self.text)
            .map_err(|reason| format!("{} {reason}", self.entry.label))?;
        Ok(Some(Wish {
            others: self.others.clone(),
            part: Some(self.part),
            ..Wish::new(&self.target, &self.entry, Some(value))
        }))
    }
}

impl Held {
    fn is(&self, target: &Target, slot: &Slot) -> bool {
        self.target == *target && self.entry.slot == *slot
    }

    fn wish(&self) -> Wish {
        Wish {
            others: self.others.clone(),
            part: self.picked.is_none().then_some(self.part),
            ..Wish::new(&self.target, &self.entry, Some(self.entry.value.clone()))
        }
    }
}

impl Wish {
    fn new(target: &Target, entry: &Entry, value: Option<Value>) -> Wish {
        Wish {
            target: target.clone(),
            others: Vec::new(),
            slot: entry.slot.clone(),
            label: entry.label.clone(),
            value,
            part: None,
        }
    }

    fn edits(&self, project: &OpenProject) -> Result<Vec<Edit>, String> {
        if matches!(self.slot, Slot::Step(..) | Slot::Box(..)) {
            return Ok(Vec::new());
        }
        let level = project
            .level()
            .ok_or("the level is no longer in the project")?;
        let kinds = project.project().kinds();
        let own = edit(&self.target, &self.slot, self.value.clone())?;
        let mut edits = vec![own];
        for other in &self.others {
            let Some(own) = value_of(level, kinds, other, &self.slot) else {
                continue;
            };
            let value = self.value.as_ref();
            let value = value.map(|value| carried(&own, value, self.part));
            edits.push(edit(other, &self.slot, value)?);
        }
        Ok(edits)
    }

    fn grant(self, project: &mut OpenProject, began: Option<&str>) -> Result<(), String> {
        if let (Target::Carried(file), Slot::Box(spot)) = (&self.target, &self.slot) {
            return graph::write_box(project, file, spot, self.value.as_ref());
        }
        if let Target::Carried(file) = &self.target {
            let value = self.value.as_ref();
            return carried::write(project, file, &self.slot, &self.label, value, began);
        }
        if let Target::Material(file) = &self.target {
            let value = self.value.as_ref();
            return material::write(project, file, &self.slot, &self.label, value);
        }
        if let Slot::Step(spot) = self.slot {
            let value = self.value.as_ref();
            return when::write_step(project, &self.target, spot, value);
        }
        let (Some(level), file) = (project.level(), project.file().clone()) else {
            return Err("the level is no longer in the project".to_string());
        };
        let does = if self.value.is_some() { "Set" } else { "Reset" };
        let whose = match self.others.len() {
            0 => target_name(level, &self.target),
            others => format!("{} objects", others + 1),
        };
        let name = format!("{does} {} of {whose}", self.label);
        let edits = self
            .edits(project)
            .map_err(|reason| format!("{} {reason}", self.label))?;
        let commands = edits.into_iter().map(|edit| Command::new(&file, edit));
        project
            .run(Author::Person, &name, commands.collect())
            .map(|_| ())
            .map_err(|refusal| refusal.error.to_string())
    }
}

impl Details {
    pub fn refused(&self) -> Option<&str> {
        self.refused.as_deref()
    }

    pub(crate) fn forget_refusal(&mut self) {
        self.refused = None;
    }

    pub(crate) fn rename(&mut self, context: &Context, target: &Target) {
        self.closed.remove(GENERAL);
        let id = Id::unique(("details", target, &Slot::Name, 0_usize));
        context.memory_mut(|memory| memory.request_focus(id));
    }

    pub(crate) fn is_in_use(&self) -> bool {
        self.held.is_some() || self.typing.is_some()
    }

    pub(crate) fn is_changing(&self) -> bool {
        self.held.is_some()
            || self
                .typing
                .as_ref()
                .is_some_and(|typing| typing.text != typing.started)
    }

    pub(crate) fn finish(&mut self, project: &mut OpenProject) -> bool {
        self.script.finish(project);
        if let Some(typing) = &mut self.typing {
            match typing.wish() {
                Ok(wish) => self.wishes.extend(wish),
                Err(reason) => {
                    self.refused = Some(reason);
                    return false;
                }
            }
            typing.started.clone_from(&typing.text);
        }
        self.let_go();
        self.grant(project)
    }

    pub(crate) fn end(&mut self, context: &Context, project: &mut OpenProject) {
        let (down, escaped) =
            context.input(|input| (input.pointer.any_down(), input.key_pressed(Key::Escape)));
        if escaped {
            self.held = None;
        }
        if let Some(typing) = self
            .typing
            .take_if(|typing| !context.memory(|memory| memory.has_focus(typing.id)))
            && !escaped
        {
            self.stop_typing(typing);
        }
        if self.held.as_ref().is_some_and(|held| !down && !held.keep) {
            self.let_go();
        }
        if self.asked.is_empty() {
            self.script.end(context, project);
        } else {
            self.script.finish(project);
        }
        if !self.wishes.is_empty() || !self.asked.is_empty() {
            self.refused = None;
            self.grant(project);
            context.request_repaint();
        }
        if let Some(held) = &mut self.held {
            held.keep = false;
        }
    }

    pub(crate) fn preview(&mut self, project: &OpenProject) -> Option<Vec<Edit>> {
        match self.held.as_ref()?.wish().edits(project) {
            Ok(edits) => Some(edits),
            Err(reason) => {
                self.refused = Some(reason);
                None
            }
        }
    }

    pub(crate) fn refuse(&mut self, reason: String) {
        self.refused = Some(reason);
    }

    fn stop_typing(&mut self, typing: Typing) {
        match typing.wish() {
            Ok(wish) => self.wishes.extend(wish),
            Err(reason) => self.refused = Some(reason),
        }
    }

    fn let_go(&mut self) {
        if let Some(held) = self.held.take() {
            self.wishes.push(held.wish());
        }
    }

    fn grant(&mut self, project: &mut OpenProject) -> bool {
        let mut all = true;
        for wish in std::mem::take(&mut self.wishes) {
            let target = wish.target.clone();
            if let Err(reason) = wish.grant(project, self.began.as_deref()) {
                self.refused = Some(reason);
                all = false;
            } else if let Target::Carried(file) = target {
                self.began = project.project().text(&file).map(str::to_string);
            }
        }
        for asked in std::mem::take(&mut self.asked) {
            if let Err(reason) = when::grant(project, asked) {
                self.refused = Some(reason);
                all = false;
            }
        }
        all
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        project: &OpenProject,
        selection: &Selection,
    ) -> bool {
        let level = project.source().map(|source| source.level);
        let Some(level) = level else {
            return false;
        };
        let is_there = |target: &&Target| match target {
            Target::Object(id) => level.object(id).is_some(),
            Target::World | Target::Material(_) | Target::Carried(_) => true,
        };
        let mut others: Vec<Target> = selection.targets().filter(is_there).cloned().collect();
        let Some(main) = others.pop() else {
            return false;
        };
        let target = &main;
        let at = (project.revision(), project.previews());
        let is_known =
            |shown: &Shown| shown.at == at && shown.main == *target && shown.others == others;
        if !self.shown.as_ref().is_some_and(is_known) {
            self.others.clone_from(&others);
            self.shown = Some(Shown {
                at,
                main: target.clone(),
                shared: Shared::of(level, project.project().kinds(), target, &others),
                others,
            });
        }
        let shared = self.shown.as_ref().and_then(|shown| shown.shared.as_ref());
        let Some(mut sections) = shared.map(|shared| shared.sections.clone()) else {
            return false;
        };
        leads::offer_lists(&mut sections, project.project());
        let (what, id) = match target {
            Target::World => ("World".to_string(), project.file().to_string()),
            Target::Material(file) => ("Material".to_string(), file.to_string()),
            Target::Carried(file) => ("File".to_string(), file.to_string()),
            Target::Object(id) => (
                level
                    .object(id)
                    .map_or_else(String::new, |object| title(object.kind())),
                id.to_string(),
            ),
        };
        ui.horizontal(|ui| {
            ui.strong(what);
            ui.weak(id);
        });
        let is_about_light = match target {
            Target::World => true,
            Target::Object(id) => level
                .object(id)
                .is_some_and(|it| it.base_kind(project.project().kinds()) == LIGHT_BOX),
            Target::Material(_) | Target::Carried(_) => false,
        };
        if is_about_light {
            ui.horizontal(|ui| {
                let can_bake = !project.is_baking() && *project.light_now() != Light::NoBox;
                let about = Act::BakeLight.known();
                let button = ui.add_enabled(can_bake, Button::new(about.name).small());
                self.bakes |= button.on_hover_text(about.about).clicked();
                ui.weak(project.light_says());
            });
        }
        let chosen = selection.objects(level).count();
        if chosen > 1 {
            ui.weak(format!("{chosen} selected; a change goes to all of them"));
        }
        for words in &self.in_game {
            ui.colored_label(look::of(ui.ctx()).colors.warning, words);
        }
        ui.spacing_mut().scroll = ScrollStyle {
            bar_width: SCROLL_BAR,
            ..ScrollStyle::solid()
        };
        ScrollArea::vertical()
            .auto_shrink(false)
            .id_salt(target)
            .show(ui, |ui| {
                let (own, about) = sections.split_last().expect("there is a section");
                for section in about {
                    self.section(ui, target, section, project);
                }
                if chosen <= 1 {
                    self.wire(ui, project, target);
                }
                self.section(ui, target, own, project);
            });
        true
    }

    pub(crate) fn form(
        &mut self,
        ui: &mut Ui,
        target: &Target,
        sections: &[Section],
        project: &OpenProject,
    ) {
        self.others.clear();
        self.shown = Some(Shown {
            at: (project.revision(), project.previews()),
            main: target.clone(),
            others: Vec::new(),
            shared: Some(Shared::alone(sections)),
        });
        for section in sections {
            self.section(ui, target, section, project);
        }
    }

    pub(crate) fn entries(
        &mut self,
        ui: &mut Ui,
        target: &Target,
        entries: &[Entry],
        project: &OpenProject,
    ) {
        for entry in entries {
            self.entry(ui, target, entry, project);
        }
    }

    pub(crate) fn held_material(&self) -> Option<(&AssetPath, &Slot, &Value)> {
        let held = self.held.as_ref()?;
        match &held.target {
            Target::Material(file) => Some((file, &held.entry.slot, &held.entry.value)),
            _ => None,
        }
    }

    pub(crate) fn heading(&mut self, ui: &mut Ui, title: &str, help: &str) -> bool {
        let look = look::of(ui.ctx());
        let (colors, sizes) = (&look.colors, &look.sizes);
        let open = !self.closed.contains(title);
        let size = vec2(ui.available_width(), sizes.row);
        let (place, header) = ui.allocate_exact_size(size, Sense::click());
        let fill = if header.hovered() {
            colors.hovered
        } else {
            colors.heading
        };
        ui.painter().rect_filled(place, look.round(), fill);
        let arrow = if open { icons::OPEN } else { icons::CLOSED };
        icons::draw(
            ui.painter(),
            pos2(place.left() + 10.0, place.center().y),
            sizes.small_icon - 2.0,
            arrow,
            colors.text,
        );
        ui.painter().text(
            place.left_center() + vec2(20.0, 0.0),
            Align2::LEFT_CENTER,
            title,
            TextStyle::Button.resolve(ui.style()),
            colors.bright_text,
        );
        header.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
        if header.on_hover_text(help).clicked() && !self.closed.remove(title) {
            self.closed.insert(title.to_string());
        }
        open
    }

    fn section(&mut self, ui: &mut Ui, target: &Target, section: &Section, project: &OpenProject) {
        if !self.heading(ui, &section.title, &section.help) {
            return;
        }
        let look = look::of(ui.ctx());
        let (colors, sizes) = (&look.colors, &look.sizes);
        self.entries(ui, target, &section.entries, project);
        for (name, value) in &section.unknown {
            let row = row(ui, name, sizes.field, 1, 0.0);
            let warn = ui.visuals().warn_fg_color;
            words(ui, row.label, name, colors.text);
            words(ui, row.value, value, warn).on_hover_text("Not known here. It is kept as it is.");
        }
        ui.add_space(sizes.between_high);
    }

    fn entry(&mut self, ui: &mut Ui, target: &Target, entry: &Entry, project: &OpenProject) {
        let look = look::of(ui.ctx());
        let sizes = &look.sizes;
        let height = match (&entry.value, &entry.takes) {
            (Value::Lines(lines), _) => {
                let line = ui.text_style_height(&TextStyle::Monospace);
                sizes.field + line * lines.len().saturating_sub(1) as f32
            }
            (_, Type::Asset { endings, .. }) if files::takes_a_picture(endings) => files::PICTURE,
            _ => sizes.field,
        };
        let (numbers, before) = match entry.takes {
            Type::Color => (3, sizes.swatch + sizes.between_high),
            Type::Vector { .. } => (3, 0.0),
            Type::Asset { .. } => (1, files::room_for(ui, &entry.value) - sizes.least_number),
            _ => (1, 0.0),
        };
        let Row {
            label,
            value: place,
            end,
        } = row(ui, &entry.label, height, numbers, before);
        words(ui, label, &entry.label, look.colors.text).on_hover_text(about(entry));
        if let Type::Object { kinds, optional } = &entry.takes {
            self.object(ui, place, target, entry, (kinds, *optional), project);
        } else if let Type::Asset { endings, optional } = &entry.takes {
            let differs = self.differs(target, entry, None);
            let wants = (endings.as_slice(), *optional);
            let chosen = self.files.show(ui, place, entry, wants, differs, project);
            ui.advance_cursor_after_rect(place);
            if let Some(chosen) = chosen {
                self.wish(target, entry, Some(Value::Text(chosen)));
            }
        } else {
            self.value(ui, place, target, entry);
        }
        let shared = self.shown.as_ref().and_then(|shown| shown.shared.as_ref());
        if shared.is_some_and(|shared| shared.is_changed(entry)) {
            self.reset(ui, end, target, entry);
        }
    }

    pub(crate) fn value(&mut self, ui: &mut Ui, place: Rect, target: &Target, entry: &Entry) {
        let look = look::of(ui.ctx());
        let sizes = &look.sizes;
        let shown = match self
            .held
            .as_ref()
            .filter(|held| held.is(target, &entry.slot))
        {
            Some(held) => &held.entry.clone(),
            None => entry,
        };
        match (&shown.takes, &shown.value) {
            (_, Value::Flag(on)) => self.flag(ui, place, target, shown, *on),
            (Type::Choice(names), Value::Text(now)) => {
                self.choice(ui, place, target, shown, names, now);
            }
            (Type::Color, _) => {
                let size = vec2(sizes.swatch, sizes.field);
                let swatch = Rect::from_min_size(place.min, size);
                self.swatch(ui, swatch, target, shown);
                let rest = place.with_min_x(swatch.right() + sizes.between_high);
                self.parts(ui, rest, target, shown, COLORS);
            }
            (Type::Vector { .. }, _) => {
                let parts = if entry.slot == Slot::Rotation {
                    TURNS
                } else {
                    PLACES
                };
                self.parts(ui, place, target, shown, parts);
            }
            (Type::Whole { .. } | Type::Fixed { .. } | Type::Real { .. }, _) => {
                self.number(ui, place, target, shown, 0, &entry.label, None);
            }
            (_, value) => {
                let text = match value {
                    Value::Lines(lines) => lines.join("\n"),
                    value => part_text(value, 0),
                };
                self.text(ui, place, target, shown, 0, &entry.label, text);
            }
        }
    }

    fn object(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        target: &Target,
        entry: &Entry,
        (kinds, optional): (&[String], bool),
        project: &OpenProject,
    ) {
        let (Value::Text(now), Some(level)) = (&entry.value, project.level()) else {
            return;
        };
        let known = project.project().kinds();
        let fits = |object: &&Object| kinds.iter().any(|it| it == object.base_kind(known));
        let label = |object: &Object| {
            let called = wiring::called(level, object);
            match object.name.as_str() {
                "" => called,
                name if name == called => called,
                name => format!("{name} ({called})"),
            }
        };
        let mut choices: Vec<(String, String)> = level
            .objects()
            .filter(fits)
            .map(|object| (label(object), object.id().to_string()))
            .collect();
        choices.sort();
        if optional {
            choices.insert(0, ("None".to_string(), String::new()));
        }
        let differs = self.differs(target, entry, None);
        let shown = choices.iter().find(|(_, id)| id == now);
        let shown = match shown {
            _ if differs => RichText::new(DIFFERS),
            Some((label, _)) => RichText::new(label),
            None => {
                let words = format!("{now} is not in this level");
                RichText::new(words).color(ui.visuals().warn_fg_color)
            }
        };
        let mut next = None;
        let response = inside(ui, place, target, entry, |ui| {
            ui.spacing_mut().button_padding.y = 0.0;
            ui.spacing_mut().interact_size.y = place.height();
            ComboBox::from_id_salt("object")
                .width(place.width())
                .truncate()
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (label, id) in &choices {
                        let is_now = !differs && id == now;
                        if ui.selectable_label(is_now, label).clicked() {
                            next = Some(id.clone());
                        }
                    }
                })
                .response
        });
        call(ui, &response, &entry.label);
        if let Some(next) = next.filter(|next| differs || next != now) {
            self.wish(target, entry, Some(Value::Text(next)));
        }
    }

    fn wish(&mut self, target: &Target, entry: &Entry, value: Option<Value>) {
        self.wishes.push(Wish {
            others: self.others.clone(),
            ..Wish::new(target, entry, value)
        });
    }

    fn differs(&self, target: &Target, entry: &Entry, part: Option<usize>) -> bool {
        let is_held = |held: &Held| held.is(target, &entry.slot);
        let shared = self.shown.as_ref().and_then(|shown| shown.shared.as_ref());
        !self.held.as_ref().is_some_and(is_held)
            && shared.is_some_and(|shared| match part {
                Some(part) => shared.differs(&entry.slot, part),
                None => shared.differs_anywhere(&entry.slot),
            })
    }

    fn reset(&mut self, ui: &mut Ui, place: Rect, target: &Target, entry: &Entry) {
        let label = format!("Reset {}", entry.label);
        let button = ui.interact(place, field_id(target, entry, "reset"), Sense::click());
        let look = look::of(ui.ctx());
        let color = if button.hovered() || button.has_focus() {
            look.colors.bright_text
        } else {
            look.colors.quiet_text
        };
        let size = look.sizes.small_icon;
        icons::draw(ui.painter(), place.center(), size, icons::RESET, color);
        button.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
        if button.on_hover_text("Back to the default").clicked() {
            let value = match entry.slot {
                Slot::Setting(_) => None,
                _ => entry.default.clone(),
            };
            self.wish(target, entry, value);
        }
    }

    fn flag(&mut self, ui: &mut Ui, place: Rect, target: &Target, entry: &Entry, on: bool) {
        let differs = self.differs(target, entry, None);
        let before = on && !differs;
        let mut next = before;
        let response = inside(ui, place, target, entry, |ui| {
            ui.add(Checkbox::new(&mut next, "").indeterminate(differs))
        });
        call(ui, &response, &entry.label);
        let response = if differs {
            response.on_hover_text(DIFFERS)
        } else {
            response
        };
        if response.clicked() && next != before {
            self.wish(target, entry, Some(Value::Flag(next)));
        }
    }

    fn choice(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        target: &Target,
        entry: &Entry,
        names: &[String],
        now: &str,
    ) {
        let (now, words) = if self.differs(target, entry, None) {
            ("", DIFFERS.to_string())
        } else {
            (now, leads::label(entry, now))
        };
        let mut next = now;
        let response = inside(ui, place, target, entry, |ui| {
            ui.spacing_mut().button_padding.y = 0.0;
            ui.spacing_mut().interact_size.y = place.height();
            ComboBox::from_id_salt("choice")
                .width(place.width())
                .selected_text(words)
                .show_ui(ui, |ui| {
                    for name in names {
                        ui.selectable_value(&mut next, name.as_str(), leads::label(entry, name));
                    }
                })
                .response
        });
        call(ui, &response, &entry.label);
        if next != now {
            self.wish(target, entry, Some(Value::Text(next.to_string())));
        }
    }

    fn swatch(&mut self, ui: &mut Ui, place: Rect, target: &Target, entry: &Entry) {
        let Value::Color(parts) = entry.value else {
            return;
        };
        let now = parts.map(|part| part as f32);
        let picked = self.held.as_ref().and_then(|held| held.picked);
        let before = picked.unwrap_or_else(|| Hsva::from_rgb(now));
        let mut color = before;
        let (response, open) = inside(ui, place, target, entry, |ui| {
            ui.spacing_mut().interact_size = place.size();
            let popup = ui.auto_id_with("popup");
            let response = color_edit_button_hsva(ui, &mut color, Alpha::Opaque);
            (response, Popup::is_id_open(ui.ctx(), popup))
        });
        call(ui, &response, &format!("{} Picker", entry.label));
        let rounded = |color: Hsva| {
            color
                .to_rgb()
                .map(|part| (f64::from(part) * PICKED_DECIMALS).round() / PICKED_DECIMALS)
        };
        if rounded(color) != rounded(before) {
            self.held = Some(Held {
                target: target.clone(),
                others: self.others.clone(),
                entry: Entry {
                    value: Value::Color(rounded(color)),
                    ..entry.clone()
                },
                part: 0,
                exact: 0.0,
                picked: Some(color),
                keep: open,
            });
        } else if let Some(held) = &mut self.held
            && held.picked.is_some()
            && held.is(target, &entry.slot)
        {
            held.picked = Some(color);
            held.keep = open;
        }
    }

    fn parts(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        target: &Target,
        entry: &Entry,
        parts: [Part; 3],
    ) {
        let look = look::of(ui.ctx());
        let (field, between) = (look.sizes.field, look.sizes.between_high);
        let stacked = place.height() > field;
        let width = if stacked {
            place.width()
        } else {
            width_of_each(place.width(), parts.len(), between)
        };
        let step = if stacked {
            vec2(0.0, field + between)
        } else {
            vec2(width + between, 0.0)
        };
        for (at, ((part, name), color)) in parts.into_iter().zip(look.axes()).enumerate() {
            let size = vec2(width, field);
            let place = Rect::from_min_size(place.min + step * at as f32, size);
            let label = format!("{} {name}", entry.label);
            self.number(ui, place, target, entry, part, &label, Some(color));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn number(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        target: &Target,
        entry: &Entry,
        part: usize,
        label: &str,
        mark: Option<Color32>,
    ) {
        let look = look::of(ui.ctx());
        let round = look.round();
        let id = field_id(target, entry, part);
        let mut text = part_text(&entry.value, part);
        if ui.memory(|memory| memory.has_focus(id)) {
            self.text(ui, place, target, entry, part, label, text);
        } else {
            let field = ui.interact(place, id, Sense::click_and_drag());
            let field = field.on_hover_cursor(CursorIcon::ResizeHorizontal);
            let number = part_number(&entry.value, part);
            field.widget_info(|| WidgetInfo::drag_value(true, number));
            call(ui, &field, label);
            if self.differs(target, entry, Some(part)) {
                text = DIFFERS.to_string();
            } else if entry.unit != Unit::None && mark.is_none() {
                text = format!("{text} {}", unit_text(entry.unit));
            }
            ui.painter().rect_filled(place, round, look.colors.field);
            if let Some((least, most)) = slides(target, entry) {
                let share = ((number - least) / (most - least)).clamp(0.0, 1.0) as f32;
                let filled = place.with_max_x(place.left() + place.width() * share);
                ui.painter()
                    .rect_filled(filled, round, look.colors.chosen_row.gamma_multiply(0.6));
            }
            if field.hovered() || field.dragged() {
                let line = ui.visuals().widgets.noninteractive.bg_stroke;
                ui.painter()
                    .rect_stroke(place, round, line, StrokeKind::Inside);
            }
            words(
                ui,
                place.shrink2(vec2(look.sizes.between_wide, 0.0)),
                &text,
                look.colors.text,
            );
            if field.clicked() {
                field.request_focus();
            }
            self.drag(ui, &field, target, entry, part);
        }
        if let Some(color) = mark {
            let edge = place.with_max_x(place.left() + look.sizes.mark);
            let round = CornerRadius {
                ne: 0,
                se: 0,
                ..round
            };
            ui.painter().rect_filled(edge, round, color);
        }
    }

    fn drag(&mut self, ui: &Ui, field: &Response, target: &Target, entry: &Entry, part: usize) {
        let start = part_number(&entry.value, part);
        if field.drag_started() {
            self.let_go();
            self.held = Some(Held {
                target: target.clone(),
                others: self.others.clone(),
                entry: entry.clone(),
                part,
                exact: start,
                picked: None,
                keep: false,
            });
        }
        let Some(held) = self.held.as_mut().filter(|held| {
            field.dragged()
                && held.picked.is_none()
                && held.is(target, &entry.slot)
                && held.part == part
        }) else {
            return;
        };
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        let shift = ui.input(|input| input.modifiers.shift);
        let slower = if shift { SLOWER } else { 1.0 };
        let moved = f64::from(field.drag_delta().x);
        let a_point = match slides(target, entry) {
            Some((least, most)) => (most - least) / f64::from(field.rect.width().max(1.0)),
            None => per_point(&entry.takes, entry.unit, held.exact),
        };
        held.exact += moved * slower * a_point;
        if let Some(value) = dragged(&entry.takes, &entry.value, part, held.exact) {
            held.entry.value = value;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        target: &Target,
        entry: &Entry,
        part: usize,
        label: &str,
        text: String,
    ) {
        let id = field_id(target, entry, part);
        let differs = self.differs(target, entry, Some(part));
        let text = if differs { String::new() } else { text };
        let focused = ui.memory(|memory| memory.has_focus(id));
        if focused && self.typing.as_ref().is_none_or(|typing| typing.id != id) {
            if let Some(before) = self.typing.take() {
                self.stop_typing(before);
            }
            select_all(ui.ctx(), id, &text);
            self.typing = Some(Typing {
                id,
                target: target.clone(),
                others: self.others.clone(),
                entry: entry.clone(),
                part,
                started: text.clone(),
                text: text.clone(),
            });
        }
        let mut idle = text;
        let buffer = match self.typing.as_mut().filter(|typing| typing.id == id) {
            Some(typing) => &mut typing.text,
            None => &mut idle,
        };
        let field = match entry.takes {
            Type::Lines { .. } => TextEdit::multiline(buffer).font(TextStyle::Monospace),
            _ => TextEdit::singleline(buffer),
        };
        let field = field.hint_text(if differs { DIFFERS } else { "" });
        let rows = place.height() / ui.text_style_height(&TextStyle::Monospace);
        let field = field
            .id(id)
            .margin(Margin::symmetric(6, 2))
            .align(Align2::LEFT_CENTER)
            .desired_width(place.width())
            .desired_rows(rows as usize)
            .min_size(place.size());
        let response = ui.put(place, field);
        call(ui, &response, label);
    }
}

fn slides(target: &Target, entry: &Entry) -> Option<(f64, f64)> {
    match (target, &entry.takes) {
        _ if matches!(entry.slot, Slot::Box(..)) => None,
        (Target::Material(_), Type::Real { min, max }) => Some((*min, *max)),
        (Target::Material(_) | Target::Carried(_), Type::Whole { min, max }) => {
            Some((*min as f64, *max as f64))
        }
        (Target::Carried(_), Type::Fixed { min, max }) => {
            let ends = (min.to_f64(), max.to_f64());
            (ends.1 - ends.0 <= WIDEST_SLIDER).then_some(ends)
        }
        _ => None,
    }
}

fn select_all(context: &Context, id: Id, text: &str) {
    let mut state = TextEdit::load_state(context, id).unwrap_or_default();
    let all = egui::text::CCursorRange::select_all_str(text);
    state.cursor.set_char_range(Some(all));
    state.store(context, id);
}

fn field_id(target: &Target, entry: &Entry, part: impl Hash + Debug) -> Id {
    Id::unique(("details", target, &entry.slot, part))
}

pub(crate) fn call(ui: &Ui, response: &Response, label: &str) {
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(label));
}

struct Row {
    label: Rect,
    value: Rect,
    end: Rect,
}

fn width_of_each(room: f32, numbers: usize, between: f32) -> f32 {
    let numbers = numbers as f32;
    (room - (numbers - 1.0) * between) / numbers
}

fn row(ui: &mut Ui, name: &str, height: f32, numbers: usize, before: f32) -> Row {
    let look = look::of(ui.ctx());
    let sizes = &look.sizes;
    let (inset, between) = (sizes.between_wide, sizes.between_high);
    let room = ui.available_width();
    let label_width = (room * LABEL_SHARE).max(sizes.least_label);
    let font = TextStyle::Body.resolve(ui.style());
    let words = ui
        .painter()
        .layout_no_wrap(name.to_string(), font, look.colors.text);
    let beside = words.size().x <= label_width - inset - between;
    let fits = |room: f32| width_of_each(room - before, numbers, between) >= sizes.least_number;
    let whole = room - inset - sizes.reset;
    let short = room - label_width - sizes.reset;
    let one_fits = short - before >= sizes.least_number;
    let above = !beside || (!fits(short) && (fits(whole) || !one_fits));
    let stacked = !fits(if above { whole } else { short });
    let mut value_height = height;
    if stacked {
        value_height += (numbers - 1) as f32 * (sizes.field + between);
    }
    let above_height = if above { sizes.field } else { 0.0 };
    let size = vec2(room, above_height + value_height);
    let (place, _) = ui.allocate_exact_size(size, Sense::hover());
    let end = place.right() - sizes.reset;
    let left = place.left() + inset;
    let (value_left, label_right) = if above {
        (left, end)
    } else {
        let split = place.left() + label_width;
        (split, split - between)
    };
    let label_bottom = place.top() + sizes.field;
    Row {
        label: Rect::from_min_max(pos2(left, place.top()), pos2(label_right, label_bottom)),
        value: Rect::from_min_max(
            pos2(value_left, place.top() + above_height),
            pos2(end, place.bottom()),
        ),
        end: Rect::from_min_size(pos2(end, place.top()), vec2(sizes.reset, sizes.field)),
    }
}

pub(crate) fn words(ui: &mut Ui, place: Rect, text: &str, color: Color32) -> Response {
    let left = Flow::left_to_right(Align::Center);
    let builder = UiBuilder::new().max_rect(place).layout(left);
    let text = RichText::new(text).color(color);
    ui.scope_builder(builder, |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(place));
        ui.add(Label::new(text).truncate().selectable(false))
    })
    .inner
}

fn inside<R>(
    ui: &mut Ui,
    place: Rect,
    target: &Target,
    entry: &Entry,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let builder = UiBuilder::new()
        .max_rect(place)
        .id_salt((target, &entry.slot))
        .layout(Flow::left_to_right(Align::Center));
    ui.scope_builder(builder, add).inner
}
