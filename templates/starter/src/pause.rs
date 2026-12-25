use tickora_app::canvas::Canvas;
use tickora_app::paint::{DIM, Metrics, TEXT, centred};
use tickora_app::saves::Kept;
use tickora_app::{KeyCode, font};
use tickora_project::Saving;

use crate::tuning::TICKS_PER_SECOND;

pub const BY_HAND: &str = "hand";
pub const CHECKPOINT: &str = "checkpoint";
pub const SAVES: [&str; 2] = [BY_HAND, CHECKPOINT];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    Continue,
    Save,
    Load,
    Controls,
    Quit,
    Open(String),
    Back,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    First,
    Saves,
}

#[derive(Debug, Default)]
pub struct Pause {
    page: Page,
    selected: usize,
    kept: Vec<Kept>,
    pub notice: Option<String>,
}

struct Row {
    text: String,
    pick: Pick,
    usable: bool,
}

fn row(text: &str, pick: Pick) -> Row {
    Row {
        text: text.to_string(),
        pick,
        usable: true,
    }
}

fn played(ticks: u64) -> String {
    let seconds = ticks / u64::from(TICKS_PER_SECOND);
    format!("{}:{:02} played", seconds / 60, seconds % 60)
}

fn described(kept: &Kept) -> Row {
    let kind = if kept.name == CHECKPOINT {
        "Checkpoint"
    } else {
        "Saved by you"
    };
    let state = match &kept.ticks {
        Ok(ticks) => played(*ticks),
        Err(_) => "cannot be loaded".to_string(),
    };
    Row {
        text: format!("{kind}, {state}"),
        pick: Pick::Open(kept.name.clone()),
        usable: kept.ticks.is_ok(),
    }
}

impl Pause {
    pub fn open(&mut self, kept: Vec<Kept>) {
        *self = Pause {
            kept,
            ..Pause::default()
        };
    }

    pub fn keep(&mut self, kept: Vec<Kept>) {
        self.kept = kept;
    }

    pub fn show_saves(&mut self) {
        (self.page, self.selected) = (Page::Saves, 0);
    }

    pub fn back(&mut self) -> bool {
        self.notice = None;
        self.selected = 0;
        std::mem::take(&mut self.page) == Page::Saves
    }

    fn rows(&self, saving: Saving, playing: bool) -> Vec<Row> {
        match self.page {
            Page::First => {
                let save = Row {
                    usable: playing,
                    ..row("Save", Pick::Save)
                };
                let load = Row {
                    usable: !self.kept.is_empty(),
                    ..row("Load", Pick::Load)
                };
                [row("Continue", Pick::Continue)]
                    .into_iter()
                    .chain((saving == Saving::Menu).then_some(save))
                    .chain([
                        load,
                        row("Controls", Pick::Controls),
                        row("Quit", Pick::Quit),
                    ])
                    .collect()
            }
            Page::Saves => {
                let kept = self.kept.iter().map(described);
                kept.chain([row("Back", Pick::Back)]).collect()
            }
        }
    }

    pub fn offers(&self, saving: Saving, playing: bool) -> Vec<Pick> {
        let rows = self.rows(saving, playing).into_iter();
        rows.map(|row| row.pick).collect()
    }

    fn picked(&mut self, saving: Saving, playing: bool) -> Option<Pick> {
        let row = self.rows(saving, playing).into_iter().nth(self.selected)?;
        if row.usable {
            self.notice = None;
            return Some(row.pick);
        }
        if let Pick::Open(name) = &row.pick {
            let kept = self.kept.iter().find(|kept| kept.name == *name)?;
            self.notice = kept.ticks.clone().err();
        }
        None
    }

