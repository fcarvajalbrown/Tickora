use crate::canvas::Canvas;
use crate::font::Face;
use crate::paint::{centred, plate, plate_margins};
use crate::sheet::wrapped;

#[derive(Clone, Copy, Debug)]
pub struct Block<'a> {
    pub text: &'a str,
    pub face: &'static Face,
    pub y: i32,
    pub color: [u8; 4],
}

fn places(wanted: &[(i32, i32)], bottom: i32) -> Vec<i32> {
    let mut taken = i32::MIN;
    let mut places: Vec<i32> = wanted
        .iter()
        .map(|(y, height)| {
            let y = taken.max(*y);
            taken = y + height;
            y
        })
        .collect();
    let mut free = bottom;
    for (y, (_, height)) in places.iter_mut().zip(wanted).rev() {
        *y = (*y).min(free - height);
        free = *y;
    }
    places
}

fn height(face: &Face, rows: usize) -> i32 {
    let [above, _, below] = plate_margins(face);
    let rows_after = rows.saturating_sub(1) as i32;
    rows_after * face.line as i32 + face.cap as i32 + above + below
}

pub fn stacked(canvas: &mut Canvas, blocks: &[Block], bottom: i32) {
    let room = canvas.width * 4 / 5;
    let lines: Vec<Vec<String>> = blocks
        .iter()
        .map(|block| {
            if block.face.width(block.text, 0) <= room {
                vec![block.text.to_string()]
            } else {
                wrapped(block.face, block.text, room)
            }
        })
        .collect();
    let wanted: Vec<(i32, i32)> = blocks
        .iter()
        .zip(&lines)
        .map(|(block, lines)| (block.y, height(block.face, lines.len())))
        .collect();
    let places = places(&wanted, bottom);
    for ((block, lines), top) in blocks.iter().zip(&lines).zip(places) {
        let line = block.face.line as i32;
        let widths = lines.iter().map(|text| block.face.width(text, 0));
        let width = widths.max().unwrap_or(0);
        let x = (canvas.width as i32 - width as i32) / 2;
        let opacity = f64::from(block.color[3]) / 255.0;
        plate(canvas, block.face, (x, top), (width, lines.len()), opacity);
        for (row, text) in (0..).zip(lines) {
            let y = top + row * line;
            centred(canvas, block.face, text, y, 0, block.color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::Letters;
    use crate::paint::{BEHIND_WORDS, TEXT};

    #[test]
    fn blocks_stay_where_they_want_until_they_would_meet() {
        assert_eq!(places(&[(10, 5), (40, 5)], 100), [10, 40]);
        assert_eq!(places(&[(10, 50), (40, 5)], 100), [10, 60]);
        assert_eq!(places(&[(10, 5), (100, 20)], 100), [10, 80]);
        assert_eq!(places(&[(60, 30), (65, 30), (100, 20)], 100), [20, 50, 80]);
        assert_eq!(places(&[], 100), [0; 0]);
    }

    #[test]
    fn a_plate_holds_its_words_in_every_text_size_and_with_outlines() {
        for (steps, outlined) in [(0, false), (2, true), (4, false), (4, true)] {
            for text in ["Ágjpqy", &"a long message, jumping quickly ".repeat(5)] {
                let letters = Letters::new(Letters::default().font(), steps);
                let mut canvas = Canvas::new(1280, 720).with(letters);
                canvas.outlined = outlined;
                let metrics = canvas.metrics();
                let block = Block {
                    text,
                    face: metrics.face(metrics.body),
                    y: 300,
                    color: TEXT,
                };
                stacked(&mut canvas, &[block], 700);
                let (plate, letters) = canvas.rects.split_first().unwrap();
                assert_eq!(plate.color, BEHIND_WORDS);
                let is_on_it = letters.iter().all(|it| {
                    it.x0 >= plate.x0 && it.x1 <= plate.x1 && it.y0 >= plate.y0 && it.y1 <= plate.y1
                });
                assert!(is_on_it, "{steps} {outlined} {text}");
            }
        }
    }
}
