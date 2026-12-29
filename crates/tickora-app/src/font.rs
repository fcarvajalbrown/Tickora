use std::collections::BTreeMap;
use std::sync::LazyLock;

use crate::canvas::Canvas;

const BAKED: &[u8] = include_bytes!("../assets/type.bin");
const FALLBACK: char = '?';
const ROOM_ON_THE_LEFT: i32 = 16;

#[derive(Clone, Copy, Debug)]
struct Run {
    dx: i32,
    dy: i32,
    width: i32,
    height: i32,
    alpha: u8,
}

#[derive(Debug)]
struct Glyph {
    advance: u32,
    runs: Vec<Run>,
}

#[derive(Debug)]
pub struct Face {
    pub size: u32,
    pub line: u32,
    cap_top: i32,
    pub cap: u32,
    glyphs: BTreeMap<char, Glyph>,
}

impl Face {
    fn glyph(&self, character: char) -> &Glyph {
        self.glyphs
            .get(&character)
            .unwrap_or_else(|| &self.glyphs[&FALLBACK])
    }

    pub fn has(&self, character: char) -> bool {
        self.glyphs.contains_key(&character)
    }

    pub fn width(&self, text: &str, tracking: u32) -> u32 {
        let advances: u32 = text.chars().map(|c| self.glyph(c).advance + tracking).sum();
        advances.saturating_sub(tracking)
    }

    pub fn shortened(&self, text: &str, room: u32) -> String {
        let mut kept = text.to_string();
        if self.width(text, 0) <= room {
            return kept;
        }
        while !kept.is_empty() && self.width(&kept, 0) + self.width("...", 0) > room {
            kept.pop();
        }
        kept + "..."
    }

    pub fn draw(
        &self,
        canvas: &mut Canvas,
        text: &str,
        (x, y): (i32, i32),
        tracking: u32,
        color: [u8; 4],
    ) {
        if canvas.dry {
            return;
        }
        let mut left = x;
        let top = y - self.cap_top;
        for character in text.chars() {
            let glyph = self.glyph(character);
            for run in &glyph.runs {
                let alpha = (u32::from(color[3]) * u32::from(run.alpha) + 127) / 255;
                canvas.fill(
                    (left + run.dx, top + run.dy),
                    (left + run.dx + run.width, top + run.dy + run.height),
                    [color[0], color[1], color[2], alpha as u8],
                );
            }
            left += (glyph.advance + tracking) as i32;
        }
    }
}

struct Reader(&'static [u8]);

impl Reader {
    fn take<const N: usize>(&mut self) -> [u8; N] {
        let (head, rest) = self
            .0
            .split_first_chunk::<N>()
            .expect("the baked font is complete");
        self.0 = rest;
        *head
    }

    fn byte(&mut self) -> u8 {
        self.take::<1>()[0]
    }

    fn short(&mut self) -> u16 {
        u16::from_le_bytes(self.take())
    }

    fn face(&mut self) -> Face {
        let size = u32::from(self.short());
        let line = u32::from(self.byte());
        let cap_top = i32::from(self.byte());
        let cap = u32::from(self.byte());
        let count = self.short();
        let glyphs = (0..count)
            .map(|_| {
                let character = char::from_u32(u32::from_le_bytes(self.take()))
                    .expect("the baked font holds characters");
                let advance = u32::from(self.byte());
                let runs = (0..self.short())
                    .map(|_| Run {
                        dx: i32::from(self.byte()) - ROOM_ON_THE_LEFT,
                        dy: i32::from(i16::from_le_bytes(self.take())),
                        width: i32::from(self.byte()),
                        height: i32::from(self.byte()),
                        alpha: self.byte(),
                    })
                    .collect();
                (character, Glyph { advance, runs })
            })
            .collect();
        Face {
            size,
            line,
            cap_top,
            cap,
            glyphs,
        }
    }
}

static FACES: LazyLock<Vec<Face>> = LazyLock::new(|| {
    let mut reader = Reader(BAKED);
    assert_eq!(&reader.take::<4>(), b"TKTY", "the baked font has its magic");
    let count = reader.byte();
    (0..count).map(|_| reader.face()).collect()
});

pub fn faces() -> &'static [Face] {
    &FACES
}

pub fn face(wanted: u32) -> &'static Face {
    FACES
        .iter()
        .rev()
        .find(|face| face.size <= wanted)
        .unwrap_or(&FACES[0])
}

pub fn fitted(wanted: u32, text: &str, tracking: u32, room: u32) -> &'static Face {
    FACES
        .iter()
        .rev()
        .find(|face| face.size <= wanted && face.width(text, tracking) <= room)
        .unwrap_or(&FACES[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_size_has_the_printable_characters_and_grows() {
        let mut previous = 0;
        for face in faces() {
            assert!((32..127u8).all(|code| face.has(char::from(code))));
            let spanish = "\u{c1}\u{c9}\u{cd}\u{d3}\u{da}\u{d1}\u{dc}\u{e1}\u{e9}\u{ed}\u{f3}\u{fa}\u{f1}\u{fc}\u{a1}\u{bf}";
            assert!(spanish.chars().all(|c| face.has(c)));
            assert!(face.has('\u{f8}') && face.has('\u{a9}'));
            assert!(face.size > previous && face.cap > 0);
            previous = face.size;
        }
    }

    #[test]
    fn a_wanted_size_picks_the_largest_face_that_fits() {
        assert_eq!(face(1).size, faces()[0].size);
        assert_eq!(face(29).size, 28);
        let narrow = fitted(100, "ONE TITLE", 0, 200);
        assert!(narrow.width("ONE TITLE", 0) <= 200 && narrow.size < 100);
    }

    #[test]
    fn text_is_smooth_edged_and_clipped_to_the_frame() {
        let mut canvas = Canvas::new(64, 32);
        face(28).draw(&mut canvas, "Og", (-5, 20), 0, [255; 4]);
        assert!(canvas.rects.iter().any(|r| r.color[3] < 255));
        assert!(canvas.rects.iter().any(|r| r.color[3] == 255));
        assert!(canvas.rects.iter().all(|r| r.x1 <= 64 && r.y1 <= 32));
    }
}
