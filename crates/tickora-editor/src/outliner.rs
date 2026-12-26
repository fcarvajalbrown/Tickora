use std::collections::{BTreeMap, BTreeSet};

use egui::{
    Align2, Context, Margin, Pos2, Rect, Response, Role, ScrollArea, Sense, TextEdit, TextStyle,
    TextWrapMode, Ui, WidgetInfo, WidgetText, vec2,
};
use tickora_project::{Kinds, Level, Object, ObjectId};

use crate::fields::{Target, folder_parts, shown_name, title};
use crate::icons;
use crate::look;
use crate::open::OpenProject;
use crate::selection::Selection;

const TYPE_SHARE: f32 = 0.36;
const MANY_ALIKE: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    World {
        name: String,
    },
    Folder {
        depth: usize,
        name: String,
        path: String,
        open: bool,
    },
    Alike {
        depth: usize,
        name: String,
        path: String,
        kind: String,
        icon: &'static str,
        ids: Vec<ObjectId>,
        open: bool,
    },
    Object {
        depth: usize,
        name: String,
        id: ObjectId,
        kind: String,
        icon: &'static str,
        known: bool,
    },
}

pub(crate) enum Wish {
    GoTo,
    Menu(Pos2, Option<ObjectId>),
    Eye { ids: Vec<ObjectId>, hide: bool },
}

