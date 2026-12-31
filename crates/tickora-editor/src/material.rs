use egui::style::ScrollStyle;
use egui::{
    Color32, ComboBox, Context, Key, Mesh, Rect, Role, ScrollArea, Sense, Shape, TextEdit, Ui,
    WidgetInfo, vec2,
};
use tickora_app::Picture;
use tickora_core::path::AssetPath;
use tickora_level::materials::{
    Held, Sheet, can_be_layers, free_name, new_material, with_value, worn_by,
};
use tickora_project::folder::ASSET_FOLDER;
use tickora_project::member_text::Mistake;
use tickora_project::{
    Author, Command, Edit, Field, Json, Object, ObjectId, Type, Unit, Value, material_file,
    material_name,
};
use tickora_render::material_members::{Takes, Usual};
use tickora_render::{Material, MaterialFile, MeshInstance, PerspectiveCamera, Rotator, Shading};

use crate::canvas::{Canvas, Graphics};
use crate::details::{Details, call};
use crate::fields::{Entry, Section, Slot, Target, shown_name};
use crate::files::PICTURES;
use crate::look;
use crate::open::OpenProject;
use crate::samples::{RADIUS_CM, Sample, lit_scene, stand_bars_behind_glass};
use crate::selection::Selection;
use crate::view::{WHOLE_PICTURE, whole_pixels};

const SETTING: &str = "material";
const FIRST_NAME: &str = "material";
const PREVIEW: &str = "Material preview";
const LARGEST_PREVIEW: f32 = 180.0;
const PREVIEW_SHARE: f32 = 0.6;
const FIELD_OF_VIEW: f64 = 30.0;
const ROOM_AROUND: f64 = 1.08;
const WALL_TURNED: f64 = 20.0;
const LINES_AROUND: usize = 2;
pub(crate) const SCROLL_BAR: f32 = 8.0;
const GONE: &str = "the material is no longer in the project";

#[derive(Clone, Debug, PartialEq, Eq)]
enum Shown {
    Nothing,
    File(AssetPath),
    WithoutFile(String),
}

struct Naming {
    copies: bool,
    name: String,
    fresh: bool,
}

enum Ask {
    Make { name: String, text: String },
    PutOn(Vec<ObjectId>, Option<AssetPath>),
}

#[derive(Clone, Debug, PartialEq)]
struct Seen {
    revision: u64,
    previews: u64,
    assets_read: u64,
    file: AssetPath,
    sample: Sample,
    pixels: (u32, u32),
}

#[derive(Default)]
struct Preview {
    graphics: Option<Graphics>,
    canvas: Option<Canvas>,
    seen: Option<Seen>,
    problem: Option<String>,
    pictures: u64,
    place: Option<Rect>,
}

pub struct MaterialPanel {
    shown: Shown,
    form: Details,
    naming: Option<Naming>,
    sample: Sample,
    preview: Preview,
    asks: Vec<Ask>,
    refused: Option<String>,
}

impl Default for MaterialPanel {
    fn default() -> MaterialPanel {
        MaterialPanel {
            shown: Shown::Nothing,
            form: Details::default(),
            naming: None,
            sample: Sample::default(),
            preview: Preview::default(),
            asks: Vec::new(),
            refused: None,
        }
    }
}

fn takes(held: &Held, names: &[String]) -> Type {
    match held.member.takes {
        Takes::Number { least, most } => Type::Real {
            min: least,
            max: most,
        },
        Takes::Count { least, most } => Type::Whole {
            min: least.into(),
            max: most.into(),
        },
        Takes::Colour => Type::Color,
        Takes::Choice(words) => Type::choice(words),
        Takes::Picture => Type::asset_or_none(&PICTURES),
        Takes::Material => Type::Choice(names.to_vec()),
    }
}

fn usual(held: &Held, glows: bool) -> Value {
    match held.usual {
        Usual::Colour(_) if held.member.name == "glow" && glows => Value::Color([1.0; 3]),
        Usual::Colour(parts) => Value::Color(parts),
        Usual::Number(number) if matches!(held.member.takes, Takes::Count { .. }) => {
            Value::Whole(number as i64)
        }
        Usual::Number(number) => Value::Real(number),
        Usual::Word(word) => Value::Text(word.to_string()),
        Usual::Nothing => Value::Text(String::new()),
    }
}

