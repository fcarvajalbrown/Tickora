use std::collections::BTreeMap;
use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{LazyLock, Mutex, PoisonError, RwLock};

use crate::canvas::Canvas;
use crate::outlines::{Heights, Outlines};

const BAKED: &[u8] = include_bytes!("../assets/type.bin");
const FALLBACK: char = '?';
const LARGEST_FILE: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    pub dx: i32,
    pub dy: i32,
    pub width: i32,
    pub height: i32,
    pub alpha: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Glyph {
    pub advance: u32,
    pub runs: Vec<Run>,
}

#[derive(Debug)]
struct Drawn {
    outlines: Outlines,
    known: RwLock<BTreeMap<char, Option<&'static Glyph>>>,
    behind: &'static Face,
}

#[derive(Debug)]
pub struct Face {
    pub size: u32,
    pub line: u32,
    cap_top: i32,
    pub cap: u32,
    glyphs: BTreeMap<char, Glyph>,
    drawn: Option<Drawn>,
}

pub struct Font {
    faces: Vec<Face>,
}

impl fmt::Debug for Font {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let is_built_in = self.faces.iter().all(|face| face.drawn.is_none());
        let name = if is_built_in {
            "built in"
        } else {
            "from a file"
        };
        out.debug_tuple("Font").field(&name).finish()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Letters {
    font: &'static Font,
    steps: usize,
}

struct Placed<'a> {
    glyph: &'a Glyph,
    left: u32,
    lower: i32,
}

impl Drawn {
    fn glyph(&self, character: char, baseline: i32) -> Option<&'static Glyph> {
        let known = self.known.read().unwrap_or_else(PoisonError::into_inner);
        if let Some(glyph) = known.get(&character) {
            return *glyph;
        }
        drop(known);
        let mut known = self.known.write().unwrap_or_else(PoisonError::into_inner);
        *known.entry(character).or_insert_with(|| {
            let glyph = self.outlines.glyph(character, baseline)?;
            Some(Box::leak(Box::new(glyph)))
        })
    }
}

impl Face {
    fn drawn_by(outlines: Outlines, behind: &'static Face) -> Face {
        let Heights { line, cap_top, cap } = outlines.heights();
        Face {
            size: behind.size,
            line,
            cap_top,
            cap,
            glyphs: BTreeMap::new(),
            drawn: Some(Drawn {
                outlines,
                known: RwLock::default(),
                behind,
            }),
        }
    }

    fn baseline(&self) -> i32 {
        self.cap_top + self.cap as i32
    }

    fn own(&self, character: char) -> Option<(&Glyph, i32)> {
        let Some(drawn) = &self.drawn else {
            return Some((self.glyphs.get(&character)?, 0));
        };
        if let Some(glyph) = drawn.glyph(character, self.baseline()) {
            return Some((glyph, 0));
        }
        let (glyph, lower) = drawn.behind.own(character)?;
        Some((glyph, lower + self.baseline() - drawn.behind.baseline()))
    }

    fn glyph(&self, character: char) -> (&Glyph, i32) {
        let found = self.own(character).or_else(|| self.own(FALLBACK));
        found.expect("the built-in font has a question mark")
    }

    fn placed(&self, text: &str, tracking: u32) -> impl Iterator<Item = Placed<'_>> {
        let mut left = 0;
        text.chars().map(move |character| {
            let (glyph, lower) = self.glyph(character);
            let placed = Placed { glyph, left, lower };
            left += glyph.advance + tracking;
            placed
        })
    }

    pub fn has(&self, character: char) -> bool {
        self.own(character).is_some()
    }

    pub fn width(&self, text: &str, tracking: u32) -> u32 {
        let last = self.placed(text, tracking).last();
        last.map_or(0, |last| last.left + last.glyph.advance)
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
        for placed in self.placed(text, tracking) {
            let left = x + placed.left as i32;
            let top = y - self.cap_top + placed.lower;
            for run in &placed.glyph.runs {
                let alpha = (u32::from(color[3]) * u32::from(run.alpha) + 127) / 255;
                canvas.fill(
                    (left + run.dx, top + run.dy),
                    (left + run.dx + run.width, top + run.dy + run.height),
                    [color[0], color[1], color[2], alpha as u8],
                );
            }
        }
    }
}

