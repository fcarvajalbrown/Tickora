use crate::canvas::Canvas;
use crate::font::Face;
use crate::paint::{centred, faded};
use crate::sheet::wrapped;

const BEHIND: [u8; 4] = [0, 0, 0, 150];

#[derive(Clone, Copy, Debug)]
pub struct Block<'a> {
    pub text: &'a str,
    pub face: &'static Face,
    pub y: i32,
    pub color: [u8; 4],
    pub has_a_plate: bool,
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
        .map(|(block, lines)| (block.y, lines.len() as i32 * block.face.line as i32))
        .collect();
    let places = places(&wanted, bottom);
    for ((block, lines), top) in blocks.iter().zip(&lines).zip(places) {
        let line = block.face.line as i32;
        for (row, text) in (0..).zip(lines) {
            let y = top + row * line;
            if block.has_a_plate {
                let gap = (line - block.face.cap as i32) / 2;
                let half = block.face.width(text, 0) as i32 / 2 + line / 3;
                let middle = canvas.width as i32 / 2;
                let shade = faded(BEHIND, f64::from(block.color[3]) / 255.0);
                canvas.fill(
                    (middle - half, y - gap),
                    (middle + half, y - gap + line),
                    shade,
                );
            }
            centred(canvas, block.face, text, y, 0, block.color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_stay_where_they_want_until_they_would_meet() {
        assert_eq!(places(&[(10, 5), (40, 5)], 100), [10, 40]);
        assert_eq!(places(&[(10, 50), (40, 5)], 100), [10, 60]);
        assert_eq!(places(&[(10, 5), (100, 20)], 100), [10, 80]);
        assert_eq!(places(&[(60, 30), (65, 30), (100, 20)], 100), [20, 50, 80]);
        assert_eq!(places(&[], 100), [0; 0]);
    }
}