#[derive(Default)]
struct Branch<'a> {
    folders: BTreeMap<(String, &'a str), Branch<'a>>,
    objects: Vec<(String, &'a Object)>,
}

#[derive(Default)]
pub struct Outliner {
    search: String,
    closed: BTreeSet<String>,
    spread: BTreeSet<String>,
    rows: Vec<Row>,
    made_for: Option<(u64, String)>,
    shown: Option<Target>,
    wish: Option<Wish>,
}

impl<'a> Branch<'a> {
    fn rows(
        self,
        above: &str,
        depth: usize,
        kinds: &Kinds,
        folded: Option<Folded>,
        rows: &mut Vec<Row>,
    ) {
        for ((_, name), branch) in self.folders {
            let path = if above.is_empty() {
                name.to_string()
            } else {
                format!("{above}/{name}")
            };
            let open = folded.is_none_or(|folded| !folded.closed.contains(&path));
            rows.push(Row::Folder {
                depth,
                name: name.to_string(),
                path: path.clone(),
                open,
            });
            if open {
                branch.rows(&path, depth + 1, kinds, folded, rows);
            }
        }
        let mut objects = self.objects;
        objects.sort_by(|(a, one), (b, other)| a.cmp(b).then_with(|| one.id().cmp(other.id())));
        let row = |object: &Object, depth: usize| Row::Object {
            depth,
            name: shown_name(object).to_string(),
            id: object.id().clone(),
            kind: title(object.kind()),
            icon: icons::of_kind(object.base_kind(kinds)),
            known: kinds.get(object.kind()).is_some(),
        };
        let is_alike = |(one, first): &(String, &Object), (other, second): &(String, &Object)| {
            one == other && first.kind() == second.kind()
        };
        for alike in objects.chunk_by(is_alike) {
            let (_, first) = alike[0];
            let Some(folded) = folded.filter(|_| alike.len() >= MANY_ALIKE) else {
                rows.extend(alike.iter().map(|(_, object)| row(object, depth)));
                continue;
            };
            let path = path_of_alike(first);
            let open = folded.spread.contains(&path);
            rows.push(Row::Alike {
                depth,
                name: format!("{} ({})", shown_name(first), alike.len()),
                path,
                kind: title(first.kind()),
                icon: icons::of_kind(first.base_kind(kinds)),
                ids: alike.iter().map(|(_, it)| it.id().clone()).collect(),
                open,
            });
            if open {
                rows.extend(alike.iter().map(|(_, object)| row(object, depth + 1)));
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct Folded<'a> {
    pub closed: &'a BTreeSet<String>,
    pub spread: &'a BTreeSet<String>,
}

fn path_of_alike(object: &Object) -> String {
    let folder: Vec<&str> = folder_parts(&object.folder).collect();
    let name = shown_name(object).to_lowercase();
    format!("{}/{name}/{}", folder.join("/"), object.kind())
}

pub fn rows(level: &Level, kinds: &Kinds, search: &str, folded: Folded) -> Vec<Row> {
    let wanted: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    let mut root = Branch::default();
    for object in level.objects() {
        let name = shown_name(object).to_lowercase();
        let kind = title(object.kind()).to_lowercase();
        let id = object.id().as_str();
        let found = |word: &String| {
            name.contains(word) || kind.contains(word) || id.contains(word.as_str())
        };
        if !wanted.iter().all(found) {
            continue;
        }
        let branch = folder_parts(&object.folder).fold(&mut root, |branch, part| {
            branch
                .folders
                .entry((part.to_lowercase(), part))
                .or_default()
        });
        branch.objects.push((name, object));
    }
    let mut rows = vec![Row::World {
        name: level.name.clone(),
    }];
    root.rows("", 1, kinds, wanted.is_empty().then_some(folded), &mut rows);
    rows
}

impl Outliner {
    pub(crate) fn forget_level(&mut self) {
        *self = Outliner::default();
    }

    pub(crate) fn take_wish(&mut self) -> Option<Wish> {
        self.wish.take()
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, project: &OpenProject, selection: &mut Selection) {
        let Some(level) = project.level() else {
            return;
        };
        let look = look::of(ui.ctx());
        let search = ui.add(
            TextEdit::singleline(&mut self.search)
                .hint_text("Search")
                .prefix(
                    icons::text(icons::SEARCH, look.sizes.small_icon).color(look.colors.quiet_text),
                )
                .margin(Margin::symmetric(6, 3))
                .desired_width(f32::INFINITY),
        );
        call(ui.ctx(), &search, "Search the Outliner");
        let main = selection.main().cloned();
        let look_for = main.clone().filter(|_| main != self.shown);
        self.shown = main;
        if let Some(Target::Object(id)) = &look_for
            && let Some(object) = level.object(id)
        {
            self.open_folders(&object.folder);
            let path = path_of_alike(object);
            let is_folded =
                |row: &Row| matches!(row, Row::Alike { path: it, open: false, .. } if *it == path);
            if self.rows.iter().any(is_folded) || self.made_for.is_none() {
                self.spread.insert(path);
                self.made_for = None;
            }
        }
        let wanted = (project.revision(), self.search.clone());
        if self.made_for.as_ref() != Some(&wanted) {
            let folded = Folded {
                closed: &self.closed,
                spread: &self.spread,
            };
            self.rows = rows(level, project.project().kinds(), &self.search, folded);
            self.made_for = Some(wanted);
        }
        header(ui);
        let row_height = look.sizes.row;
        let all = level.objects().len();
        let chosen = selection.objects(level).count();
        let look_for = look_for.and_then(|target| {
            let mut rows = self.rows.iter();
            rows.position(|row| row.target().as_ref() == Some(&target))
        });
        let footer = ui.text_style_height(&TextStyle::Body) + ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut toggled = None;
        let mut spread = None;
        let mut wish = None;
        ScrollArea::vertical()
            .auto_shrink(false)
            .max_height((ui.available_height() - footer).max(0.0))
            .show_rows(ui, row_height, self.rows.len(), |ui, seen| {
                if let Some(row) = look_for {
                    let below = (row as f32 - seen.start as f32) * row_height;
                    let top = ui.max_rect().left_top() + vec2(0.0, below);
                    let size = vec2(1.0, row_height);
                    ui.scroll_to_rect(Rect::from_min_size(top, size), None);
                }
                for row in &self.rows[seen] {
                    let target = row.target();
                    let is_selected = target
                        .as_ref()
                        .is_some_and(|target| selection.contains(target));
                    let ids = row.ids(level);
                    let hidden = !ids.is_empty() && ids.iter().all(|id| project.is_hidden(id));
                    let (response, eye) = show_row(ui, row, is_selected, hidden);
                    if eye && !ids.is_empty() {
                        wish = Some(Wish::Eye { ids, hide: !hidden });
                    }
                    if response.double_clicked() && row.target().is_some() {
                        wish = Some(Wish::GoTo);
                    }
                    if response.secondary_clicked() {
                        let on = match (row, &target) {
                            (Row::Object { id, .. }, Some(target)) => {
                                if !is_selected {
                                    *selection = Selection::only(Some(target.clone()));
                                }
                                Some(id.clone())
                            }
                            _ => None,
                        };
                        let at = response.interact_pointer_pos();
                        wish = at.map(|at| Wish::Menu(at, on));
                    }
                    if response.clicked() {
                        match (row, target) {
                            (Row::Folder { path, .. }, _) => toggled = Some(path.clone()),
                            (Row::Alike { path, open, .. }, _) => {
                                spread = Some((path.clone(), !*open));
                            }
                            (_, Some(target)) => self.pick(ui, target, selection),
                            (_, None) => {}
                        }
                    }
                }
            });
        self.wish = wish;
        if let Some(path) = toggled {
            if !self.closed.remove(&path) {
                self.closed.insert(path);
            }
            self.made_for = None;
            ui.ctx().request_repaint();
        }
        if let Some((path, open)) = spread {
            if open {
                self.spread.insert(path);
            } else {
                self.spread.remove(&path);
            }
            self.made_for = None;
            ui.ctx().request_repaint();
        }
        let found = self
            .rows
            .iter()
            .filter(|row| matches!(row, Row::Object { .. }))
            .count();
        let count = if self.search.trim().is_empty() {
            format!("{all} objects")
        } else {
            format!("{found} of {all} objects")
        };
        let count = if chosen > 0 {
            format!("{count} ({chosen} selected)")
        } else {
            count
        };
        ui.add_space(4.0);
        ui.weak(count);
    }

    fn open_folders(&mut self, folder: &str) {
        let mut path = String::new();
        for part in folder_parts(folder) {
            if !path.is_empty() {
                path.push('/');
            }
            path.push_str(part);
            if self.closed.remove(&path) {
                self.made_for = None;
            }
        }
    }

    fn pick(&self, ui: &Ui, target: Target, selection: &mut Selection) {
        let modifiers = ui.input(|input| input.modifiers);
        let place = |wanted: Option<&Target>| {
            let mut rows = self.rows.iter();
            rows.position(|row| wanted.is_some() && row.target().as_ref() == wanted)
        };
        let ends = (place(selection.main()), place(Some(&target)));
        match ends {
            _ if modifiers.command => selection.toggle(target),
            (Some(from), Some(to)) if modifiers.shift => {
                let between = &self.rows[from.min(to)..=from.max(to)];
                for target in between.iter().filter_map(Row::target) {
                    if target != Target::World {
                        selection.add(target);
                    }
                }
                selection.add(target);
            }
            _ => *selection = Selection::only(Some(target)),
        }
    }
}

impl Row {
    fn target(&self) -> Option<Target> {
        match self {
            Row::World { .. } => Some(Target::World),
            Row::Folder { .. } | Row::Alike { .. } => None,
            Row::Object { id, .. } => Some(Target::Object(id.clone())),
        }
    }

    fn ids(&self, level: &Level) -> Vec<ObjectId> {
        match self {
            Row::World { .. } => Vec::new(),
            Row::Alike { ids, .. } => ids.clone(),
            Row::Object { id, .. } => vec![id.clone()],
            Row::Folder { path, .. } => {
                let wanted: Vec<&str> = folder_parts(path).collect();
                let inside = |object: &&Object| {
                    let mut parts = folder_parts(&object.folder);
                    wanted.iter().all(|part| parts.next() == Some(*part))
                };
                let objects = level.objects().filter(inside);
                objects.map(|object| object.id().clone()).collect()
            }
        }
    }
}

fn header(ui: &mut Ui) {
    let look = look::of(ui.ctx());
    let size = vec2(ui.available_width(), look.sizes.row);
    let (place, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(place, egui::CornerRadius::ZERO, look.colors.heading);
    let (name, kind) = columns(place);
    write(
        ui,
        name.shrink2(vec2(look.sizes.between_wide, 0.0)),
        "Name",
        look.colors.text,
    );
    write(ui, kind, "Type", look.colors.text);
}

fn columns(place: Rect) -> (Rect, Rect) {
    place.split_left_right_at_fraction(1.0 - TYPE_SHARE)
}

fn write(ui: &Ui, place: Rect, text: &str, color: egui::Color32) {
    let text = WidgetText::from(text).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        place.width().max(0.0),
        TextStyle::Body,
    );
    let at = Align2::LEFT_CENTER.align_size_within_rect(text.size(), place);
    ui.painter().galley(at.min, text, color);
}

fn show_row(ui: &mut Ui, row: &Row, selected: bool, hidden: bool) -> (Response, bool) {
    let look = look::of(ui.ctx());
    let (colors, sizes) = (&look.colors, &look.sizes);
    let size = vec2(ui.available_width(), sizes.row);
    let (_, place) = ui.allocate_space(size);
    let response = ui.interact(
        place,
        egui::Id::unique(("outliner", row_key(row))),
        Sense::click(),
    );
    let (depth, name, kind, open, icon) = match row {
        Row::World { name } => (0, name, "World", None, icons::WORLD),
        Row::Folder {
            depth, name, open, ..
        } => {
            let icon = if *open {
                icons::OPEN_FOLDER
            } else {
                icons::FOLDER
            };
            (*depth, name, "Folder", Some(*open), icon)
        }
        Row::Alike {
            depth,
            name,
            kind,
            icon,
            open,
            ..
        } => (*depth, name, kind.as_str(), Some(*open), *icon),
        Row::Object {
            depth,
            name,
            kind,
            icon,
            ..
        } => (*depth, name, kind.as_str(), None, *icon),
    };
    let square = egui::CornerRadius::ZERO;
    if selected {
        ui.painter().rect_filled(place, square, colors.chosen_row);
    } else if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(place, square, colors.raised);
    }
    let (left, right) = columns(place);
    let (right, eye_place) = right.split_left_right_at_x(right.right() - sizes.row);
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(left));
    let indent = left.left() + sizes.between_wide + depth as f32 * sizes.indent;
    if let Some(open) = open {
        let arrow = if open { icons::OPEN } else { icons::CLOSED };
        icons::draw(
            &painter,
            egui::pos2(indent + sizes.indent / 2.0, place.center().y),
            sizes.small_icon - 2.0,
            arrow,
            colors.text,
        );
    }
    let bright = if selected {
        colors.on_chosen_row
    } else {
        colors.text
    };
    let unknown = matches!(row, Row::Object { known: false, .. });
    let quiet = match (selected, unknown) {
        (true, _) => colors.on_chosen_row,
        (false, true) => ui.visuals().warn_fg_color,
        (false, false) if response.hovered() || response.has_focus() => colors.text,
        (false, false) => colors.quiet_text,
    };
    let start = indent + sizes.indent + sizes.between_high;
    icons::draw(
        &painter,
        egui::pos2(start + sizes.small_icon / 2.0, place.center().y),
        sizes.small_icon,
        icon,
        quiet,
    );
    let start = start + sizes.small_icon + sizes.between_wide;
    let end = left.right() - sizes.between_wide;
    write(ui, left.with_min_x(start).with_max_x(end), name, bright);
    write(ui, right, kind, quiet);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(Role::TreeItem);
        node.set_selected(selected);
        node.set_level(depth + 1);
        if let Some(open) = open {
            node.set_expanded(open);
        }
    });
    let eye =
        !matches!(row, Row::World { .. }) && show_eye(ui, eye_place, row, name, hidden, quiet);
    let response = match row {
        Row::Object { id, .. } => response.on_hover_text(id.as_str()),
        Row::Alike { ids, .. } => {
            let about = format!("{} of the same name. Click to see each", ids.len());
            response.on_hover_text(about)
        }
        _ => response,
    };
    (response, eye)
}

