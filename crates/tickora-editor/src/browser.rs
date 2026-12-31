use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{
    Align, Align2, Color32, Context, CornerRadius, CursorIcon, DragAndDrop, FontId, Galley, Id,
    Key, LayerId, Margin, Mesh, Order, Painter, Pos2, Rect, Response, RichText, Role, ScrollArea,
    Sense, Shape, TextEdit, TextStyle, TextureHandle, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use tickora_core::path::AssetPath;
use tickora_project::folder::ASSET_FOLDER;
use tickora_render::Reading;

use crate::content::{Branch, Content, ContentFile, Shown, Sort, Tile, last_part, parent};
use crate::icons;
use crate::look::{self, Look};
use crate::open::OpenProject;
use crate::placing::Carried;
use crate::small::{SmallPictures, State};
use crate::tables::how_it_is_read;

pub const ALL: &str = "All";
const LEAST_TREE_SHARE: f32 = 2.6;
const NAME_ROWS: usize = 2;
const WHOLE_PICTURE: Rect = Rect {
    min: Pos2::ZERO,
    max: pos2(1.0, 1.0),
};

#[derive(Default)]
pub struct Browser {
    content: Option<Content>,
    files_seen: Option<(u64, u64)>,
    folder: String,
    search: String,
    open: BTreeSet<String>,
    branches: Vec<Branch>,
    shown: Option<(String, Shown)>,
    chosen: Option<String>,
    look_for: Option<String>,
    pictures: SmallPictures,
    wants: Option<AssetPath>,
    wants_material: Option<AssetPath>,
    wants_carried: Option<AssetPath>,
    wants_table: Option<AssetPath>,
    wants_reading: Option<(AssetPath, Reading)>,
    has_keyboard: bool,
}

struct TileLook<'a> {
    look: &'a Look,
    name_font: FontId,
    small_font: FontId,
    name_height: f32,
}

enum Did {
    Nothing,
    Chose(String),
    Opened(String),
}

impl Browser {
    pub(crate) fn with_pictures(pictures: SmallPictures) -> Browser {
        Browser {
            pictures,
            ..Browser::default()
        }
    }

    pub fn pictures(&self) -> &SmallPictures {
        &self.pictures
    }

    pub(crate) fn forget_project(&mut self) {
        self.pictures.forget();
        *self = Browser::with_pictures(std::mem::take(&mut self.pictures));
    }

    pub(crate) fn take_level(&mut self) -> Option<AssetPath> {
        self.wants.take()
    }

    pub(crate) fn take_material(&mut self) -> Option<AssetPath> {
        self.wants_material.take()
    }

    pub(crate) fn take_carried(&mut self) -> Option<AssetPath> {
        self.wants_carried.take()
    }

    pub(crate) fn take_table(&mut self) -> Option<AssetPath> {
        self.wants_table.take()
    }

    pub(crate) fn take_reading(&mut self) -> Option<(AssetPath, Reading)> {
        self.wants_reading.take()
    }

    pub(crate) fn knows(&self, file: &AssetPath) -> bool {
        let content = self.content.as_ref();
        content.is_some_and(|content| content.file(file).is_some())
    }

    pub(crate) fn folder_words(&self) -> String {
        if self.folder.is_empty() {
            "the folders of the project".to_string()
        } else {
            self.folder.clone()
        }
    }

    pub(crate) fn begin(&mut self) {
        self.has_keyboard = false;
    }

    pub(crate) fn has_keyboard(&self) -> bool {
        self.has_keyboard
    }

    pub fn folder(&self) -> &str {
        &self.folder
    }

    pub fn go_to(&mut self, folder: &str) {
        self.folder = folder.to_string();
        self.search.clear();
        self.chosen = None;
        let mut above = parent(folder);
        while !above.is_empty() {
            self.open.insert(above.to_string());
            above = parent(above);
        }
        self.branches.clear();
    }

    pub fn reveal(&mut self, path: &str) {
        self.go_to(parent(path));
        self.chosen = Some(path.to_string());
        self.look_for = Some(path.to_string());
    }