fn entry(held: &Held, names: &[String], glows: bool) -> Entry {
    let takes = takes(held, names);
    let usual = usual(held, glows);
    let written = held.value.as_ref();
    let value = written.and_then(|json| match (&takes, json) {
        (Type::Choice(_) | Type::Asset { .. }, Json::Text(text)) => Some(Value::Text(text.clone())),
        (takes, json) => takes.read(json).ok(),
    });
    let default = (held.member.takes != Takes::Material).then(|| usual.clone());
    Entry {
        slot: Slot::Setting(held.member.key()),
        label: held.member.label.to_string(),
        help: held.member.help.to_string(),
        takes,
        unit: Unit::None,
        value: value.unwrap_or(usual),
        default,
    }
}

fn sections(sheet: &Sheet, names: &[String]) -> Vec<Section> {
    let glows = sheet
        .held
        .iter()
        .any(|held| held.member.name == "glow_picture" && held.value.is_some());
    let mut sections: Vec<Section> = Vec::new();
    for held in &sheet.held {
        let group = held.member.group;
        let own = entry(held, names, glows);
        match sections.iter_mut().find(|section| section.title == group) {
            Some(section) => section.entries.push(own),
            None => sections.push(Section {
                title: group.to_string(),
                help: format!("Values of the file under {group}"),
                entries: vec![own],
                unknown: Vec::new(),
            }),
        }
    }
    if !sheet.kept.is_empty() {
        sections.push(Section {
            title: "Other Lines".to_string(),
            help: "Lines of the file that change nothing here. They stay as they are".to_string(),
            entries: Vec::new(),
            unknown: sheet.kept.clone(),
        });
    }
    sections
}

fn inside_assets(file: &AssetPath) -> Option<&str> {
    let inside = file.as_str().strip_prefix(ASSET_FOLDER)?;
    inside.strip_prefix('/')
}

fn changed(
    project: &OpenProject,
    file: &AssetPath,
    slot: &Slot,
    value: Option<&Value>,
) -> Result<String, String> {
    let Slot::Setting(key) = slot else {
        return Err("is not a value of a material".to_string());
    };
    let text = project.project().text(file).ok_or(GONE)?;
    let own = material_name(file).unwrap_or_default();
    let others = can_be_layers(project.assets().set(), own);
    with_value(text, key, value.map(Value::to_json), &others)
}

pub(crate) fn write(
    project: &mut OpenProject,
    file: &AssetPath,
    slot: &Slot,
    label: &str,
    value: Option<&Value>,
) -> Result<(), String> {
    let text = changed(project, file, slot, value)?;
    let does = if value.is_some() { "Set" } else { "Reset" };
    let own = material_name(file).unwrap_or(file.as_str());
    let name = format!("{does} {label} of {own}");
    run_text(project, file, &name, text)
}

pub(crate) fn run_text(
    project: &mut OpenProject,
    file: &AssetPath,
    name: &str,
    text: String,
) -> Result<(), String> {
    let commands = vec![Command::new(file, Edit::Text(Some(text)))];
    project
        .run(Author::Person, name, commands)
        .map(|_| ())
        .map_err(|refusal| refusal.error.to_string())
}

fn put_on(
    project: &mut OpenProject,
    ids: &[ObjectId],
    file: Option<&AssetPath>,
) -> Result<(), String> {
    let level = project.level().ok_or("No level is open")?;
    let whose = match ids {
        [id] => level.object(id).map_or("", shown_name).to_string(),
        ids => format!("{} objects", ids.len()),
    };
    let name = match file {
        Some(file) => format!("Put {} on {whose}", material_name(file).unwrap_or_default()),
        None => format!("Take the material off {whose}"),
    };
    let value = file.and_then(inside_assets);
    let value = value.map(|file| Value::Text(file.to_string()));
    let level = project.file().clone();
    let commands = ids.iter().map(|id| {
        let field = Field::Setting(SETTING.to_string(), value.clone());
        Command::new(&level, Edit::Change(id.clone(), field))
    });
    project
        .run(Author::Person, &name, commands.collect())
        .map(|_| ())
        .map_err(|refusal| refusal.error.to_string())
}