fn show_eye(
    ui: &Ui,
    place: Rect,
    row: &Row,
    name: &str,
    hidden: bool,
    color: egui::Color32,
) -> bool {
    let look = look::of(ui.ctx());
    let id = egui::Id::unique(("eye", row_key(row)));
    let eye = ui.interact(place, id, Sense::click());
    let (sign, does, back) = if hidden {
        (icons::HIDDEN, "Show", "")
    } else {
        let back = ". Undo does not bring it back, this eye does";
        (icons::SEEN, "Hide", back)
    };
    let color = if eye.hovered() || eye.has_focus() {
        look.colors.bright_text
    } else {
        color
    };
    let size = look.sizes.small_icon;
    icons::draw(ui.painter(), place.center(), size, sign, color);
    let label = format!("{does} {name}");
    eye.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
    let about = format!("{does} it in the editor; the game always has it{back}");
    eye.on_hover_text(about).clicked()
}

fn row_key(row: &Row) -> (u8, &str) {
    match row {
        Row::World { .. } => (0, ""),
        Row::Folder { path, .. } => (1, path),
        Row::Object { id, .. } => (2, id.as_str()),
        Row::Alike { path, .. } => (3, path),
    }
}

fn call(context: &Context, response: &Response, label: &str) {
    context.accesskit_node_builder(response.id, |node| node.set_label(label));
}