    pub fn chosen(&self) -> Option<&str> {
        self.chosen.as_deref()
    }

    fn refresh(&mut self, project: &OpenProject) {
        let now = (project.revision(), project.assets_read());
        if self.files_seen != Some(now) {
            let before = self.files_seen.replace(now);
            let has_new_assets = before.is_some_and(|(_, read)| read != now.1);
            if has_new_assets {
                self.pictures.forget();
            }
            let levels = || project.project().levels().map(|(file, _)| file);
            let texts = || project.project().texts().map(|(file, _)| file);
            let is_new = self.content.is_none();
            let known = self.content.as_ref();
            let is_known = known.is_some_and(|content| {
                content.has_levels(levels()) && content.has_carried(texts())
            });
            if has_new_assets || !is_known {
                let root = project.folder().root();
                let files = project.assets().files();
                let content = Content::with_texts(root, files, levels(), texts());
                if is_new && self.folder.is_empty() && content.has_folder(ASSET_FOLDER) {
                    self.folder = ASSET_FOLDER.to_string();
                    self.open.insert(ASSET_FOLDER.to_string());
                }
                if !content.has_folder(&self.folder) {
                    self.folder.clear();
                }
                self.content = Some(content);
                self.shown = None;
                self.branches.clear();
            }
        }
        let Some(content) = &self.content else {
            return;
        };
        let is_shown = |(search, shown): &(String, Shown)| {
            *search == self.search && shown.folder() == self.folder
        };
        if !self.shown.as_ref().is_some_and(is_shown) {
            let shown = content.shown(&self.folder, &self.search);
            self.shown = Some((self.search.clone(), shown));
        }
        if self.branches.is_empty() {
            self.branches = content.branches(&self.open);
        }
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, project: &OpenProject) {
        self.refresh(project);
        self.pictures.receive(ui.ctx());
        let look = look::of(ui.ctx());
        let room = ui.available_rect_before_wrap();
        ui.allocate_rect(room, Sense::hover());
        if !room.is_positive() {
            return;
        }
        let tree = look.sizes.tree;
        let gap = look.sizes.between_wide;
        let (left, right) = if room.width() >= tree * LEAST_TREE_SHARE {
            let (left, right) = room.split_left_right_at_x(room.left() + tree);
            (Some(left), right.with_min_x(right.left() + gap * 2.0))
        } else {
            (None, room)
        };
        if let Some(left) = left {
            let line = left.right() + gap;
            ui.painter()
                .vline(line, room.y_range(), (1.0, look.colors.line));
            let mut ui = inside(ui, "tree", left);
            self.search_field(&mut ui);
            self.tree(&mut ui);
        }
        let mut ui = inside(ui, "tiles", right);
        if left.is_none() {
            self.search_field(&mut ui);
        }
        self.crumbs(&mut ui);
        self.tiles(&mut ui, project);
    }

    fn search_field(&mut self, ui: &mut Ui) {
        let look = look::of(ui.ctx());
        let sign = icons::text(icons::SEARCH, look.sizes.small_icon);
        let search = ui.add(
            TextEdit::singleline(&mut self.search)
                .hint_text("Search")
                .prefix(sign.color(look.colors.quiet_text))
                .margin(Margin::symmetric(6, 3))
                .desired_width(f32::INFINITY),
        );
        icons::name(ui, &search, "Search the Content Browser");
        if search.changed() {
            ui.ctx().request_repaint();
        }
    }

    fn tree(&mut self, ui: &mut Ui) {
        let look = look::of(ui.ctx());
        let height = look.sizes.row;
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut did = Did::Nothing;
        let mut turned = None;
        ScrollArea::vertical()
            .id_salt("folders")
            .auto_shrink(false)
            .show_rows(ui, height, self.branches.len() + 1, |ui, seen| {
                for row in seen {
                    let all = Branch {
                        path: String::new(),
                        name: ALL.to_string(),
                        depth: 0,
                        open: None,
                    };
                    let branch = row.checked_sub(1).map_or(&all, |row| &self.branches[row]);
                    let is_here = self.folder == branch.path;
                    let (response, on_arrow) = tree_row(ui, &look, branch, is_here);
                    if on_arrow || response.double_clicked() && branch.open.is_some() {
                        turned = Some(branch.path.clone());
                    } else if response.clicked() {
                        did = Did::Opened(branch.path.clone());
                    }
                }
            });
        if let Some(path) = turned {
            if !self.open.remove(&path) {
                self.open.insert(path);
            }
            self.branches.clear();
            ui.ctx().request_repaint();
        } else if let Did::Opened(path) = did {
            self.go_to(&path);
            ui.ctx().request_repaint();
        }
    }