fn file_called(name: &str) -> Result<AssetPath, String> {
    let words = name.split(|letter: char| !letter.is_alphanumeric());
    let words: Vec<String> = words
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    if words.is_empty() {
        return Err("Write a name with letters or digits".to_string());
    }
    material_file(&words.join("_"))
}

fn as_a_file(own: &Material) -> String {
    let own = if own.shading == Shading::Old && own.specular != [0.0; 3] {
        let (converted, _) = Material::from_old_shine(own.specular, own.specular_power);
        Material {
            shading: converted.shading,
            metal: converted.metal,
            rough: converted.rough,
            shine: converted.shine,
            ..*own
        }
    } else {
        *own
    };
    MaterialFile::of(&own).text()
}

impl Preview {
    fn draw(&mut self, project: &OpenProject, wanted: Seen) {
        if self.seen.as_ref() == Some(&wanted) {
            return;
        }
        self.problem = self.drawn(project, &wanted).err();
        self.pictures += u64::from(self.problem.is_none());
        self.seen = Some(wanted);
    }

    fn drawn(&mut self, project: &OpenProject, wanted: &Seen) -> Result<(), String> {
        let graphics = self.graphics.as_ref().ok_or("there is no graphics card")?;
        let name = material_name(&wanted.file).ok_or(GONE)?;
        let set = project.assets().set();
        let away = RADIUS_CM / (FIELD_OF_VIEW.to_radians() / 2.0).sin() * ROOM_AROUND;
        let ahead = Rotator::new(0.0, 0.0, 0.0);
        let camera = PerspectiveCamera::new([-away, 0.0, 0.0], ahead, FIELD_OF_VIEW)?;
        let mut scene = lit_scene(camera, ahead, RADIUS_CM);
        let mut instance = MeshInstance::new(wanted.sample.wearing(set, name), [0.0; 3]);
        if wanted.sample == Sample::Wall {
            instance.rotation = Rotator::new(0.0, WALL_TURNED, 0.0);
        }
        scene.instances = vec![instance];
        scene.materials = set.materials.clone();
        let textures = set.textures.iter();
        scene.textures = textures
            .map(|(name, texture)| (name.clone(), texture.image.clone()))
            .collect();
        stand_bars_behind_glass(&mut scene, ahead, RADIUS_CM);
        if self.canvas.is_none() {
            self.canvas = Some(Canvas::new(graphics, wanted.pixels)?);
        }
        let canvas = self.canvas.as_mut().ok_or("there is no picture")?;
        canvas.resize(wanted.pixels)?;
        canvas.show(&Picture::new(scene, Vec::new()))
    }
}

impl MaterialPanel {
    pub(crate) fn with_graphics(graphics: Graphics) -> MaterialPanel {
        MaterialPanel {
            preview: Preview {
                graphics: Some(graphics),
                ..Preview::default()
            },
            ..MaterialPanel::default()
        }
    }

    pub(crate) fn forget_project(&mut self) {
        let graphics = self.preview.graphics.take();
        *self = MaterialPanel::default();
        self.preview.graphics = graphics;
    }

    pub fn file(&self) -> Option<&AssetPath> {
        match &self.shown {
            Shown::File(file) => Some(file),
            _ => None,
        }
    }

    pub fn preview_place(&self) -> Option<Rect> {
        self.preview.place
    }

    pub fn previews_drawn(&self) -> u64 {
        self.preview.pictures
    }

    pub fn refused(&self) -> Option<&str> {
        self.refused.as_deref().or_else(|| self.form.refused())
    }

    pub(crate) fn form_mut(&mut self) -> &mut Details {
        &mut self.form
    }

    pub(crate) fn is_changing(&self) -> bool {
        self.form.is_changing()
    }

    pub(crate) fn finish(&mut self, project: &mut OpenProject) -> bool {
        self.refused = None;
        self.form.forget_refusal();
        self.form.finish(project)
    }

    pub(crate) fn show_file(&mut self, file: AssetPath) {
        self.shown = Shown::File(file);
        self.naming = None;
        self.refused = None;
        self.form.forget_refusal();
    }

