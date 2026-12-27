use std::collections::BTreeMap;

use ab_glyph_rasterizer::{Point, Rasterizer, point};
use skrifa::{DrawMemory, Font, GlyphId, PathSink, ScalerFont};

use crate::font::{Glyph, Run};

const LEVELS: u8 = 6;
const LARGEST: f32 = 4096.0;
const USUAL_RISE: f32 = 0.8;
const USUAL_FALL: f32 = -0.2;
const USUAL_CAP: f32 = 0.7;
const A_CAPITAL: char = 'H';

#[derive(Debug)]
pub(crate) struct Outlines(ScalerFont);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Heights {
    pub line: u32,
    pub cap_top: i32,
    pub cap: u32,
}

#[derive(Clone, Copy)]
enum Piece {
    Line(Point),
    Quad(Point, Point),
    Cubic(Point, Point, Point),
}

#[derive(Default)]
struct Path {
    pieces: Vec<(Point, Piece)>,
    began: Point,
    at: Point,
}

impl Path {
    fn add(&mut self, piece: Piece, end: Point) {
        self.pieces.push((self.at, piece));
        self.at = end;
    }

    fn points(&self) -> impl Iterator<Item = Point> {
        self.pieces.iter().flat_map(|(from, piece)| {
            let [a, b, c] = match *piece {
                Piece::Line(to) => [to, to, to],
                Piece::Quad(bend, to) => [bend, to, to],
                Piece::Cubic(first, second, to) => [first, second, to],
            };
            [*from, a, b, c]
        })
    }

    fn corners(&self) -> Option<(Point, Point)> {
        let mut points = self.points();
        let first = points.next()?;
        let corners = points.fold((first, first), |(low, high), at| {
            (
                point(low.x.min(at.x), low.y.min(at.y)),
                point(high.x.max(at.x), high.y.max(at.y)),
            )
        });
        let is_drawable = self
            .points()
            .all(|at| at.x.abs() < LARGEST && at.y.abs() < LARGEST);
        is_drawable.then_some(corners)
    }

    fn runs(&self) -> Vec<Run> {
        let Some((low, high)) = self.corners() else {
            return Vec::new();
        };
        let (left, top) = (low.x.floor() - 1.0, low.y.floor() - 1.0);
        let width = (high.x.ceil() - left) as usize + 2;
        let height = (high.y.ceil() - top) as usize + 2;
        let inside = |at: Point| point(at.x - left, at.y - top);
        let mut paper = Rasterizer::new(width, height);
        for (from, piece) in &self.pieces {
            let from = inside(*from);
            match *piece {
                Piece::Line(to) => paper.draw_line(from, inside(to)),
                Piece::Quad(bend, to) => paper.draw_quad(from, inside(bend), inside(to)),
                Piece::Cubic(first, second, to) => {
                    paper.draw_cubic(from, inside(first), inside(second), inside(to));
                }
            }
        }
        let mut levels = vec![0; width * height];
        paper.for_each_pixel(|at, share| {
            levels[at] = (share.clamp(0.0, 1.0) * f32::from(LEVELS)).round() as u8;
        });
        merged(&levels, width, (left as i32, top as i32))
    }
}

impl PathSink for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        self.began = point(x, -y);
        self.at = self.began;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let to = point(x, -y);
        self.add(Piece::Line(to), to);
    }

    fn quad_to(&mut self, bend_x: f32, bend_y: f32, x: f32, y: f32) {
        let to = point(x, -y);
        self.add(Piece::Quad(point(bend_x, -bend_y), to), to);
    }

    fn curve_to(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, x: f32, y: f32) {
        let to = point(x, -y);
        self.add(Piece::Cubic(point(x0, -y0), point(x1, -y1), to), to);
    }

    fn close(&mut self) {
        if self.at != self.began {
            self.add(Piece::Line(self.began), self.began);
        }
    }
}

