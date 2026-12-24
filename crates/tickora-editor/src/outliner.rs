use std::collections::{BTreeMap, BTreeSet};

use egui::{
    Align2, Context, Margin, Rect, Response, Role, ScrollArea, Sense, TextEdit, TextStyle,
    TextWrapMode, Ui, WidgetInfo, WidgetText, vec2,
};
use tickora_project::{Kinds, Level, Object, ObjectId};

use crate::fields::{Target, folder_parts, shown_name, title};
use crate::look;
use crate::open::OpenProject;

const TYPE_SHARE: f32 = 0.36;
const ARROW_SPACE: f32 = 16.0;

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
    Object {
        depth: usize,
        name: String,
        id: ObjectId,
        kind: String,
        known: bool,
    },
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
    rows: Vec<Row>,
    made_for: Option<(u64, String)>,
}

impl<'a> Branch<'a> {
    fn rows(
        self,
        above: &str,
        depth: usize,
        kinds: &Kinds,
        closed: Option<&BTreeSet<String>>,
        rows: &mut Vec<Row>,
    ) {
        for ((_, name), branch) in self.folders {
            let path = if above.is_empty() {
                name.to_string()
            } else {
                format!("{above}/{name}")
            };
            let open = closed.is_none_or(|closed| !closed.contains(&path));
            rows.push(Row::Folder {
                depth,
                name: name.to_string(),
                path: path.clone(),
                open,
            });
            if open {
                branch.rows(&path, depth + 1, kinds, closed, rows);
            }
        }
        let mut objects = self.objects;
        objects.sort_by(|(a, one), (b, other)| a.cmp(b).then_with(|| one.id().cmp(other.id())));
        rows.extend(objects.into_iter().map(|(_, object)| Row::Object {
            depth,
            name: shown_name(object).to_string(),
            id: object.id().clone(),
            kind: title(object.kind()),
            known: kinds.get(object.kind()).is_some(),
        }));
    }
}

pub fn rows(level: &Level, kinds: &Kinds, search: &str, closed: &BTreeSet<String>) -> Vec<Row> {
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
    root.rows("", 1, kinds, wanted.is_empty().then_some(closed), &mut rows);
    rows
}

impl Outliner {
    pub(crate) fn forget_level(&mut self) {
        *self = Outliner::default();
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        project: &OpenProject,
        selected: &mut Option<Target>,
    ) {
        let Some(level) = project.level() else {
            return;
        };
        let search = ui.add(
            TextEdit::singleline(&mut self.search)
                .hint_text("Search")
                .margin(Margin::symmetric(6, 3))
                .desired_width(f32::INFINITY),
        );
        call(ui.ctx(), &search, "Search the Outliner");
        let wanted = (project.revision(), self.search.clone());
        if self.made_for.as_ref() != Some(&wanted) {
            self.rows = rows(level, project.project().kinds(), &self.search, &self.closed);
            self.made_for = Some(wanted);
        }
        header(ui);
        let all = level.objects().len();
        let chosen = match selected {
            Some(Target::Object(id)) => level.object(id).is_some(),
            _ => false,
        };
        let footer = ui.text_style_height(&TextStyle::Body) + ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut toggled = None;
        ScrollArea::vertical()
            .auto_shrink(false)
            .max_height((ui.available_height() - footer).max(0.0))
            .show_rows(ui, look::ROW_HEIGHT, self.rows.len(), |ui, seen| {
                for row in &self.rows[seen] {
                    let target = row.target();
                    let is_selected = target.is_some() && target == *selected;
                    let response = show_row(ui, row, is_selected);
                    if response.clicked() {
                        match (row, target) {
                            (Row::Folder { path, .. }, _) => toggled = Some(path.clone()),
                            (_, target) => *selected = target,
                        }
                    }
                }
            });
        if let Some(path) = toggled {
            if !self.closed.remove(&path) {
                self.closed.insert(path);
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
        let count = if chosen {
            format!("{count} (1 selected)")
        } else {
            count
        };
        ui.add_space(4.0);
        ui.weak(count);
    }
}

impl Row {
    fn target(&self) -> Option<Target> {
        match self {
            Row::World { .. } => Some(Target::World),
            Row::Folder { .. } => None,
            Row::Object { id, .. } => Some(Target::Object(id.clone())),
        }
    }
}

fn header(ui: &mut Ui) {
    let size = vec2(ui.available_width(), look::ROW_HEIGHT);
    let (place, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(place, egui::CornerRadius::ZERO, look::RAISED);
    let (name, kind) = columns(place);
    write(ui, name.shrink2(vec2(6.0, 0.0)), "Name", look::TEXT);
    write(ui, kind, "Type", look::TEXT);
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

fn show_row(ui: &mut Ui, row: &Row, selected: bool) -> Response {
    let size = vec2(ui.available_width(), look::ROW_HEIGHT);
    let (_, place) = ui.allocate_space(size);
    let response = ui.interact(
        place,
        egui::Id::unique(("outliner", row_key(row))),
        Sense::click(),
    );
    let (depth, name, kind, open) = match row {
        Row::World { name } => (0, name, "World", None),
        Row::Folder {
            depth, name, open, ..
        } => (*depth, name, "Folder", Some(*open)),
        Row::Object {
            depth, name, kind, ..
        } => (*depth, name, kind.as_str(), None),
    };
    let square = egui::CornerRadius::ZERO;
    if selected {
        ui.painter().rect_filled(place, square, look::ACCENT);
    } else if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(place, square, look::RAISED);
    }
    let (left, right) = columns(place);
    let indent = left.left() + 6.0 + depth as f32 * look::INDENT;
    if let Some(open) = open {
        look::arrow(ui, egui::pos2(indent + 4.0, place.center().y), open);
    }
    let bright = if selected {
        look::BRIGHT_TEXT
    } else {
        look::TEXT
    };
    let unknown = matches!(row, Row::Object { known: false, .. });
    let quiet = match (selected, unknown) {
        (true, _) => look::BRIGHT_TEXT,
        (false, true) => ui.visuals().warn_fg_color,
        (false, false) => look::QUIET_TEXT,
    };
    let start = if open.is_some() {
        indent + ARROW_SPACE
    } else {
        indent
    };
    write(ui, left.with_min_x(start), name, bright);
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
    match row {
        Row::Object { id, .. } => response.on_hover_text(id.as_str()),
        _ => response,
    }
}

fn row_key(row: &Row) -> (u8, &str) {
    match row {
        Row::World { .. } => (0, ""),
        Row::Folder { path, .. } => (1, path),
        Row::Object { id, .. } => (2, id.as_str()),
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
            ("creature-aaaa", "creature", "Listener", ""),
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
        let closed = closed.iter().map(ToString::to_string).collect();
        rows(&level(), &Kinds::engine(), search, &closed)
            .iter()
            .map(|row| match row {
                Row::World { name } => name.clone(),
                Row::Folder { depth, name, .. } => format!("{depth} {name}/"),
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
                "1 creature-aaaa",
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
                "1 creature-aaaa",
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
    fn a_kind_that_is_not_known_is_marked() {
        let rows = rows(&level(), &Kinds::engine(), "", &BTreeSet::new());
        let unknown = rows
            .iter()
            .filter(|row| matches!(row, Row::Object { known: false, .. }));
        assert_eq!(unknown.count(), 1);
    }
}