    pub fn key(&mut self, code: KeyCode, saving: Saving, playing: bool) -> Option<Pick> {
        let rows = self.rows(saving, playing).len();
        match code {
            KeyCode::ArrowUp | KeyCode::KeyW => self.selected = (self.selected + rows - 1) % rows,
            KeyCode::ArrowDown | KeyCode::KeyS => self.selected = (self.selected + 1) % rows,
            KeyCode::Enter | KeyCode::Space | KeyCode::KeyE => {
                return self.picked(saving, playing);
            }
            _ => {}
        }
        None
    }

    fn top(metrics: &Metrics, row: usize) -> i32 {
        let line = font::face(metrics.body).line as i32 * 3 / 2;
        metrics.height as i32 / 2 + row as i32 * line
    }

    fn row_at(&self, y: f64, size: (u32, u32), rows: usize) -> Option<usize> {
        let metrics = Metrics::new(size.0, size.1);
        (0..rows).find(|row| {
            let (from, to) = (Pause::top(&metrics, *row), Pause::top(&metrics, row + 1));
            (f64::from(from)..f64::from(to)).contains(&y)
        })
    }

    pub fn point(&mut self, y: f64, size: (u32, u32), saving: Saving, playing: bool) {
        let rows = self.rows(saving, playing).len();
        if let Some(row) = self.row_at(y, size, rows) {
            self.selected = row;
        }
    }

    pub fn click(
        &mut self,
        y: f64,
        size: (u32, u32),
        saving: Saving,
        playing: bool,
    ) -> Option<Pick> {
        let rows = self.rows(saving, playing).len();
        self.selected = self.row_at(y, size, rows)?;
        self.picked(saving, playing)
    }

    pub fn draw(&self, canvas: &mut Canvas, saving: Saving, playing: bool) {
        let metrics = Metrics::new(canvas.width, canvas.height);
        let (heading, body) = (font::face(metrics.heading), font::face(metrics.body));
        let small = font::face(metrics.small);
        let height = canvas.height as i32;
        canvas.veil([0, 0, 0, 150]);
        let title = match self.page {
            Page::First => "PAUSED",
            Page::Saves => "LOAD",
        };
        centred(canvas, heading, title, height * 3 / 10, 0, TEXT);
        for (place, row) in self.rows(saving, playing).iter().enumerate() {
            let text = if place == self.selected {
                format!("> {} <", row.text)
            } else {
                row.text.clone()
            };
            let color = if row.usable { TEXT } else { DIM };
            let y = Pause::top(&metrics, place);
            centred(canvas, body, &text, y, 0, color);
        }
        if let Some(notice) = &self.notice {
            centred(canvas, small, notice, height * 9 / 10, 0, TEXT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_offers_save_only_with_the_setting_for_it() {
        let pause = Pause::default();
        let saves = |saving, playing| pause.offers(saving, playing).contains(&Pick::Save);
        assert!(!saves(Saving::Places, true) && !saves(Saving::Automatic, true));
        assert!(saves(Saving::Menu, true));
    }

    #[test]
    fn a_dead_player_cannot_save_and_nothing_loads_without_a_save() {
        let mut pause = Pause::default();
        pause.key(KeyCode::ArrowDown, Saving::Menu, false);
        assert_eq!(pause.key(KeyCode::Enter, Saving::Menu, false), None);
        assert_eq!(
            pause.key(KeyCode::Enter, Saving::Menu, true),
            Some(Pick::Save)
        );
        pause.key(KeyCode::ArrowDown, Saving::Menu, true);
        assert_eq!(pause.key(KeyCode::Enter, Saving::Menu, true), None);
    }

    #[test]
    fn a_click_picks_the_row_under_it_and_nothing_beside_the_rows() {
        let size = (1280, 720);
        let mut pause = Pause::default();
        let first = f64::from(Pause::top(&Metrics::new(size.0, size.1), 0)) + 2.0;
        let click = |pause: &mut Pause, y| pause.click(y, size, Saving::Places, true);
        assert_eq!(click(&mut pause, first), Some(Pick::Continue));
        assert_eq!(click(&mut pause, 3.0), None);
    }
}