    fn crumbs(&mut self, ui: &mut Ui) {
        let mut go_to = None;
        let color = look::of(ui.ctx()).colors.quiet_text;
        let quiet = |name: &str| RichText::new(name).color(color);
        let is_searching = !self.search.trim().is_empty();
        ui.horizontal_wrapped(|ui| {
            let mut ends = vec![0];
            ends.extend(self.folder.match_indices('/').map(|(at, _)| at));
            if !self.folder.is_empty() {
                ends.push(self.folder.len());
            }
            let last = ends.len() - 1;
            for (at, end) in ends.into_iter().enumerate() {
                let path = &self.folder[..end];
                let name = if path.is_empty() {
                    ALL
                } else {
                    last_part(path)
                };
                if at > 0 {
                    ui.weak("/");
                }
                if at == last && !is_searching {
                    ui.label(name);
                } else if ui.link(quiet(name)).clicked() {
                    go_to = Some(path.to_string());
                }
            }
        });
        if let Some(path) = go_to {
            self.go_to(&path);
            ui.ctx().request_repaint();
        }
    }

    fn tiles(&mut self, ui: &mut Ui, project: &OpenProject) {
        let (Some(content), Some((_, shown))) = (&self.content, &self.shown) else {
            return;
        };
        let look = look::of(ui.ctx());
        let body = TextStyle::Body.resolve(ui.style());
        let name_height = ui.text_style_height(&TextStyle::Body) * NAME_ROWS as f32;
        let tile = TileLook {
            look: &look,
            name_font: body,
            small_font: TextStyle::Small.resolve(ui.style()),
            name_height,
        };
        let around = look.sizes.between_high;
        let size = vec2(
            look.sizes.tile + around * 2.0,
            look.sizes.tile + name_height + around * 3.0,
        );
        let chosen = self.chosen.as_deref();
        let chosen = chosen.and_then(|path| content.file(&AssetPath::new(path).ok()?));
        let model = chosen.filter(|file| file.sort == Sort::Mesh);
        let model = model.and_then(ContentFile::in_assets);
        let between = ui.spacing().item_spacing.y;
        let mut footer = ui.text_style_height(&TextStyle::Body) + between;
        if model.is_some() {
            footer += ui.spacing().interact_size.y + between;
        }
        let room = (ui.available_height() - footer).max(0.0);
        let in_a_row = ((ui.available_width() / size.x) as usize).max(1);
        let rows = shown.len().div_ceil(in_a_row);
        let mut did = Did::Nothing;
        let mut has_keyboard = false;
        let mut missing: Vec<&ContentFile> = Vec::new();
        let look_for = self.look_for.take().and_then(|path| {
            (0..shown.len()).find(|at| {
                let tile = content.tile(shown, *at);
                tile.is_some_and(|tile| path_of(tile) == path)
            })
        });
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ScrollArea::vertical()
                .id_salt(("files", &self.folder, &self.search))
                .auto_shrink(false)
                .max_height(room)
                .show_rows(ui, size.y, rows, |ui, seen| {
                    let first = seen.start;
                    if let Some(at) = look_for {
                        let below = ((at / in_a_row) as f32 - first as f32) * size.y;
                        let top = ui.max_rect().left_top() + vec2(0.0, below);
                        ui.scroll_to_rect(Rect::from_min_size(top, size), None);
                    }
                    for row in seen {
                        for column in 0..in_a_row {
                            let Some(what) = content.tile(shown, row * in_a_row + column) else {
                                break;
                            };
                            let corner = ui.max_rect().min
                                + vec2(column as f32 * size.x, (row - first) as f32 * size.y);
                            let place = Rect::from_min_size(corner, size);
                            let is_chosen = self.chosen.as_deref() == Some(path_of(what));
                            let state = match what {
                                Tile::File(file)
                                    if matches!(
                                        file.sort,
                                        Sort::Mesh | Sort::Texture | Sort::Material
                                    ) =>
                                {
                                    let state = self.pictures.state(&file.path);
                                    if matches!(state, State::Waiting) && ui.is_rect_visible(place)
                                    {
                                        missing.push(file);
                                    }
                                    Some(state)
                                }
                                _ => None,
                            };
                            has_keyboard |=
                                ui.memory(|memory| memory.has_focus(tile_id(path_of(what))));
                            let done = show_tile(ui, &tile, place, what, is_chosen, state, project);
                            if !matches!(done, Did::Nothing) {
                                did = done;
                            }
                        }
                        ui.allocate_space(vec2(ui.available_width(), size.y));
                    }
                });
        });
        self.has_keyboard = has_keyboard;
        if let Some(model) = model {
            let readings = &project.assets().set().readings;
            let now = readings.get(model.as_str()).copied().unwrap_or_default();
            self.wants_reading = how_it_is_read(ui, now).map(|wanted| (model, wanted));
        }
        ui.weak(footer_text(content, shown, &self.search));
        let root = project.folder().root();
        let assets = project.assets().set();
        self.pictures
            .want(ui.ctx(), root, assets, content, &missing);
        match did {
            Did::Nothing => {}
            Did::Chose(path) => {
                let file = AssetPath::new(&path).ok();
                let file = file.and_then(|path| content.file(&path));
                let material = file.filter(|file| file.sort == Sort::Material);
                self.wants_material = material.map(|file| file.path.clone());
                let carried = file.filter(|file| matches!(file.sort, Sort::Item | Sort::Meter));
                self.wants_carried = carried.map(|file| file.path.clone());
                self.chosen = Some(path);
                ui.ctx().request_repaint();
            }
            Did::Opened(path) => {
                if content.has_folder(&path) {
                    self.go_to(&path);
                } else {
                    let file = AssetPath::new(&path).ok();
                    let file = file.and_then(|path| content.file(&path));
                    let level = file.filter(|file| file.sort == Sort::Level);
                    self.wants = level.map(|file| file.path.clone());
                    let table = file.filter(|file| file.sort == Sort::Table);
                    self.wants_table = table.map(|file| file.path.clone());
                    self.chosen = Some(path);
                }
                ui.ctx().request_repaint();
            }
        }
    }

    pub(crate) fn see(
        &mut self,
        context: &Context,
        project: &OpenProject,
        files: &[AssetPath],
    ) -> BTreeMap<AssetPath, TextureHandle> {
        self.refresh(project);
        self.pictures.receive(context);
        let Some(content) = &self.content else {
            return BTreeMap::new();
        };
        let mut seen = BTreeMap::new();
        let mut missing = Vec::new();
        for path in files {
            match self.pictures.state(path) {
                State::Ready(texture) => drop(seen.insert(path.clone(), texture.clone())),
                State::Waiting => missing.extend(content.file(path)),
                State::Failed(_) => {}
            }
        }
        let assets = project.assets().set();
        let root = project.folder().root();
        self.pictures.want(context, root, assets, content, &missing);
        seen
    }

    pub(crate) fn show_carried(&mut self, context: &Context) {
        let Some(carried) = DragAndDrop::payload::<Carried>(context) else {
            return;
        };
        let Some(at) = context.input(|input| input.pointer.latest_pos()) else {
            return;
        };
        context.set_cursor_icon(CursorIcon::Grabbing);
        let look = look::of(context);
        let layer = LayerId::new(Order::Tooltip, Id::unique("carried"));
        let painter = context.layer_painter(layer);
        let half = Vec2::splat(look.sizes.tile / 2.0);
        let place = Rect::from_min_size(at + Vec2::splat(look.sizes.icon), half);
        painter.rect_filled(place, look.round(), look.colors.field);
        match self.pictures.state(&carried.file.path) {
            State::Ready(texture) => {
                paint_picture(&painter, place, texture.id(), texture.resolution_vec2());
            }
            State::Failed(_) | State::Waiting => {
                let icon = icons::of_file(carried.file.sort);
                let size = half.x * 0.6;
                icons::draw(&painter, place.center(), size, icon, look.colors.text);
            }
        }
    }
}

