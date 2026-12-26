use egui::{Align2, Color32, Painter, Rect, TextStyle, Ui, pos2, vec2};

use crate::look;

const ASIDE: f32 = 12.0;
const INSET: f32 = 8.0;
const SIGN: f32 = 12.0;
const BACK: Color32 = Color32::from_black_alpha(190);

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub sign: Option<Color32>,
    pub words: String,
}

impl Row {
    pub fn sign(color: Color32, words: impl Into<String>) -> Row {
        Row {
            sign: Some(color),
            words: words.into(),
        }
    }

    pub fn words(words: impl Into<String>) -> Row {
        Row {
            sign: None,
            words: words.into(),
        }
    }
}

pub(crate) fn draw(ui: &Ui, painter: &Painter, view: Rect, rows: &[Row]) {
    if rows.is_empty() {
        return;
    }
    let look = look::of(ui.ctx());
    let font = TextStyle::Body.resolve(ui.style());
    let height = ui.text_style_height(&TextStyle::Body) + 4.0;
    let widths = rows.iter().map(|row| {
        let text = painter.layout_no_wrap(row.words.clone(), font.clone(), Color32::WHITE);
        text.size().x
    });
    let widest = widths.fold(0.0, f32::max);
    let size = vec2(
        widest + SIGN + 3.0 * INSET,
        height * rows.len() as f32 + 2.0 * INSET,
    );
    let back = Rect::from_min_size(view.min + vec2(ASIDE, ASIDE), size);
    painter.rect_filled(back, look.round(), BACK);
    for (at, row) in rows.iter().enumerate() {
        let middle = back.top() + INSET + height * (at as f32 + 0.5);
        let left = back.left() + INSET;
        if let Some(color) = row.sign {
            let sign = Rect::from_center_size(pos2(left + SIGN / 2.0, middle), vec2(SIGN, SIGN));
            painter.rect_filled(sign, 2.0, color);
        }
        painter.text(
            pos2(left + SIGN + INSET, middle),
            Align2::LEFT_CENTER,
            &row.words,
            font.clone(),
            Color32::WHITE,
        );
    }
}
