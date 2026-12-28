use egui::{Align2, FontId, Painter, Stroke, vec2};
use tickora_level::{LevelView, Source, corners, lamp_box};
use tickora_project::{Object, ObjectId};

use crate::fields::Target;
use crate::icons;
use crate::look;
use crate::selection::Selection;
use crate::sight::Sight;

const MOST_ICONS: usize = 100;
const MOST_BOXES: usize = 200;
const ICON_SHARE: f32 = 0.7;
const DISC_SHARE: f32 = 0.95;
const AXES_ASIDE: f32 = 20.0;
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
            kind: mark.base.clone(),
            centre: mark.centre,
            side: mark.side,
        })
        .collect()
}

pub fn draw_icons(painter: &Painter, sight: &Sight, icons: &[Icon], selection: &Selection) {
    let look = look::of(painter.ctx());
    for icon in icons {
        let shown = selection.contains(&Target::Object(icon.id.clone()));
        let color = if shown {
            look.colors.outline
        } else {
            look.colors.icon
        };
        let scale = sight.place.width() / sight.lens.width as f32;
        let side = icon.side as f32 * scale;
        let centre = sight.from_pixel(icon.centre);
        painter.circle_filled(centre, side * DISC_SHARE / 2.0, look.colors.icon_back);
        let sign = icons::of_kind(&icon.kind);
        icons::draw(painter, centre, (side * ICON_SHARE).round(), sign, color);
    }
}

pub fn draw_axes(painter: &Painter, sight: &Sight) {
    let look = look::of(painter.ctx());
    let length = look.sizes.view_axes;
    let inset = length + AXES_ASIDE;
    let middle = sight.place.left_bottom() + vec2(inset, -inset);
    let [forward, right, up] = sight.lens.camera.rotation.axes();
    let colors = look.handle_colors();
    let mut axes: Vec<usize> = (0..3).collect();
    axes.sort_by(|one, other| forward[*other].total_cmp(&forward[*one]));
    for axis in axes {
        let way = vec2(right[axis] as f32, -up[axis] as f32);
        let end = middle + way * length;
        painter.line_segment([middle, end], Stroke::new(look.handles.line, colors[axis]));
        painter.text(
            middle + way * (length + AXES_LETTER_GAP),
            Align2::CENTER_CENTER,
            ["X", "Y", "Z"][axis],
            FontId::proportional(look.sizes.view_letter),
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
    let look = look::of(painter.ctx());
    let stroke = Stroke::new(look.sizes.view_line, look.colors.outline);
    let boxes = objects.flat_map(|object| {
        let lamp_box = lamp_box(object, source.kinds).map(|it| it.corners());
        corners(object, source).into_iter().chain(lamp_box)
    });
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