fn inside(ui: &mut Ui, name: &str, place: Rect) -> Ui {
    let mut inside = ui.new_child(UiBuilder::new().id_salt(name).max_rect(place));
    inside.shrink_clip_rect(place);
    inside
}

fn tile_id(path: &str) -> Id {
    Id::unique(("content", path))
}

fn path_of(tile: Tile<'_>) -> &str {
    match tile {
        Tile::Folder { path, .. } => path,
        Tile::File(file) => file.path.as_str(),
    }
}

fn footer_text(content: &Content, shown: &Shown, search: &str) -> String {
    let count = |count: usize| match count {
        1 => "1 file".to_string(),
        count => format!("{count} files"),
    };
    if !search.trim().is_empty() {
        return format!("{} found", count(shown.files()));
    }
    match content.others(shown.folder()) {
        0 => count(shown.files()),
        others => format!("{}, {others} more of other types", count(shown.files())),
    }
}

fn tree_row(ui: &mut Ui, look: &Look, branch: &Branch, is_here: bool) -> (Response, bool) {
    let (colors, sizes) = (&look.colors, &look.sizes);
    let (_, place) = ui.allocate_space(vec2(ui.available_width(), sizes.row));
    let id = Id::unique(("content folder", &branch.path));
    let response = ui.interact(place, id, Sense::click());
    let lit = response.hovered() || response.has_focus();
    let (fill, text) = match (is_here, lit) {
        (true, _) => (colors.chosen_row, colors.on_chosen_row),
        (false, true) => (colors.raised, colors.text),
        (false, false) => (Color32::TRANSPARENT, colors.text),
    };
    ui.painter().rect_filled(place, CornerRadius::ZERO, fill);
    let start = place.left() + branch.depth as f32 * sizes.indent;
    let mut on_arrow = false;
    if let Some(open) = branch.open {
        let arrow = if open { icons::OPEN } else { icons::CLOSED };
        let at = pos2(start + sizes.indent / 2.0, place.center().y);
        icons::draw(ui.painter(), at, sizes.small_icon - 2.0, arrow, text);
        let pressed = response.interact_pointer_pos();
        on_arrow = response.clicked()
            && pressed.is_some_and(|at| at.x >= start && at.x < start + sizes.indent);
    }
    let icon = if branch.open == Some(true) {
        icons::OPEN_FOLDER
    } else {
        icons::FOLDER
    };
    let start = start + sizes.indent + sizes.between_high;
    let at = pos2(start + sizes.small_icon / 2.0, place.center().y);
    icons::draw(ui.painter(), at, sizes.small_icon, icon, text);
    let start = start + sizes.small_icon + sizes.between_wide;
    let font = TextStyle::Body.resolve(ui.style());
    let name = laid_out(
        ui,
        &branch.name,
        font,
        text,
        place.right() - start,
        1,
        Align::Min,
    );
    let top = place.center().y - name.size().y / 2.0;
    ui.painter().galley(pos2(start, top), name, text);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &branch.name));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(Role::TreeItem);
        node.set_selected(is_here);
        node.set_level(branch.depth + 1);
        if let Some(open) = branch.open {
            node.set_expanded(open);
        }
    });
    (response, on_arrow)
}

