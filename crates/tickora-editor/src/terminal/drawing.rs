use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::CursorShape;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, Context, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Shape, Vec2, vec2};

use crate::look::{TERMINAL_BOLD_FONT, TERMINAL_FONT};
use crate::terminal::boxes;
use crate::terminal::palette::Palette;
use crate::terminal::screen::{Cell, Cursor, Screen};

const LAST_NARROW: char = '\u{24F}';

#[derive(Clone, Debug, PartialEq)]
pub struct Type {
    size: f32,
    pub cell: Vec2,
    pub pixel: f32,
    between: f32,
}

impl Type {
    pub fn new(context: &Context, size: f32) -> Type {
        let pixel = 1.0 / context.pixels_per_point();
        let font = font(size, false);
        let (wide, high) =
            context.fonts_mut(|fonts| (fonts.glyph_width(&font, '0'), fonts.row_height(&font)));
        let whole = |length: f32| (length / pixel).round().max(1.0) * pixel;
        let cell = vec2(whole(wide), whole(high));
        Type {
            size,
            cell,
            pixel,
            between: cell.x - wide,
        }
    }
}

fn font(size: f32, bold: bool) -> FontId {
    let name = if bold {
        TERMINAL_BOLD_FONT
    } else {
        TERMINAL_FONT
    };
    FontId::new(size, FontFamily::Name(name.into()))
}

pub struct Drawing<'a> {
    pub painter: &'a Painter,
    pub corner: Pos2,
    pub kind: &'a Type,
    pub palette: &'a Palette,
}