    pub(crate) fn show_named(&mut self, name: &str, project: &OpenProject) {
        let file = material_file(name).ok();
        match file.filter(|file| project.project().text(file).is_some()) {
            Some(file) => self.show_file(file),
            None => {
                self.shown = Shown::WithoutFile(name.to_string());
                self.naming = None;
            }
        }
    }

    pub(crate) fn settle(&mut self, context: &Context, project: &mut OpenProject) -> bool {
        let before = (project.revision(), project.previews());
        self.form.end(context, project);
        for ask in std::mem::take(&mut self.asks) {
            let done = match ask {
                Ask::Make { name, text } => self.make(project, &name, text),
                Ask::PutOn(ids, file) => put_on(project, &ids, file.as_ref()),
            };
            self.refused = done.err();
            context.request_repaint();
        }
        let shown = self.form.held_material().map(|(file, slot, value)| {
            let text = changed(project, file, slot, Some(value));
            text.map(|text| (file.clone(), text))
        });
        match shown {
            Some(Ok((file, text))) => project.preview_text(&file, text),
            Some(Err(reason)) => self.form.refuse(reason),
            None => project.stop_text_preview(),
        }
        if (project.revision(), project.previews()) != before {
            context.request_repaint();
        }
        project.revision() != before.0
    }

    fn make(&mut self, project: &mut OpenProject, name: &str, text: String) -> Result<(), String> {
        let file = material_file(name)?;
        if project.project().text(&file).is_some() {
            return Err(format!("{file} is already there. Choose another name"));
        }
        run_text(project, &file, &format!("New material {name}"), text)?;
        self.show_file(file);
        Ok(())
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, project: &OpenProject, selection: &Selection) {
        self.preview.place = None;
        if let Shown::File(file) = &self.shown
            && project.project().text(file).is_none()
        {
            self.shown = Shown::Nothing;
        }
        self.head(ui, project);
        self.ask_for_a_name(ui, project);
        match self.shown.clone() {
            Shown::Nothing => {
                ui.weak("Click a material in the Content Browser, or click a surface of the chosen object");
            }
            Shown::WithoutFile(name) => self.without_file(ui, project, &name),
            Shown::File(file) => self.sheet(ui, project, selection, &file),
        }
    }