#[cfg(test)]
mod tests {
    use tickora_project::Hundredths;

    use super::*;

    fn level() -> Level {
        let mut level = Level::new("Room");
        for (id, kind, name, folder) in [
            ("mesh-bbbb", "mesh", "Floor", "Room"),
            ("mesh-aaaa", "mesh", "Floor", "Room"),
            ("start-aaaa", "start", "", ""),
            (
                "point_light-aaaa",
                "point_light",
                "bulb",
                "Lights//Upstairs/",
            ),
            ("point_light-bbbb", "point_light", "Alarm", "Lights"),
            ("ghost-aaaa", "ghost", "Listener", ""),
        ] {
            let at = [Hundredths::ZERO; 3];
            let mut object = Object::new(ObjectId::new(id).unwrap(), kind, at);
            object.name = name.to_string();
            object.folder = folder.to_string();
            let nothing_needed = Kinds::engine();
            if kind == "mesh" {
                let file = tickora_project::Value::Text("a.glb".to_string());
                object.set(&nothing_needed, "mesh", file).unwrap();
            }
            level.insert(&nothing_needed, object).unwrap();
        }
        level
    }

    fn told(search: &str, closed: &[&str]) -> Vec<String> {
        told_of(&level(), search, closed, &[])
    }

    fn told_of(level: &Level, search: &str, closed: &[&str], spread: &[&str]) -> Vec<String> {
        let [closed, spread] =
            [closed, spread].map(|paths| paths.iter().map(ToString::to_string).collect());
        let folded = Folded {
            closed: &closed,
            spread: &spread,
        };
        rows(level, &Kinds::engine(), search, folded)
            .iter()
            .map(|row| match row {
                Row::World { name } => name.clone(),
                Row::Folder { depth, name, .. } => format!("{depth} {name}/"),
                Row::Alike { depth, name, .. } => format!("{depth} {name}+"),
                Row::Object { depth, id, .. } => format!("{depth} {id}"),
            })
            .collect()
    }