fn laid_out(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    rows: usize,
    align: Align,
) -> Arc<Galley> {
    let mut job = LayoutJob::simple(text.to_string(), font, color, width.max(1.0));
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = rows == 1;
    job.halign = align;
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

fn show_tile(
    ui: &mut Ui,
    tile: &TileLook,
    place: Rect,
    what: Tile<'_>,
    is_chosen: bool,
    state: Option<State<'_>>,
    project: &OpenProject,
) -> Did {
    let (colors, sizes) = (&tile.look.colors, &tile.look.sizes);
    let path = path_of(what);
    let (name, icon, sort) = match what {
        Tile::Folder { name, .. } => (name, icons::FOLDER, None),
        Tile::File(file) => (
            file.name.as_str(),
            icons::of_file(file.sort),
            Some(file.sort),
        ),
    };
    let sense = match what {
        Tile::Folder { .. } => Sense::click(),
        Tile::File(_) => Sense::click_and_drag(),
    };
    let response = ui.interact(place, tile_id(path), sense);
    let lit = response.hovered() || response.has_focus();
    let (fill, text) = match (is_chosen, lit) {
        (true, _) => (colors.chosen_row, colors.on_chosen_row),
        (false, true) => (colors.raised, colors.text),
        (false, false) => (colors.panel, colors.text),
    };
    let round = tile.look.round();
    ui.painter().rect_filled(place, round, fill);
    let around = sizes.between_high;
    let picture = Rect::from_min_size(place.min + Vec2::splat(around), Vec2::splat(sizes.tile));
    ui.painter().rect_filled(picture, round, colors.field);
    let ready = match &state {
        Some(State::Ready(texture)) => Some(((*texture).id(), texture.resolution_vec2())),
        _ => None,
    };
    match ready {
        Some((texture, size)) => paint_picture(ui.painter(), picture, texture, size),
        None => {
            let sign = sizes.tile * 0.45;
            let up = if sort.is_some() {
                sizes.tile * 0.1
            } else {
                0.0
            };
            let at = picture.center() - vec2(0.0, up);
            icons::draw(ui.painter(), at, sign, icon, colors.quiet_text);
            if let Some(sort) = sort {
                let font = tile.small_font.clone();
                ui.painter()
                    .with_clip_rect(ui.clip_rect().intersect(picture))
                    .text(
                        picture.center_bottom() - vec2(0.0, around),
                        Align2::CENTER_BOTTOM,
                        sort.name(),
                        font,
                        colors.quiet_text,
                    );
            }
        }
    }
    let names = Rect::from_min_max(
        pos2(place.left() + around, picture.bottom() + around),
        pos2(place.right() - around, place.bottom()),
    );
    let galley = laid_out(
        ui,
        &shown_words(what, project),
        tile.name_font.clone(),
        text,
        names.width(),
        NAME_ROWS,
        Align::Center,
    );
    let clip = names.with_max_y(names.top() + tile.name_height);
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(clip));
    painter.galley(names.center_top(), galley, text);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    if response.clicked() {
        response.request_focus();
    } else if response.clicked_elsewhere() {
        response.surrender_focus();
    }
    let is_open = ui.input(|input| input.key_pressed(Key::Enter)) && response.has_focus();
    let did = if response.double_clicked() || is_open {
        Did::Opened(path.to_string())
    } else if response.clicked() {
        Did::Chose(path.to_string())
    } else {
        Did::Nothing
    };
    if let Tile::File(file) = what {
        response.dnd_set_drag_payload(Carried { file: file.clone() });
        if DragAndDrop::has_payload_of_type::<Carried>(ui.ctx()) {
            return did;
        }
        let why = match state {
            Some(State::Failed(reason)) => format!("\nNo picture: {reason}"),
            _ => String::new(),
        };
        response.on_hover_text(format!("{}: {}{why}", file.sort.name(), file.path));
    }
    did
}

fn shown_words(what: Tile<'_>, project: &OpenProject) -> String {
    match what {
        Tile::Folder { name, .. } => name.to_string(),
        Tile::File(file) if project.is_unsaved(&file.path) => format!("{} *", file.name),
        Tile::File(file) => file.name.clone(),
    }
}

fn paint_picture(painter: &Painter, place: Rect, texture: egui::TextureId, size: Vec2) {
    let share = place.size() / size;
    let fitting = Rect::from_center_size(place.center(), size * share.x.min(share.y));
    let mut picture = Mesh::with_texture(texture);
    picture.add_rect_with_uv(fitting, WHOLE_PICTURE, Color32::WHITE);
    painter.add(Shape::mesh(picture));
}