fn merged(levels: &[u8], width: usize, (left, top): (i32, i32)) -> Vec<Run> {
    let mut open: BTreeMap<(usize, usize, u8), Run> = BTreeMap::new();
    let mut runs = Vec::new();
    for (y, row) in (0..).zip(levels.chunks(width)) {
        let mut current = BTreeMap::new();
        let mut x = 0;
        for same in row.chunk_by(|a, b| a == b) {
            let key = (x, same.len(), same[0]);
            x += same.len();
            if key.2 == 0 {
                continue;
            }
            let mut run = open.remove(&key).unwrap_or(Run {
                dx: left + key.0 as i32,
                dy: top + y,
                width: key.1 as i32,
                height: 0,
                alpha: (u32::from(key.2) * 255 / u32::from(LEVELS)) as u8,
            });
            run.height += 1;
            current.insert(key, run);
        }
        runs.extend(std::mem::replace(&mut open, current).into_values());
    }
    runs.extend(open.into_values());
    runs.sort_by_key(|run| (run.dy, run.dx));
    runs
}

impl Outlines {
    pub fn new(font: &Font, size: u32) -> Outlines {
        Outlines(ScalerFont::unhinted(font.clone(), Some(size as f32)))
    }

    fn id(&self, character: char) -> Option<GlyphId> {
        self.0.font().charmap().map_unicode(character)
    }

    pub fn has(&self, character: char) -> bool {
        self.id(character).is_some_and(|glyph| {
            character.is_whitespace()
                || self.0.outline(glyph).is_some()
                || self.0.linear_glyph_metrics().h_advance(glyph) == 0.0
        })
    }

    pub fn heights(&self) -> Heights {
        let size = self.0.ppem().unwrap_or(1.0);
        let metrics = self.0.metrics();
        let (rise, fall) = match metrics.h_line() {
            Some(line) => (line.ascender, line.descender),
            None => (size * USUAL_RISE, size * USUAL_FALL),
        };
        let capital = self.id(A_CAPITAL);
        let capital = capital.and_then(|glyph| self.0.linear_glyph_metrics().extents(glyph));
        let cap = capital
            .map(|capital| capital.y_bearing)
            .or_else(|| metrics.cap_height())
            .filter(|cap| *cap > 0.0)
            .unwrap_or(size * USUAL_CAP);
        let cap = cap.round().max(1.0);
        Heights {
            line: (rise.ceil() - fall.floor()).max(1.0) as u32,
            cap_top: (rise.ceil() - cap) as i32,
            cap: cap as u32,
        }
    }

    pub fn glyph(&self, character: char, baseline: i32) -> Option<Glyph> {
        if !self.has(character) {
            return None;
        }
        let glyph = self.id(character)?;
        let advance = self.0.linear_glyph_metrics().h_advance(glyph);
        let mut path = Path::default();
        if let Some(outline) = self.0.outline(glyph) {
            outline.draw(DrawMemory::Scratch, &mut path).ok()?;
            path.close();
        }
        let mut runs = path.runs();
        runs.iter_mut().for_each(|run| run.dy += baseline);
        Some(Glyph {
            advance: advance.round().max(0.0) as u32,
            runs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_rows_become_one_piece_and_the_corner_is_where_it_was_told() {
        let levels = [[0, 6, 6, 0], [0, 6, 6, 3], [0, 0, 0, 3]].concat();
        let run = |dx, dy, width, height, alpha| Run {
            dx,
            dy,
            width,
            height,
            alpha,
        };
        assert_eq!(
            merged(&levels, 4, (-2, -9)),
            [run(-1, -9, 2, 2, 255), run(1, -8, 1, 2, 127)]
        );
    }

    #[test]
    fn a_square_is_filled_whichever_way_it_is_drawn() {
        for turn in [1.0, -1.0] {
            let mut path = Path::default();
            path.move_to(2.0, 0.0);
            path.line_to(2.0 + 4.0 * turn, 0.0);
            path.line_to(2.0 + 4.0 * turn, 4.0);
            path.line_to(2.0, 4.0);
            path.close();
            let [run] = path.runs()[..] else {
                panic!("one piece");
            };
            assert_eq!((run.width, run.height, run.alpha), (4, 4, 255));
            assert_eq!((run.dx, run.dy), (if turn > 0.0 { 2 } else { -2 }, -4));
        }
    }

    #[test]
    fn a_letter_without_an_end_is_not_drawn() {
        let mut path = Path::default();
        path.line_to(f32::NAN, 1.0);
        assert!(path.runs().is_empty());
        path.line_to(1e9, 1.0);
        assert!(path.runs().is_empty());
        assert!(Path::default().runs().is_empty());
    }
}
