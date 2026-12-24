use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, vec2};
use tickora_level::{LevelView, Source, corners};
use tickora_project::{Object, ObjectId};

use crate::fields::Target;
use crate::look;
use crate::selection::Selection;
use crate::sight::Sight;

const MOST_ICONS: usize = 100;
const MOST_BOXES: usize = 200;
const ICON_SHARE: f32 = 0.6;
const RAYS: usize = 8;
const AXES_INSET: f32 = 44.0;
const AXES_LENGTH: f32 = 24.0;
const AXES_LETTER: f32 = 11.0;
const AXES_LETTER_GAP: f32 = 8.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Icon {
    pub id: ObjectId,
    kind: String,
    centre: [f64; 2],
    side: f64,
}

pub fn icons(level: &LevelView) -> Vec<Icon> {
    level
        .nearest_unhidden_marks(MOST_ICONS)
        .into_iter()
        .rev()
        .map(|mark| Icon {
            id: mark.id.clone(),
            kind: mark.kind.clone(),
            centre: mark.centre,
            side: mark.side,
        })
        .collect()
}

pub fn draw_icons(painter: &Painter, sight: &Sight, icons: &[Icon], selection: &Selection) {
    for icon in icons {
        let shown = selection.contains(&Target::Object(icon.id.clone()));
        let color = if shown { look::CHOSEN } else { look::ICON };
        let scale = sight.place.width() / sight.lens.width as f32;
        let radius = icon.side as f32 * scale * ICON_SHARE / 2.0;
        let centre = sight.from_pixel(icon.centre);
        painter.circle_filled(centre, radius * 1.35, look::HANDLE_EDGE);
        draw_icon(painter, &icon.kind, centre, radius, color);
    }
}

fn draw_icon(painter: &Painter, kind: &str, centre: Pos2, radius: f32, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let at = |x: f32, y: f32| centre + vec2(x, y) * radius;
    let shape = |points: Vec<Pos2>| {
        painter.add(Shape::closed_line(points, stroke));
    };
    match kind {
        "point_light" => {
            painter.circle_stroke(centre, radius * 0.42, stroke);
            for ray in 0..RAYS {
                let turn = ray as f32 / RAYS as f32 * std::f32::consts::TAU;
                let way = Vec2::angled(turn) * radius;
                painter.line_segment([centre + way * 0.65, centre + way], stroke);
            }
        }
        "spot_light" => {
            shape(vec![
                at(-0.3, -0.8),
                at(0.3, -0.8),
                at(0.8, 0.3),
                at(-0.8, 0.3),
            ]);
            for x in [-0.6, 0.0, 0.6] {
                painter.line_segment([at(x, 0.55), at(x * 1.3, 0.95)], stroke);
            }
        }
        "area" => {
            shape(vec![
                at(-0.8, -0.3),
                at(0.3, -0.3),
                at(0.3, 0.8),
                at(-0.8, 0.8),
            ]);
            painter.line(vec![at(-0.8, -0.3), at(-0.3, -0.8), at(0.8, -0.8)], stroke);
            painter.line(vec![at(0.8, -0.8), at(0.8, 0.3), at(0.3, 0.8)], stroke);
            painter.line_segment([at(0.3, -0.3), at(0.8, -0.8)], stroke);
        }
        "start" => {
            painter.line_segment([at(-0.5, -0.9), at(-0.5, 0.9)], stroke);
            shape(vec![at(-0.5, -0.9), at(0.8, -0.45), at(-0.5, 0.0)]);
        }
        "tiles" => {
            for [x, y] in [[-0.8, -0.8], [0.1, -0.8], [-0.8, 0.1], [0.1, 0.1]] {
                let tile = Rect::from_min_size(at(x, y), vec2(0.7, 0.7) * radius);
                painter.rect_stroke(tile, 0.0, stroke, StrokeKind::Middle);
            }
        }
        "prefab" => {
            for [x, y] in [[-0.8, -0.8], [-0.2, -0.2]] {
                let one = Rect::from_min_size(at(x, y), vec2(1.0, 1.0) * radius);
                painter.rect_stroke(one, 0.0, stroke, StrokeKind::Middle);
            }
        }
        _ => shape(vec![
            at(0.0, -0.9),
            at(0.9, 0.0),
            at(0.0, 0.9),
            at(-0.9, 0.0),
        ]),
    }
}

pub fn draw_axes(painter: &Painter, sight: &Sight) {
    let middle = sight.place.left_bottom() + vec2(AXES_INSET, -AXES_INSET);
    let [forward, right, up] = sight.lens.camera.rotation.axes();
    let colors = [look::FIRST_HANDLE, look::SECOND_HANDLE, look::THIRD_HANDLE];
    let mut axes: Vec<usize> = (0..3).collect();
    axes.sort_by(|one, other| forward[*other].total_cmp(&forward[*one]));
    for axis in axes {
        let way = vec2(right[axis] as f32, -up[axis] as f32);
        let end = middle + way * AXES_LENGTH;
        painter.line_segment([middle, end], Stroke::new(look::HANDLE_LINE, colors[axis]));
        painter.text(
            middle + way * (AXES_LENGTH + AXES_LETTER_GAP),
            Align2::CENTER_CENTER,
            ["X", "Y", "Z"][axis],
            FontId::proportional(AXES_LETTER),
            colors[axis],
        );
    }
}

pub fn draw_boxes<'a>(
    painter: &Painter,
    sight: &Sight,
    source: Source,
    objects: impl Iterator<Item = &'a Object>,
) {
    let stroke = Stroke::new(1.5, look::CHOSEN);
    let boxes = objects.filter_map(|object| corners(object, source));
    for corners in boxes.take(MOST_BOXES) {
        for (from, start) in corners.iter().enumerate() {
            for side in [1, 2, 4] {
                let ends = (from & side == 0).then(|| sight.line(*start, corners[from | side]));
                if let Some(ends) = ends.flatten() {
                    painter.line_segment(ends, stroke);
                }
            }
        }
    }
}
