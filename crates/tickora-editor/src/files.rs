use std::collections::BTreeMap;

use egui::{Rect, RichText, ScrollArea, TextEdit, TextStyle, TextureHandle, Ui, pos2, vec2};
use tickora_app::Preview;
use tickora_audio::Pick;
use tickora_core::path::AssetPath;
use tickora_project::folder::ASSET_FOLDER;
use tickora_project::{MATERIAL_ENDING, Value};

use crate::details::call;
use crate::fields::{Entry, Slot};
use crate::icons;
use crate::look;
use crate::open::OpenProject;
use crate::several::DIFFERS;
use crate::when::{MANY, TALLEST_LIST, combo, icon_button};

pub(crate) const PICTURE: f32 = 56.0;
const NONE: &str = "None";
const BUMPS: &str = "bumps_picture";
const SOUNDS: [&str; 5] = ["wav", "ogg", "oga", "mp3", "flac"];
const MODELS: [&str; 3] = ["glb", "gltf", "obj"];
pub(crate) const PICTURES: [&str; 3] = [".png", ".jpg", ".jpeg"];

#[derive(Default)]
pub(crate) struct Files {
    search: String,
    wanted: Vec<AssetPath>,
    pictures: BTreeMap<AssetPath, TextureHandle>,
    heard: Option<AssetPath>,
}

fn ends_with(file: &AssetPath, endings: &[&str]) -> bool {
    file.ending()
        .is_some_and(|it| endings.contains(&it.as_str()))
}

fn has_a_picture(file: &AssetPath) -> bool {
    let text = file.as_str();
    ends_with(file, &MODELS)
        || text.ends_with(MATERIAL_ENDING)
        || PICTURES.iter().any(|ending| text.ends_with(ending))
}

fn called(file: &AssetPath) -> &str {
    let name = file.file_name().strip_suffix(MATERIAL_ENDING);
    name.unwrap_or_else(|| file.stem())
}

pub(crate) fn takes_a_picture(endings: &[String]) -> bool {
    endings.iter().any(|ending| ending == PICTURES[0])
}

fn in_project(file: &AssetPath) -> Option<AssetPath> {
    AssetPath::new(&format!("{ASSET_FOLDER}/{file}")).ok()
}

pub(crate) fn hear(
    project: &OpenProject,
    file: &AssetPath,
    aloud: bool,
) -> Result<Option<Preview>, String> {
    let sounds = project.assets().set();
    let source = sounds.sound_source(file.stem(), Pick::default());
    let source = source.map_err(|error| error.to_string())?;
    aloud.then(|| Preview::play(&source)).transpose()
}

pub(crate) fn room_for(ui: &Ui, value: &Value) -> f32 {
    let sizes = look::of(ui.ctx()).sizes;
    let file = match value {
        Value::Text(path) => AssetPath::new(path).ok(),
        _ => None,
    };
    let Some(file) = file else {
        return sizes.least_number;
    };
    let font = TextStyle::Button.resolve(ui.style());
    let color = ui.visuals().text_color();
    let words = ui
        .painter()
        .layout_no_wrap(called(&file).to_string(), font, color);
    let heard = if ends_with(&file, &SOUNDS) {
        sizes.reset
    } else {
        0.0
    };
    let arrow = ui.spacing().icon_width + ui.spacing().icon_spacing;
    words.size().x + arrow + 2.0 * ui.spacing().button_padding.x + heard
}

impl Files {
    pub fn take_wanted(&mut self) -> Vec<AssetPath> {
        std::mem::take(&mut self.wanted)
    }

    pub fn receive(&mut self, pictures: BTreeMap<AssetPath, TextureHandle>) {
        self.pictures = pictures;
    }