impl Drawing<'_> {
    pub fn cell(&self, line: usize, column: usize, wide: usize) -> Rect {
        let size = self.kind.cell;
        let corner = self.corner + vec2(size.x * column as f32, size.y * line as f32);
        Rect::from_min_size(corner, vec2(size.x * wide as f32, size.y))
    }

    pub fn draw(&self, screen: &Screen, has_keyboard: bool) {
        let mut papers = Mesh::default();
        let mut lines = Mesh::default();
        let mut shapes = Vec::new();
        let block = screen
            .cursor
            .filter(|cursor| has_keyboard && cursor.shape == CursorShape::Block);
        for line in 0..screen.lines {
            self.papers(screen.line(line), line, &mut papers);
        }
        if let Some(cursor) = screen.cursor {
            self.cursor(cursor, has_keyboard, &mut papers);
        }
        for line in 0..screen.lines {
            let covered = block.filter(|cursor| cursor.line == line);
            let covered = covered.map(|cursor| cursor.column);
            self.line(screen.line(line), line, covered, &mut lines, &mut shapes);
        }
        self.painter.add(Shape::mesh(papers));
        self.painter.add(Shape::mesh(lines));
        self.painter.extend(shapes);
    }

    fn papers(&self, cells: &[Cell], line: usize, mesh: &mut Mesh) {
        let mut column = 0;
        for run in cells.chunk_by(|one, other| one.paper == other.paper) {
            if run[0].paper != self.palette.background {
                mesh.add_colored_rect(self.cell(line, column, run.len()), run[0].paper);
            }
            column += run.len();
        }
    }

    fn cursor(&self, cursor: Cursor, has_keyboard: bool, mesh: &mut Mesh) {
        let place = self.cell(cursor.line, cursor.column, 1 + usize::from(cursor.is_wide));
        let color = self.palette.cursor;
        let thin = (2.0 * self.kind.pixel).max(1.0);
        let hollow = [
            Rect::from_min_size(place.min, vec2(place.width(), self.kind.pixel)),
            Rect::from_min_size(place.min, vec2(self.kind.pixel, place.height())),
            place.with_min_y(place.bottom() - self.kind.pixel),
            place.with_min_x(place.right() - self.kind.pixel),
        ];
        match cursor.shape {
            CursorShape::Hidden => {}
            CursorShape::Block if has_keyboard => mesh.add_colored_rect(place, color),
            CursorShape::Beam if has_keyboard => {
                mesh.add_colored_rect(place.with_max_x(place.left() + thin), color);
            }
            CursorShape::Underline if has_keyboard => {
                mesh.add_colored_rect(place.with_min_y(place.bottom() - thin), color);
            }
            _ => hollow
                .into_iter()
                .for_each(|side| mesh.add_colored_rect(side, color)),
        }
    }

    fn line(
        &self,
        cells: &[Cell],
        line: usize,
        covered: Option<usize>,
        lines: &mut Mesh,
        shapes: &mut Vec<Shape>,
    ) {
        let mut run = Run::default();
        for (column, cell) in cells.iter().enumerate() {
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let ink = if covered == Some(column) {
                self.palette.background
            } else {
                cell.ink
            };
            let wide = 1 + usize::from(cell.flags.contains(Flags::WIDE_CHAR));
            let place = self.cell(line, column, wide);
            if cell
                .flags
                .intersects(Flags::ALL_UNDERLINES | Flags::STRIKEOUT)
            {
                self.strokes(cell, place, ink, lines);
            }
            let style = Style {
                ink,
                bold: cell.flags.contains(Flags::BOLD),
                slanted: cell.flags.contains(Flags::ITALIC),
            };
            if boxes::is_drawn(cell.letter) {
                self.finish(&mut run, line, shapes);
                let pixel = self.kind.pixel;
                shapes.extend(boxes::draw(cell.letter, place, pixel, ink, lines));
            } else if cell.letter == ' ' && cell.marks.is_none() {
                if !run.text.is_empty() {
                    run.text.push(' ');
                }
            } else if wide == 1 && cell.marks.is_none() && cell.letter <= LAST_NARROW {
                if run.style != Some(style) {
                    self.finish(&mut run, line, shapes);
                }
                if run.text.is_empty() {
                    run.style = Some(style);
                    run.column = column;
                }
                run.text.push(cell.letter);
            } else {
                self.finish(&mut run, line, shapes);
                let mut text = String::from(cell.letter);
                text.extend(cell.marks.as_deref());
                self.alone(text, style, place, shapes);
            }
        }
        self.finish(&mut run, line, shapes);
    }

    fn job(&self, text: String, style: Style, between: f32) -> LayoutJob {
        let format = TextFormat {
            font_id: font(self.kind.size, style.bold),
            extra_letter_spacing: between,
            color: style.ink,
            italics: style.slanted,
            ..TextFormat::default()
        };
        let mut job = LayoutJob::single_section(text, format);
        job.wrap.max_width = f32::INFINITY;
        job.break_on_newline = false;
        job
    }

    fn finish(&self, run: &mut Run, line: usize, shapes: &mut Vec<Shape>) {
        let text = std::mem::take(&mut run.text);
        let Some(style) = run.style.take().filter(|_| !text.is_empty()) else {
            return;
        };
        let job = self.job(text.trim_end().to_string(), style, self.kind.between);
        let galley = self.painter.layout_job(job);
        let corner = self.cell(line, run.column, 1).min;
        shapes.push(Shape::galley(corner, galley, style.ink));
    }

    fn alone(&self, text: String, style: Style, place: Rect, shapes: &mut Vec<Shape>) {
        let galley = self.painter.layout_job(self.job(text.clone(), style, 0.0));
        let size = galley.size();
        let room = place.width() + self.kind.cell.x * 0.25;
        let galley = if size.x > room {
            let smaller = Type {
                size: self.kind.size * room / size.x,
                ..self.kind.clone()
            };
            let drawing = Drawing {
                kind: &smaller,
                ..*self
            };
            self.painter.layout_job(drawing.job(text, style, 0.0))
        } else {
            galley
        };
        let corner = place.center() - galley.size() / 2.0;
        shapes.push(Shape::galley(corner, galley, style.ink));
    }

    fn strokes(&self, cell: &Cell, place: Rect, ink: Color32, mesh: &mut Mesh) {
        let pixel = self.kind.pixel;
        let thick = ((place.height() / 16.0) / pixel).round().max(1.0) * pixel;
        let snap = |y: f32| (y / pixel).round() * pixel;
        let mut add = |top: f32, from: f32, to: f32, ink: Color32| {
            let left = place.left() + place.width() * from;
            let right = place.left() + place.width() * to;
            let top = snap(top);
            let rect = Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, top + thick));
            mesh.add_colored_rect(rect, ink);
        };
        let low = place.bottom() - 2.0 * thick;
        let flags = cell.flags;
        if flags.contains(Flags::STRIKEOUT) {
            add(place.center().y, 0.0, 1.0, ink);
        }
        if flags.contains(Flags::DOUBLE_UNDERLINE) {
            add(low - 2.0 * thick, 0.0, 1.0, cell.line);
        }
        if flags.contains(Flags::UNDERCURL) {
            add(low, 0.0, 0.5, cell.line);
            add(low - thick, 0.5, 1.0, cell.line);
        } else if flags.intersects(Flags::DOTTED_UNDERLINE | Flags::DASHED_UNDERLINE) {
            add(low, 0.0, 0.6, cell.line);
        } else if flags.intersects(Flags::ALL_UNDERLINES) {
            add(low, 0.0, 1.0, cell.line);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Style {
    ink: Color32,
    bold: bool,
    slanted: bool,
}

#[derive(Default)]
struct Run {
    text: String,
    style: Option<Style>,
    column: usize,
}