impl Font {
    pub fn built_in() -> &'static Font {
        &BUILT_IN
    }

    pub fn read(bytes: Vec<u8>) -> Result<&'static Font, String> {
        if bytes.len() > LARGEST_FILE {
            return Err("is larger than 64 MB".to_string());
        }
        let mut hasher = DefaultHasher::new();
        bytes.hash(&mut hasher);
        let key = (bytes.len(), hasher.finish());
        let mut read = READ.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(font) = read.get(&key) {
            return Ok(font);
        }
        let outlines = skrifa::Font::new(bytes, 0).ok_or("is not a TTF or OTF font")?;
        if !outlines.charmap().has_unicode() {
            return Err("has no letters".to_string());
        }
        let faces = BUILT_IN.faces.iter();
        let faces = faces.map(|behind| {
            let outlines = Outlines::new(&outlines, behind.size);
            Face::drawn_by(outlines, behind)
        });
        let font = Font {
            faces: faces.collect(),
        };
        let font: &'static Font = Box::leak(Box::new(font));
        read.insert(key, font);
        Ok(font)
    }

    pub fn has(&self, character: char) -> bool {
        self.faces[0].has(character)
    }

    #[cfg(test)]
    pub(crate) fn kept(&self) -> (usize, usize) {
        let drawn = self.faces.iter().filter_map(|face| face.drawn.as_ref());
        let glyphs = drawn.flat_map(|drawn| {
            let known = drawn.known.read().unwrap();
            known.values().copied().flatten().collect::<Vec<_>>()
        });
        let sizes =
            glyphs.map(|glyph| size_of::<Glyph>() + glyph.runs.capacity() * size_of::<Run>());
        sizes.fold((0, 0), |(count, bytes), size| (count + 1, bytes + size))
    }

    fn at_most(&self, wanted: u32) -> usize {
        let above = self.faces.partition_point(|face| face.size <= wanted);
        above.saturating_sub(1)
    }

    pub fn face(&self, wanted: u32) -> &Face {
        &self.faces[self.at_most(wanted)]
    }

    pub fn fitted(&self, wanted: u32, text: &str, tracking: u32, room: u32) -> &Face {
        let small_enough = &self.faces[..=self.at_most(wanted)];
        let mut fitting = small_enough.iter().rev();
        fitting
            .find(|face| face.width(text, tracking) <= room)
            .unwrap_or(&self.faces[0])
    }

    pub fn between(&self, (least, wanted): (u32, u32), fits: impl Fn(&Face) -> bool) -> &Face {
        let (least, wanted) = (self.at_most(least), self.at_most(wanted));
        let mut larger = self.faces[least..=wanted.max(least)].iter().rev();
        larger.find(|face| fits(face)).unwrap_or(&self.faces[least])
    }
}

impl Default for Letters {
    fn default() -> Self {
        Letters::new(Font::built_in(), 0)
    }
}

impl PartialEq for Letters {
    fn eq(&self, other: &Letters) -> bool {
        std::ptr::eq(self.font, other.font) && self.steps == other.steps
    }
}

impl Eq for Letters {}

impl Letters {
    pub fn new(font: &'static Font, steps: usize) -> Letters {
        Letters { font, steps }
    }

    pub fn font(self) -> &'static Font {
        self.font
    }

    pub fn is_larger(self) -> bool {
        self.steps > 0
    }

    pub fn grown(self, size: u32) -> u32 {
        if self.steps == 0 {
            return size;
        }
        let last = self.font.faces.len() - 1;
        let grown = self.font.at_most(size) + self.steps;
        self.font.faces[grown.min(last)].size.max(size)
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
                        dx: i32::from(self.byte() as i8),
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
            drawn: None,
        }
    }
}

static BUILT_IN: LazyLock<Font> = LazyLock::new(|| {
    let mut reader = Reader(BAKED);
    assert_eq!(&reader.take::<4>(), b"TKTY", "the baked font has its magic");
    let count = reader.byte();
    Font {
        faces: (0..count).map(|_| reader.face()).collect(),
    }
});

static READ: Mutex<BTreeMap<(usize, u64), &'static Font>> = Mutex::new(BTreeMap::new());

pub fn faces() -> &'static [Face] {
    &BUILT_IN.faces
}

pub fn face(wanted: u32) -> &'static Face {
    Font::built_in().face(wanted)
}

pub fn fitted(wanted: u32, text: &str, tracking: u32, room: u32) -> &'static Face {
    Font::built_in().fitted(wanted, text, tracking, room)
}

#[cfg(test)]
pub(crate) fn a_font_with_many_letters() -> &'static Font {
    let inter = include_bytes!("../../../assets/fonts/inter/Inter-Medium.ttf");
    Font::read(inter.to_vec()).expect("the engine's own files are fonts")
}