    pub fn take_heard(&mut self) -> Option<AssetPath> {
        self.heard.take()
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        entry: &Entry,
        (endings, optional): (&[String], bool),
        differs: bool,
        project: &OpenProject,
    ) -> Option<String> {
        let Value::Text(now) = &entry.value else {
            return None;
        };
        let sizes = look::of(ui.ctx()).sizes;
        let file = AssetPath::new(now).ok();
        let is_there = file.as_ref().and_then(in_project).is_some_and(|file| {
            let files = project.assets().files().iter();
            let root = project.folder().root();
            project.text(&file).is_some()
                || files
                    .into_iter()
                    .any(|it| it.path == root.join(file.as_str()))
        });
        let warn = ui.visuals().warn_fg_color;
        let shown = match now.as_str() {
            _ if differs => RichText::new(DIFFERS),
            "" if optional => RichText::new(NONE),
            "" => RichText::new("Choose a file").color(warn),
            _ if is_there => RichText::new(file.as_ref().map_or("", called)),
            path => RichText::new(format!("{path} is not there")).color(warn),
        };
        let mut place = place;
        if takes_a_picture(endings) && place.height() > sizes.field {
            let side = place.height();
            let (shown, rest) = place.split_left_right_at_x(place.left() + side);
            if is_there && let Some(file) = &file {
                self.picture_in(ui, shown, file);
            } else {
                let look = look::of(ui.ctx());
                ui.painter()
                    .rect_filled(shown, look.round(), look.colors.field);
            }
            let left = rest.left() + sizes.between_high;
            let height = vec2(rest.right() - left, sizes.field);
            place = Rect::from_min_size(pos2(left, rest.top()), height);
        }
        if let Some(file) = file.filter(|it| is_there && ends_with(it, &SOUNDS)) {
            let end = place.with_min_x(place.right() - sizes.reset);
            place.max.x = end.left();
            let label = format!("Hear {}", entry.label);
            if icon_button(ui, end, icons::HEAR, &label, "Hear it") {
                self.heard = Some(file);
            }
        }
        let mut chosen = None;
        let list = combo(ui, place, &entry.label, shown, |ui| {
            let mut files = project.files_to_add(endings);
            if takes_a_picture(endings) {
                let is_bumps = matches!(&entry.slot, Slot::Setting(name) if name == BUMPS);
                let first = if is_bumps { "normals" } else { "textures" };
                files.sort_by_key(|file| !file.as_str().starts_with(first));
            }
            chosen = self.list(ui, &files, optional, now);
        });
        if is_there {
            list.on_hover_text(now);
        }
        chosen.filter(|chosen| differs || chosen != now)
    }

    fn list(
        &mut self,
        ui: &mut Ui,
        files: &[AssetPath],
        optional: bool,
        now: &str,
    ) -> Option<String> {
        let mut chosen = None;
        if files.len() > MANY {
            let field = ui.add(TextEdit::singleline(&mut self.search).hint_text("Search"));
            call(ui, &field, "Search the files");
        } else {
            self.search.clear();
        }
        let wanted = self.search.trim().to_lowercase();
        if files.is_empty() {
            ui.weak("The project has no such file yet");
        }
        ScrollArea::vertical()
            .max_height(TALLEST_LIST)
            .show(ui, |ui| {
                if optional && ui.selectable_label(now.is_empty(), NONE).clicked() {
                    chosen = Some(String::new());
                }
                for file in files {
                    if !file.as_str().to_lowercase().contains(&wanted) {
                        continue;
                    }
                    ui.horizontal(|ui| {
                        if ends_with(file, &SOUNDS) {
                            let side = ui.spacing().interact_size.y;
                            let (_, place) = ui.allocate_space(vec2(side, side));
                            let label = format!("Hear {file}");
                            if icon_button(ui, place, icons::HEAR, &label, "Hear it") {
                                self.heard = Some(file.clone());
                            }
                        }
                        if has_a_picture(file) {
                            self.picture(ui, file);
                        }
                        if ui
                            .selectable_label(now == file.as_str(), file.as_str())
                            .clicked()
                        {
                            chosen = Some(file.to_string());
                        }
                    });
                }
            });
        if chosen.is_some() {
            ui.close();
        }
        chosen
    }

    fn picture(&mut self, ui: &mut Ui, file: &AssetPath) {
        let (_, place) = ui.allocate_space(vec2(PICTURE, PICTURE));
        self.picture_in(ui, place, file);
    }

    fn picture_in(&mut self, ui: &mut Ui, place: Rect, file: &AssetPath) {
        let Some(path) = in_project(file).filter(|_| ui.is_rect_visible(place)) else {
            return;
        };
        let look = look::of(ui.ctx());
        ui.painter()
            .rect_filled(place, look.round(), look.colors.field);
        if let Some(texture) = self.pictures.get(&path) {
            egui::Image::new(texture).paint_at(ui, place);
        }
        self.wanted.push(path);
    }
}