    fn head(&mut self, ui: &mut Ui, project: &OpenProject) {
        let now = self.file().and_then(material_name).unwrap_or("Choose one");
        let now = now.to_string();
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            let list = ComboBox::from_id_salt("material file")
                .selected_text(&now)
                .truncate()
                .show_ui(ui, |ui| {
                    for (file, _) in project.project().texts() {
                        let Some(name) = material_name(file) else {
                            continue;
                        };
                        if ui.selectable_label(name == now, name).clicked() {
                            chosen = Some(file.clone());
                        }
                    }
                });
            call(ui, &list.response, "Material file");
            let about = "Make a new material";
            if ui.button("New").on_hover_text(about).clicked() {
                self.naming = Some(Naming {
                    copies: false,
                    name: free_name(project.project(), FIRST_NAME),
                    fresh: true,
                });
            }
            let own = self.file().and_then(material_name).map(str::to_string);
            let about = "Make another material that begins like this one";
            let copy = ui.add_enabled(own.is_some(), egui::Button::new("Copy"));
            if let (true, Some(own)) = (copy.on_hover_text(about).clicked(), own) {
                self.naming = Some(Naming {
                    copies: true,
                    name: free_name(project.project(), own.rsplit('/').next().unwrap_or(&own)),
                    fresh: true,
                });
            }
        });
        if let Some(file) = chosen {
            self.show_file(file);
            ui.ctx().request_repaint();
        }
    }

    fn ask_for_a_name(&mut self, ui: &mut Ui, project: &OpenProject) {
        let Some(mut naming) = self.naming.take() else {
            return;
        };
        let look = look::of(ui.ctx());
        let mut confirmed = false;
        let mut cancelled = false;
        let field = TextEdit::singleline(&mut naming.name)
            .hint_text("Name of the material")
            .desired_width(f32::INFINITY);
        let field = ui.add(field);
        call(ui, &field, "Name of the material");
        if std::mem::take(&mut naming.fresh) {
            field.request_focus();
        }
        confirmed |= field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        cancelled |= field.lost_focus() && ui.input(|input| input.key_pressed(Key::Escape));
        let file = file_called(&naming.name);
        match &file {
            Ok(file) => ui.weak(file.as_str()),
            Err(reason) => ui.colored_label(look.colors.warning, reason),
        };
        ui.horizontal(|ui| {
            confirmed |= ui.button("Create").clicked();
            cancelled |= ui.button("Cancel").clicked();
        });
        if cancelled {
            return;
        }
        if let (true, Ok(file)) = (confirmed, &file) {
            let from = self.file().filter(|_| naming.copies);
            let from = from.and_then(|from| project.project().text(from));
            self.asks.push(Ask::Make {
                name: material_name(file).unwrap_or_default().to_string(),
                text: from.map_or_else(new_material, str::to_string),
            });
            return;
        }
        self.naming = Some(naming);
    }

    fn without_file(&mut self, ui: &mut Ui, project: &OpenProject, name: &str) {
        ui.label(format!("This surface is {name:?}. It has no file yet"));
        let about =
            "Write a file for it that begins with the look it has now, so that you can change it";
        if ui
            .button("Make Its Material")
            .on_hover_text(about)
            .clicked()
        {
            let own = project.assets().set().materials.get(name);
            let own = own.copied().unwrap_or_default();
            self.asks.push(Ask::Make {
                name: name.to_string(),
                text: as_a_file(&own),
            });
        }
    }

    fn sheet(
        &mut self,
        ui: &mut Ui,
        project: &OpenProject,
        selection: &Selection,
        file: &AssetPath,
    ) {
        let text = project.text(file).unwrap_or_default().to_string();
        let sheet = Sheet::read(&text);
        self.small_view(ui, project, file);
        self.putting_on(ui, project, selection, file);
        ui.spacing_mut().scroll = ScrollStyle {
            bar_width: SCROLL_BAR,
            ..ScrollStyle::solid()
        };
        ScrollArea::vertical()
            .auto_shrink(false)
            .id_salt(file)
            .show(ui, |ui| {
                mistakes(ui, &text, &sheet.mistakes);
                notes(ui, &sheet.notes);
                let own = material_name(file).unwrap_or_default();
                let names = can_be_layers(project.assets().set(), own);
                let sections = sections(&sheet, &names);
                let target = Target::Material(file.clone());
                self.form.form(ui, &target, &sections, project);
            });
    }

    fn small_view(&mut self, ui: &mut Ui, project: &OpenProject, file: &AssetPath) {
        let side = (ui.available_width() * PREVIEW_SHARE).min(LARGEST_PREVIEW);
        let scale = ui.pixels_per_point();
        ui.horizontal_top(|ui| {
            let (place, response) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
            let place = whole_pixels(place, scale);
            response.widget_info(|| WidgetInfo::labeled(Role::Image, true, PREVIEW));
            let pixels = (place.size() * scale).round();
            let wanted = Seen {
                revision: project.revision(),
                previews: project.previews(),
                assets_read: project.assets_read(),
                file: file.clone(),
                sample: self.sample,
                pixels: (pixels.x as u32, pixels.y as u32),
            };
            self.preview.draw(project, wanted);
            match (&self.preview.problem, &self.preview.canvas) {
                (None, Some(canvas)) => {
                    let mut picture = Mesh::with_texture(canvas.texture());
                    picture.add_rect_with_uv(place, WHOLE_PICTURE, Color32::WHITE);
                    ui.painter().add(Shape::mesh(picture));
                    self.preview.place = Some(place);
                }
                (problem, _) => {
                    let look = look::of(ui.ctx());
                    ui.painter()
                        .rect_filled(place, look.round(), look.colors.field);
                    response.on_hover_text(problem.as_deref().unwrap_or("Nothing is drawn"));
                }
            }
            ui.vertical(|ui| {
                for sample in Sample::ALL {
                    let is_now = self.sample == sample;
                    if ui.selectable_label(is_now, sample.name()).clicked() {
                        self.sample = sample;
                        ui.ctx().request_repaint();
                    }
                }
            });
        });
    }

    fn putting_on(
        &mut self,
        ui: &mut Ui,
        project: &OpenProject,
        selection: &Selection,
        file: &AssetPath,
    ) {
        let Some(level) = project.level() else {
            return;
        };
        let kinds = project.project().kinds();
        let meshes = selection.objects(level);
        let meshes: Vec<&Object> = meshes
            .filter(|object| {
                let base = object.base_kind(kinds);
                base == "mesh" || tickora_shapes::is_shape(base)
            })
            .collect();
        let wears = |object: &Object| match object.get(kinds, SETTING) {
            Some(Value::Text(text)) => text.clone(),
            _ => String::new(),
        };
        let ids = || meshes.iter().map(|object| object.id().clone()).collect();
        let inside = inside_assets(file).unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            let whose = match &meshes[..] {
                [] => "the Chosen Object".to_string(),
                [object] => shown_name(object).to_string(),
                objects => format!("{} Objects", objects.len()),
            };
            let can = meshes.iter().any(|object| wears(object) != inside);
            let put = ui.add_enabled(can, egui::Button::new(format!("Put on {whose}")));
            let why = if meshes.is_empty() {
                "Choose a mesh or a shape in the level first"
            } else {
                "It has this material already"
            };
            if put.on_disabled_hover_text(why).clicked() {
                self.asks.push(Ask::PutOn(ids(), Some(file.clone())));
            }
            if meshes.iter().any(|object| !wears(object).is_empty()) {
                let about = "Show the materials of the model again";
                if ui.button("Take Off").on_hover_text(about).clicked() {
                    self.asks.push(Ask::PutOn(ids(), None));
                }
            }
            match worn_by(level, inside) {
                0 => {}
                1 => {
                    ui.weak("On 1 object here");
                }
                count => {
                    ui.weak(format!("On {count} objects here"));
                }
            }
        });
    }
}

