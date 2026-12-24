use alacritty_terminal::Term;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::CursorShape;
use egui::Color32;

use crate::terminal::palette::Palette;

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub letter: char,
    pub marks: Option<Box<str>>,
    pub ink: Color32,
    pub paper: Color32,
    pub line: Color32,
    pub flags: Flags,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub line: usize,
    pub column: usize,
    pub is_wide: bool,
    pub shape: CursorShape,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub columns: usize,
    pub lines: usize,
    pub cells: Vec<Cell>,
    pub cursor: Option<Cursor>,
    pub above: usize,
    pub below: usize,
    pub mode: TermMode,
    pub has_selection: bool,
}

impl Default for Screen {
    fn default() -> Screen {
        Screen {
            columns: 0,
            lines: 0,
            cells: Vec::new(),
            cursor: None,
            above: 0,
            below: 0,
            mode: TermMode::default(),
            has_selection: false,
        }
    }
}

impl Screen {
    pub fn read<T: EventListener>(term: &Term<T>, palette: &Palette) -> Screen {
        let content = term.renderable_content();
        let (columns, lines) = (term.columns(), term.screen_lines());
        let below = content.display_offset;
        let mut cells = Vec::with_capacity(columns * lines);
        for shown in content.display_iter {
            let cell = shown.cell;
            let flags = cell.flags;
            let mut ink = palette.of(cell.fg, content.colors);
            let mut paper = palette.of(cell.bg, content.colors);
            if flags.contains(Flags::DIM) {
                ink = palette.dimmed(ink);
            }
            if flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut ink, &mut paper);
            }
            let chosen = content.selection.as_ref();
            if chosen.is_some_and(|chosen| chosen.contains(shown.point)) {
                (ink, paper) = (palette.text, palette.selected);
            }
            if flags.contains(Flags::HIDDEN) {
                ink = paper;
            }
            let line = cell.underline_color();
            cells.push(Cell {
                letter: if cell.c.is_control() { ' ' } else { cell.c },
                marks: cell.zerowidth().map(|marks| marks.iter().collect()),
                ink,
                paper,
                line: line.map_or(ink, |line| palette.of(line, content.colors)),
                flags,
            });
        }
        let at = content.cursor.point;
        let line = usize::try_from(at.line.0 + below as i32).ok();
        let line = line.filter(|line| *line < lines);
        let shape = content.cursor.shape;
        let cursor = line.filter(|_| shape != CursorShape::Hidden).map(|line| {
            let cell = cells.get(line * columns + at.column.0);
            Cursor {
                line,
                column: at.column.0,
                is_wide: cell.is_some_and(|cell| cell.flags.contains(Flags::WIDE_CHAR)),
                shape,
            }
        });
        Screen {
            columns,
            lines,
            cells,
            cursor,
            above: term.history_size() - below,
            below,
            mode: content.mode,
            has_selection: content.selection.is_some(),
        }
    }

    pub fn line(&self, line: usize) -> &[Cell] {
        let start = line * self.columns;
        self.cells.get(start..start + self.columns).unwrap_or(&[])
    }

    pub fn text(&self) -> String {
        let mut text = String::new();
        for line in 0..self.lines {
            let start = text.len();
            for cell in self.line(line) {
                if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                    continue;
                }
                text.push(cell.letter);
                text.extend(cell.marks.as_deref());
            }
            text.truncate(start + text[start..].trim_end().len());
            text.push('\n');
        }
        text
    }
}
