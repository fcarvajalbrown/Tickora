use std::cell::Cell;

use crate::canvas::Canvas;
use crate::font::Letters;
use crate::nav::{Nav, stepped};
use crate::paint::{Metrics, shadowed};
use crate::screens::{Hit, List, Look};
use crate::sheet::wrapped;

const MOST_LINES_ABOUT: usize = 2;
const ROWS_IN_SIGHT: usize = 5;

pub struct Row {
    pub label: String,
    pub usable: bool,
}

pub struct Shown<'a> {
    pub heading: &'a str,
    pub rows: &'a [Row],
    pub empty: &'a str,
    pub about: &'a str,
    pub actions: &'a [(&'a str, bool)],
    pub aside: &'a [String],
    pub message: Option<&'a str>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListPage {
    pub selected: usize,
    pub action: usize,
    pub scrolled: Cell<usize>,
    pub letters: Letters,
}

impl ListPage {
    pub fn fit(&mut self, rows: usize, actions: usize) {
        self.selected = self.selected.min(rows.saturating_sub(1));
        self.action = self.action.min(actions.saturating_sub(1));
    }

    pub fn hear(&mut self, nav: Nav, rows: usize, actions: usize) -> Option<usize> {
        self.fit(rows, actions);
        match nav {
            Nav::Up | Nav::Down => self.selected = stepped(self.selected, nav, rows),
            Nav::Left | Nav::Right => self.action = stepped(self.action, nav, actions),
            Nav::Pick => return Some(self.action),
            Nav::Back => {}
        }
        None
    }

    fn hit(at: (f64, f64), size: (u32, u32), page: &ListPage, shown: &Shown) -> Option<Hit<usize>> {
        let mut dry = Canvas::dry(size.0, size.1).with(page.letters);
        let hits = page.draw(&mut dry, &Look::PLAIN, shown);
        hits.into_iter().find(|hit| hit.contains(at.0, at.1))
    }

    pub fn point(&mut self, at: (f64, f64), size: (u32, u32), shown: &Shown) {
        let hit = ListPage::hit(at, size, self, shown);
        if let Some(action) = hit.and_then(|hit| hit.tab) {
            self.action = action;
        }
    }

    pub fn click(&mut self, at: (f64, f64), size: (u32, u32), shown: &Shown) -> Option<usize> {
        let hit = ListPage::hit(at, size, self, shown)?;
        if hit.tab.is_none() {
            self.selected = hit.index;
        }
        hit.tab
    }

    pub fn draw(&self, canvas: &mut Canvas, look: &Look, shown: &Shown) -> Vec<Hit<usize>> {
        let metrics = canvas.metrics();
        let (width, height) = (canvas.width as i32, canvas.height as i32);
        let room = (width - 2 * metrics.margin).max(0) as u32;
        let small = metrics.between((metrics.usual().small, metrics.small), |face| {
            let lines = wrapped(face, shown.about, room).len();
            let height_of_two = height * 12 / 100;
            lines <= MOST_LINES_ABOUT && lines as i32 * face.line as i32 <= height_of_two
        });
        let mut hits = Vec::new();
        canvas.veil([0, 0, 0, 130]);
        canvas.shade_left(0.85, 150.0);
        look.heading(canvas, &metrics, shown.heading, height * 9 / 100);
        let span = (height * 23 / 100, height * 66 / 100);
        let list = List {
            span,
            in_sight: ROWS_IN_SIGHT,
            scrolled: &self.scrolled,
        };
        look.rows(canvas, &metrics, shown.rows, self.selected, list, &mut hits);
        let left = metrics.margin;
        if shown.rows.is_empty() {
            shadowed(canvas, small, shown.empty, (left, span.0), 0, look.dim);
        }
        let aside = width * 64 / 100;
        for (line, text) in (0..).zip(shown.aside) {
            let y = span.0 + line * small.line as i32 * 5 / 4;
            if y + (small.line as i32) < span.1 {
                let room = (width - aside - metrics.margin / 2).max(0) as u32;
                let (face, text) = canvas.fitted(small.size, text, room);
                shadowed(canvas, face, &text, (aside, y), 0, look.dim);
            }
        }
        let about = wrapped(small, shown.about, room);
        canvas.cut += about.len().saturating_sub(MOST_LINES_ABOUT);
        for (line, text) in (0..).zip(about.iter().take(MOST_LINES_ABOUT)) {
            let y = height * 69 / 100 + line * small.line as i32;
            shadowed(canvas, small, text, (left, y), 0, look.dim);
        }
        self.draw_actions(canvas, look, shown, &metrics, &mut hits);
        if let Some(message) = shown.message {
            let (face, message) = canvas.fitted(small.size, message, room);
            shadowed(
                canvas,
                face,
                &message,
                (left, height * 92 / 100),
                0,
                look.text,
            );
        }
        hits
    }

    fn draw_actions(
        &self,
        canvas: &mut Canvas,
        look: &Look,
        shown: &Shown,
        metrics: &Metrics,
        hits: &mut Vec<Hit<usize>>,
    ) {
        let words: String = shown.actions.iter().map(|(word, _)| *word).collect();
        let room = canvas.width - 2 * metrics.margin as u32;
        let gaps = metrics.body * shown.actions.len() as u32 * 3 / 2;
        let face = metrics.fitted(metrics.body, &words, 0, room.saturating_sub(gaps));
        let (gap, line) = (
            face.size as i32 * 3 / 2,
            (metrics.height / 360).max(1) as i32,
        );
        let y = canvas.height as i32 * 81 / 100;
        let mut x = metrics.margin;
        for (index, (word, usable)) in shown.actions.iter().enumerate() {
            let across = face.width(word, 0) as i32;
            let is_chosen = index == self.action;
            let color = match (usable, is_chosen) {
                (false, _) => look.dim,
                (true, true) => look.chosen,
                (true, false) => look.text,
            };
            shadowed(canvas, face, word, (x, y), 0, color);
            let under = y + face.cap as i32 + face.size as i32 / 3;
            if is_chosen {
                canvas.fill((x, under), (x + across, under + line), look.chosen);
            }
            let from = (x - gap / 2, y - face.size as i32 / 3);
            hits.push(Hit {
                tab: Some(index),
                ..Hit::on(from, (x + across + gap / 2, under + line), index)
            });
            x += across + gap;
        }
    }
}