pub(crate) fn mistake_at(ui: &mut Ui, text: &str, mistake: &Mistake) {
    let warning = look::of(ui.ctx()).colors.warning;
    ui.colored_label(
        warning,
        format!("Line {}: {}", mistake.line, mistake.reason),
    );
    let first = mistake.line.saturating_sub(LINES_AROUND).max(1);
    let lines = text.lines().enumerate().skip(first - 1);
    for (at, line) in lines.take(2 * LINES_AROUND + 1) {
        let words = egui::RichText::new(format!("{:>3}  {line}", at + 1)).monospace();
        if at + 1 == mistake.line {
            ui.colored_label(warning, words);
        } else {
            ui.weak(words);
        }
    }
}

fn mistakes(ui: &mut Ui, text: &str, found: &[Mistake]) {
    for mistake in found {
        mistake_at(ui, text, mistake);
        ui.weak("Until this is mended the surface is drawn without the file. Undo takes back a change from outside");
    }
}

fn notes(ui: &mut Ui, found: &[Mistake]) {
    for note in found {
        ui.weak(format!("Line {}: {}", note.line, note.reason));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_name_becomes_a_file_in_the_folder_of_materials() {
        let file = file_called(" Wet Rock 2 ").unwrap();
        assert_eq!(file.as_str(), "assets/materials/wet_rock_2.material.json");
        assert!(file_called(" / ").is_err());
        assert_eq!(
            inside_assets(&file),
            Some("materials/wet_rock_2.material.json")
        );
    }

    #[test]
    fn every_value_of_a_new_material_has_a_field_that_reads_it() {
        let sheet = Sheet::read(&new_material());
        let sections = sections(&sheet, &["brick".to_string()]);
        let entries: Vec<&Entry> = sections.iter().flat_map(|it| &it.entries).collect();
        assert_eq!(entries.len(), sheet.held.len());
        let rough = entries.iter().find(|entry| entry.label == "Roughness");
        assert_eq!(rough.unwrap().value, Value::Real(0.8));
        assert!(entries.iter().all(|entry| entry.label != "Red Layer"));
        let titles: Vec<&str> = sections.iter().map(|it| it.title.as_str()).collect();
        assert_eq!(titles, ["Surface", "Pictures", "Glow"]);
    }
}