    #[test]
    fn folders_come_first_and_names_are_in_order() {
        assert_eq!(
            told("", &[]),
            [
                "Room",
                "1 Lights/",
                "2 Upstairs/",
                "3 point_light-aaaa",
                "2 point_light-bbbb",
                "1 Room/",
                "2 mesh-aaaa",
                "2 mesh-bbbb",
                "1 ghost-aaaa",
                "1 start-aaaa",
            ]
        );
    }

    #[test]
    fn a_closed_folder_hides_what_is_in_it_until_something_is_searched() {
        let closed = ["Lights", "Room"];
        assert_eq!(
            told("", &closed),
            [
                "Room",
                "1 Lights/",
                "1 Room/",
                "1 ghost-aaaa",
                "1 start-aaaa"
            ]
        );
        let bulb = ["Room", "1 Lights/", "2 Upstairs/", "3 point_light-aaaa"];
        assert_eq!(told("BULB", &closed), bulb);
        assert_eq!(told("point light bul", &closed), bulb);
        assert_eq!(told("start-a", &[]), ["Room", "1 start-aaaa"]);
        assert_eq!(told("nothing", &[]), ["Room"]);
    }

    #[test]
    fn many_of_one_name_are_one_row_until_it_is_opened_or_something_is_searched() {
        let mut level = Level::new("Room");
        let kinds = Kinds::engine();
        for at in 0..MANY_ALIKE {
            let id = ObjectId::new(&format!("point_light-aaa{at}")).unwrap();
            let mut object = Object::new(id, "point_light", [Hundredths::ZERO; 3]);
            object.name = "Wall".to_string();
            object.folder = "Room".to_string();
            level.insert(&kinds, object).unwrap();
        }
        let one = ["Room", "1 Room/", "2 Wall (5)+"];
        assert_eq!(told_of(&level, "", &[], &[]), one);
        let opened = told_of(&level, "", &[], &["Room/wall/point_light"]);
        assert_eq!(opened.len(), one.len() + MANY_ALIKE);
        assert_eq!(opened[3], "3 point_light-aaa0");
        assert_eq!(told_of(&level, "wall", &[], &[]).len(), 2 + MANY_ALIKE);
    }

    #[test]
    fn a_kind_that_is_not_known_is_marked() {
        let none = BTreeSet::new();
        let folded = Folded {
            closed: &none,
            spread: &none,
        };
        let rows = rows(&level(), &Kinds::engine(), "", folded);
        let unknown = rows
            .iter()
            .filter(|row| matches!(row, Row::Object { known: false, .. }));
        assert_eq!(unknown.count(), 1);
    }
}
