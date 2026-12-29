use tickora_render::tone;

use crate::canvas::Canvas;
use crate::font::{self, Face};
use crate::list_page::Row;
use crate::paint::{DIM, Metrics, TEXT, faded, shadowed};

const BAR_CELLS: i32 = 10;
pub const DARK_MARK: f64 = 0.002;
pub const LIGHT_MARK: f64 = 0.025;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub text: [u8; 4],
    pub dim: [u8; 4],
    pub chosen: [u8; 4],
    pub rule: [u8; 4],
}

impl Look {
    pub const PLAIN: Look = Look {
        text: TEXT,
        dim: DIM,
        chosen: [218, 172, 74, 255],
        rule: [92, 86, 76, 255],
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit<T = ()> {
    pub from: (i32, i32),
    pub to: (i32, i32),
    pub index: usize,
    pub step: Option<i32>,
    pub tab: Option<T>,
}

impl<T> Hit<T> {
    pub fn on(from: (i32, i32), to: (i32, i32), index: usize) -> Hit<T> {
        Hit {
            from,
            to,
            index,
            step: None,
            tab: None,
        }
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= f64::from(self.from.0)
            && x < f64::from(self.to.0)
            && y >= f64::from(self.from.1)
            && y < f64::from(self.to.1)
    }
}

pub struct Knob<'a> {
    pub label: &'a str,
    pub value: &'a str,
    pub filled: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Columns {
    pub label: i32,
    pub value: i32,
    pub group: i32,
}

impl Look {
    pub fn marker(&self, canvas: &mut Canvas, metrics: &Metrics, (x, y): (i32, i32), cap: u32) {
        let line = (metrics.height / 360).max(1) as i32;
        let middle = y + cap as i32 / 2;
        let length = metrics.body as i32 * 3 / 4;
        let end = x - metrics.body as i32 / 2;
        canvas.fill((end - length, middle), (end, middle + line), self.chosen);
    }

    pub fn column<T>(
        &self,
        canvas: &mut Canvas,
        metrics: &Metrics,
        labels: &[&str],
        selected: Option<usize>,
        top: i32,
        hits: &mut Vec<Hit<T>>,
    ) {
        let face = font::face(metrics.body);
        let tracking = face.size / 14;
        let step = (face.size * 7 / 4) as i32;
        let widths = labels.iter().map(|label| face.width(label, tracking));
        let widest = widths.max().unwrap_or(0) as i32;
        let x = metrics.margin;
        let pad = metrics.body as i32;
        for (index, label) in labels.iter().enumerate() {
            let y = top + index as i32 * step;
            let chosen = Some(index) == selected;
            if chosen {
                self.marker(canvas, metrics, (x, y), face.cap);
            }
            let color = if chosen { self.chosen } else { self.text };
            shadowed(canvas, face, label, (x, y), tracking, color);
            let above = (step - face.cap as i32) / 2;
            let from = (x - pad, y - above);
            hits.push(Hit::on(from, (x + widest + pad, from.1 + step), index));
        }
    }

    pub fn rows<T>(
        &self,
        canvas: &mut Canvas,
        metrics: &Metrics,
        rows: &[Row],
        selected: usize,
        (top, bottom): (i32, i32),
        hits: &mut Vec<Hit<T>>,
    ) {
        let face = font::face(metrics.body);
        let step = (face.size * 7 / 4) as i32;
        let fits = usize::try_from((bottom - top) / step).unwrap_or(0);
        let room = canvas.width * 54 / 100 - metrics.margin as u32 / 2;
        let tracking = |text: &str| face.size / 14 * text.chars().count() as u32;
        for (place, index) in (0..).zip(window_of(rows.len(), fits, selected)) {
            let row = &rows[index];
            let look = Look {
                text: if row.usable { self.text } else { self.dim },
                chosen: if row.usable { self.chosen } else { self.dim },
                ..*self
            };
            let room = room.saturating_sub(tracking(&row.label));
            let label = face.shortened(&row.label, room);
            let is_chosen = (index == selected).then_some(0);
            let y = top + place * step;
            look.column(canvas, metrics, &[&label], is_chosen, y, hits);
            if let Some(hit) = hits.last_mut() {
                hit.index = index;
            }
        }
    }

    pub fn heading(&self, canvas: &mut Canvas, metrics: &Metrics, text: &str, y: i32) {
        let room = canvas.width - 2 * metrics.margin as u32;
        let face = font::fitted(metrics.heading, text, metrics.heading / 10, room);
        let at = (metrics.margin, y);
        shadowed(canvas, face, text, at, face.size / 10, self.text);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn knob<T>(
        &self,
        canvas: &mut Canvas,
        metrics: &Metrics,
        columns: Columns,
        (y, step): (i32, i32),
        (index, chosen): (usize, bool),
        knob: &Knob,
        hits: &mut Vec<Hit<T>>,
    ) {
        let face = font::face(metrics.small);
        let body = face.size as i32;
        let Columns {
            label: label_x,
            value: value_x,
            group,
        } = columns;
        let color = if chosen { self.chosen } else { self.text };
        let soft = if chosen { self.chosen } else { self.dim };
        if chosen {
            self.marker(canvas, metrics, (label_x, y), face.cap);
        }
        shadowed(canvas, face, knob.label, (label_x, y), 0, color);
        face.draw(canvas, "<", (value_x, y), 0, soft);
        let close = value_x + group - face.width(">", 0) as i32;
        face.draw(canvas, ">", (close, y), 0, soft);
        self.value(canvas, face, (value_x, y), group, knob, color);
        let above = (step - face.cap as i32) / 2;
        let (from, to) = (y - above, y - above + step);
        for (left, right, turn) in [
            (label_x - body, value_x - body / 2, None),
            (value_x - body / 2, value_x + body * 3 / 2, Some(-1)),
            (value_x + body * 3 / 2, close - body, None),
            (close - body, value_x + group + body / 2, Some(1)),
        ] {
            hits.push(Hit {
                step: turn,
                ..Hit::on((left, from), (right, to), index)
            });
        }
    }

    fn value(
        &self,
        canvas: &mut Canvas,
        face: &Face,
        (x, y): (i32, i32),
        group: i32,
        knob: &Knob,
        color: [u8; 4],
    ) {
        let inner = x + face.size as i32 * 3 / 2;
        let inner_width = group - face.size as i32 * 3;
        let Some(filled) = knob.filled else {
            let face = font::fitted(face.size, knob.value, 0, inner_width as u32);
            let text_width = face.width(knob.value, 0) as i32;
            let at = inner + (inner_width - text_width) / 2;
            shadowed(canvas, face, knob.value, (at, y), 0, color);
            return;
        };
        let text_width = face.width(knob.value, 0) as i32;
        let slot = face.width("0.0", 0) as i32;
        let bar = inner_width - slot - face.size as i32 / 2;
        let cell = (bar / BAR_CELLS).max(2);
        let gap = (cell / 4).max(1);
        let lit = (filled * f64::from(BAR_CELLS)).round() as i32;
        for index in 0..BAR_CELLS {
            let left = inner + index * cell;
            let tone = if index < lit {
                color
            } else {
                faded(self.rule, 0.55)
            };
            canvas.fill((left, y), (left + cell - gap, y + face.cap as i32), tone);
        }
        let at = inner + inner_width - text_width;
        shadowed(canvas, face, knob.value, (at, y), 0, color);
    }

    pub fn calibration_panel(
        &self,
        canvas: &mut Canvas,
        metrics: &Metrics,
        (gamma, captions): (f32, [&str; 2]),
        (x, y, width, height): (i32, i32, i32, i32),
    ) {
        let line = (metrics.height / 720).max(1) as i32;
        canvas.fill(
            (x - line, y - line),
            (x + width + line, y + height + line),
            faded(self.rule, 0.7),
        );
        canvas.fill((x, y), (x + width, y + height), [0, 0, 0, 255]);
        let side = height * 34 / 100;
        for (index, (byte, caption)) in calibration(gamma).into_iter().zip(captions).enumerate() {
            let index = index as i32;
            let centre = x + width * (2 * index + 1) / 4 + width / 24 * (1 - 2 * index);
            let top = y + height * 22 / 100;
            canvas.fill(
                (centre - side / 2, top),
                (centre + side / 2, top + side),
                [byte, byte, byte, 255],
            );
            let face = font::fitted(metrics.small, caption, 0, width as u32 * 9 / 20);
            let at = centre - face.width(caption, 0) as i32 / 2;
            face.draw(canvas, caption, (at, y + height * 74 / 100), 0, self.dim);
        }
    }
}

pub fn calibration(gamma: f32) -> [u8; 2] {
    [DARK_MARK, LIGHT_MARK].map(|linear| {
        let mapped = tone::tone_map(linear, tone::DEFAULT_EXPOSURE, tone::DEFAULT_WHITE_POINT);
        tone::encode_byte(mapped, f64::from(gamma))
    })
}

pub fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub fn window_of(rows: usize, fits: usize, selected: usize) -> std::ops::Range<usize> {
    let fits = fits.max(1).min(rows);
    let from = (selected + 1).saturating_sub(fits).min(rows - fits);
    from..from + fits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_in_sight_always_hold_the_chosen_one() {
        for rows in 0..12 {
            for fits in 1..6 {
                for selected in 0..rows {
                    let seen = window_of(rows, fits, selected);
                    assert!(seen.contains(&selected) && seen.end <= rows);
                    assert_eq!(seen.len(), fits.min(rows));
                }
            }
        }
        assert_eq!(window_of(0, 4, 0), 0..0);
    }
}