#[cfg(test)]
mod tests {
    use super::*;

    const OTHER_LETTERS: &str = "\u{c5}ngstr\u{f6}m, o\u{f9}, \u{141}\u{f3}d\u{17a}, \u{395}\u{3bb}\u{3bb}\u{3ac}\u{3b4}\u{3b1}, \u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}";

    fn picture(face: &Face, text: &str) -> Vec<tickora_render::PixelRect> {
        let mut canvas = Canvas::new(2560, 300);
        face.draw(&mut canvas, text, (60, 120), 0, [255; 4]);
        assert_eq!(canvas.spilled, 0, "{text}");
        canvas.rects
    }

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

    #[test]
    fn a_font_file_draws_letters_the_built_in_font_does_not_have() {
        let font = a_font_with_many_letters();
        for (face, built_in) in font.faces.iter().zip(faces()) {
            assert_eq!(face.size, built_in.size);
            assert!(face.cap > 0 && face.line > face.cap);
            for letter in OTHER_LETTERS.chars() {
                assert!(face.has(letter), "{letter}");
            }
        }
        let face = font.face(46);
        for letter in ['\u{141}', '\u{39b}', '\u{416}'] {
            assert!(!Font::built_in().has(letter));
            let drawn = picture(face, &letter.to_string());
            assert!(!drawn.is_empty());
            assert_ne!(drawn, picture(face, "?"), "{letter}");
        }
    }

    #[test]
    fn a_capital_stands_where_the_built_in_one_does() {
        for face in a_font_with_many_letters().faces.iter().chain(faces()) {
            let capital = picture(face, "H");
            let top = capital.iter().map(|rect| rect.y0).min().unwrap() as i32;
            let bottom = capital.iter().map(|rect| rect.y1).max().unwrap() as i32;
            assert!((top - 120).abs() <= 1, "{} {top}", face.size);
            let cap = face.cap as i32;
            assert!((bottom - 120 - cap).abs() <= 1, "{} {bottom}", face.size);
        }
    }

    #[test]
    fn a_letter_the_font_lacks_is_the_built_in_one_on_the_same_line() {
        let inter = a_font_with_many_letters().face(46);
        let bytes = include_bytes!("../../../assets/fonts/inter/Inter-Medium.ttf");
        let outlines = skrifa::Font::new(bytes.to_vec(), 0).unwrap();
        let without = Face::drawn_by(Outlines::new(&outlines, 46), face(46));
        let known = &without.drawn.as_ref().unwrap().known;
        known.write().unwrap().insert('A', None);
        let baseline = |face: &Face| {
            let drawn = picture(face, "A");
            drawn.iter().map(|rect| rect.y1).max().unwrap() as i32 - face.cap as i32
        };
        assert!(without.has('A'));
        assert_ne!(picture(&without, "A"), picture(inter, "A"));
        assert_eq!(picture(&without, "B"), picture(inter, "B"));
        assert!((baseline(&without) - baseline(inter)).abs() <= 1);
        let nobody_has = '\u{4e00}';
        assert!(!without.has(nobody_has));
        assert_eq!(
            picture(&without, &nobody_has.to_string()),
            picture(&without, "?")
        );
    }

    #[test]
    fn a_file_that_is_no_font_is_refused_and_a_font_is_read_once() {
        for bytes in [&b""[..], b"hello", b"\0\x01\0\0\0\x01"] {
            assert!(Font::read(bytes.to_vec()).is_err());
        }
        let whole = include_bytes!("../../../assets/fonts/inter/Inter-Medium.ttf");
        for part in [12, 300, whole.len() / 2] {
            if let Ok(font) = Font::read(whole[..part].to_vec()) {
                picture(font.face(28), OTHER_LETTERS);
            }
        }
        let [first, second] = [(), ()].map(|()| a_font_with_many_letters());
        assert!(std::ptr::eq(first, second));
    }

    #[test]
    fn every_step_makes_every_text_larger() {
        for size in [24, 33, 37, 50] {
            let mut before = 0;
            for steps in 0..4 {
                let letters = Letters::new(Font::built_in(), steps);
                let shown = face(letters.grown(size)).size;
                assert!(shown > before, "{size} {steps}");
                before = shown;
            }
        }
        for steps in [0, 3] {
            assert_eq!(Letters::new(Font::built_in(), steps).grown(145), 145);
        }
    }
}
