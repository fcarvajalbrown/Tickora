use std::collections::{BTreeMap, BTreeSet};

use egui::{Align2, Painter, Pos2, Rect, Shape, Stroke, TextStyle, Vec2, pos2, vec2};
use tickora_level::{Source, corners};
use tickora_project::{Hundredths, Object, ObjectId};
use tickora_render::math::Vec3;
use tickora_script::wiring::{Link, Owner, Wiring};

use crate::fields::{Target, shown_name, title};
use crate::look;
use crate::open::OpenProject;
use crate::selection::Selection;
use crate::sight::Sight;

const MOST: usize = 100;
const DASH: f32 = 8.0;
const GAP: f32 = 5.0;
const HEAD_LONG: f32 = 12.0;
const HEAD_WIDE: f32 = 5.0;

const ALONG: [f32; 6] = [0.6, 0.7, 0.8, 0.5, 0.4, 0.3];
const AROUND: f32 = 3.0;
const MOST_BELOW: usize = 20;

pub(crate) struct Label {
    line: [Pos2; 2],
    does: String,
    whom: String,
}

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

fn on_the_line(size: Vec2, [from, to]: [Pos2; 2], taken: &[Rect]) -> Option<Rect> {
    let mut places = ALONG.iter().map(|share| {
        let place = Align2::CENTER_CENTER.anchor_size(from + (to - from) * *share, size);
        place.expand(AROUND)
    });
    places.find(|place| !taken.iter().any(|it| it.intersects(*place)))
}

fn below(size: Vec2, busy: Rect, taken: &[Rect], within: Rect) -> Rect {
    let size = size + Vec2::splat(2.0 * AROUND);
    let left = (busy.center().x - size.x / 2.0)
        .min(within.right() - size.x)
        .max(within.left());
    let step = size.y + AROUND;
    let lowest = within.bottom() - size.y;
    let first = (busy.bottom() + AROUND).min(lowest);
    let places = (0..MOST_BELOW).map(|at| first + at as f32 * step);
    let above = (0..MOST_BELOW).map(|at| busy.top().min(lowest) - (at + 1) as f32 * step);
    let mut tops = places.filter(|top| *top <= lowest).chain(above);
    let free = tops.find(|top| {
        let place = Rect::from_min_size(pos2(left, *top), size);
        *top >= within.top() && !taken.iter().any(|it| it.intersects(place))
    });
    Rect::from_min_size(pos2(left, free.unwrap_or(first)), size)
}

pub(crate) fn write(painter: &Painter, labels: &[Label], handle: Option<Rect>, within: Rect) {
    let look = look::of(painter.ctx());
    let font = TextStyle::Small.resolve(&painter.ctx().global_style());
    let color = look.colors.bright_text;
    let lay = |words: String| painter.layout_no_wrap(words, font.clone(), color);
    let mut taken: Vec<Rect> = handle.into_iter().collect();
    for label in labels {
        let short = lay(label.does.clone());
        let (text, place) = match on_the_line(short.size(), label.line, &taken) {
            Some(place) => (short, place),
            None => {
                let whole = lay(format!("{} {}", label.does, label.whom));
                let [from, to] = label.line;
                let busy = handle.unwrap_or(Rect::from_two_pos(from, to));
                let place = below(whole.size(), busy, &taken, within);
                (whole, place)
            }
        };
        painter.rect_filled(place, look.round(), look.colors.icon_back);
        painter.galley(place.min + Vec2::splat(AROUND), text, color);
        taken.push(place);
    }
}

fn draw(painter: &Painter, [from, to]: [Pos2; 2]) {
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
}

impl Links {
    pub fn draw(
        &mut self,
        painter: &Painter,
        sight: &Sight,
        project: &OpenProject,
        source: Source,
        selection: &Selection,
    ) -> Vec<Label> {
        let mut labels = Vec::new();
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
                draw(painter, line);
                labels.push(Label {
                    line,
                    does: words.join(", "),
                    whom: shown_name(to).to_string(),
                });
            }
        }
        labels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Rect = Rect {
        min: pos2(0.0, 0.0),
        max: pos2(800.0, 600.0),
    };

    #[test]
    fn words_stand_on_their_line_unless_something_is_there() {
        let line = [pos2(100.0, 100.0), pos2(500.0, 100.0)];
        let size = vec2(40.0, 12.0);
        let free = on_the_line(size, line, &[]).unwrap();
        assert_eq!(free.center(), pos2(340.0, 100.0));
        let next = on_the_line(size, line, &[free]).unwrap();
        assert!(!next.intersects(free));
        let handle = Rect::from_center_size(pos2(300.0, 100.0), vec2(500.0, 200.0));
        assert_eq!(on_the_line(size, line, &[handle]), None);
    }

    #[test]
    fn words_of_a_thing_in_the_same_place_stand_clear_of_the_handles_and_of_each_other() {
        for middle in [pos2(400.0, 300.0), pos2(790.0, 590.0), pos2(5.0, 5.0)] {
            let handle = Rect::from_center_size(middle, vec2(180.0, 180.0));
            let mut taken = vec![handle];
            for _ in 0..5 {
                let place = below(vec2(60.0, 12.0), handle, &taken, VIEW);
                assert!(VIEW.contains_rect(place), "{middle:?} {place:?}");
                assert!(!taken.iter().any(|it| it.intersects(place)), "{middle:?}");
                taken.push(place);
            }
        }
    }
}
