use std::collections::{BTreeMap, BTreeSet};

use egui::{Align2, Painter, Pos2, Shape, Stroke, TextStyle, vec2};
use tickora_level::{Source, corners};
use tickora_project::{Hundredths, Object, ObjectId};
use tickora_render::math::Vec3;
use tickora_script::wiring::{Link, Owner, Wiring};

use crate::fields::{Target, title};
use crate::look;
use crate::open::OpenProject;
use crate::selection::Selection;
use crate::sight::Sight;

const MOST: usize = 100;
const DASH: f32 = 8.0;
const GAP: f32 = 5.0;
const HEAD_LONG: f32 = 12.0;
const HEAD_WIDE: f32 = 5.0;

#[derive(Default)]
pub(crate) struct Links {
    at: Option<u64>,
    links: BTreeSet<Link>,
}

fn middle(object: &Object, source: Source) -> Vec3 {
    let Some(corners) = corners(object, source) else {
        return object.at.map(Hundredths::to_f64);
    };
    let count = corners.len() as f64;
    [0, 1, 2].map(|axis| corners.iter().map(|corner| corner[axis]).sum::<f64>() / count)
}

fn draw(painter: &Painter, [from, to]: [Pos2; 2], words: &str) {
    let look = look::of(painter.ctx());
    let color = look.colors.outline;
    let way = to - from;
    let step = way.normalized();
    let across = vec2(-step.y, step.x);
    let stroke = Stroke::new(look.sizes.view_line, color);
    painter.extend(Shape::dashed_line(&[from, to], stroke, DASH, GAP));
    let back = to - step * HEAD_LONG;
    let head = vec![to, back + across * HEAD_WIDE, back - across * HEAD_WIDE];
    painter.add(Shape::convex_polygon(head, color, Stroke::NONE));
    let font = TextStyle::Small.resolve(&painter.ctx().global_style());
    let at = from + way * 0.6;
    let text = painter.layout_no_wrap(words.to_string(), font, look.colors.bright_text);
    let place = Align2::CENTER_CENTER.anchor_size(at, text.size());
    painter.rect_filled(place.expand(3.0), look.round(), look.colors.icon_back);
    painter.galley(place.min, text, look.colors.bright_text);
}

impl Links {
    pub fn draw(
        &mut self,
        painter: &Painter,
        sight: &Sight,
        project: &OpenProject,
        source: Source,
        selection: &Selection,
    ) {
        if self.at != Some(project.revision()) {
            let wiring = Wiring::of(project.project(), project.file());
            self.links = wiring.map(|wiring| wiring.links()).unwrap_or_default();
            self.at = Some(project.revision());
        }
        let is_chosen = |id: &ObjectId| selection.contains(&Target::Object(id.clone()));
        let mut lines: BTreeMap<(&ObjectId, &ObjectId), BTreeSet<String>> = BTreeMap::new();
        for link in &self.links {
            if let Owner::Object(from) = &link.from
                && *from != link.to
                && (is_chosen(from) || is_chosen(&link.to))
            {
                let does = lines.entry((from, &link.to)).or_default();
                does.insert(title(&link.action));
            }
        }
        for ((from, to), does) in lines.into_iter().take(MOST) {
            let ends = [from, to].map(|id| source.level.object(id));
            let [Some(from), Some(to)] = ends else {
                continue;
            };
            if let Some(line) = sight.line(middle(from, source), middle(to, source)) {
                let words: Vec<String> = does.into_iter().collect();
                draw(painter, line, &words.join(", "));
            }
        }
    }
}
