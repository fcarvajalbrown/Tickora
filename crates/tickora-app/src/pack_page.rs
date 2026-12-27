use crate::canvas::Canvas;
use crate::font::Letters;
use crate::list_page::{ListPage, Row, Shown};
use crate::nav::Nav;
use crate::screens::{Hit, Look};
use crate::words::{self, Words};

const ACTIONS: [&str; 4] = ["Use", "Combine", "Drop", "Close"];
const SECOND: [&str; 2] = ["Combine", "Back"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Carried {
    pub label: String,
    pub count: u32,
    pub about: String,
    pub can_use: bool,
    pub can_drop: bool,
    pub goes_with: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contents {
    pub rows: Vec<Carried>,
    pub keys: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Close,
    Use(usize),
    Combine(usize, usize),
    Drop(usize),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackPage {
    list: ListPage,
    first: Option<usize>,
    words: Words,
}

impl PackPage {
    pub fn speak(&mut self, words: &Words, letters: Letters) {
        self.words = words.clone();
        self.list.letters = letters;
    }

    pub fn selected(&self) -> usize {
        self.list.selected
    }

    fn first(&self, contents: &Contents) -> Option<usize> {
        self.first.filter(|first| *first < contents.rows.len())
    }

    fn with_shown<T>(
        &self,
        contents: &Contents,
        message: Option<&str>,
        then: impl FnOnce(&Shown) -> T,
    ) -> T {
        let first = self.first(contents);
        let fits =
            |row: usize| first.is_none_or(|first| contents.rows[first].goes_with.contains(&row));
        let words = &self.words;
        let rows = contents.rows.iter().enumerate().map(|(row, carried)| {
            let label = words.of(&carried.label);
            Row {
                label: if carried.count > 1 {
                    format!("{label} ({})", carried.count)
                } else {
                    label.into_owned()
                },
                usable: fits(row),
            }
        });
        let rows: Vec<Row> = rows.collect();
        let chosen = contents.rows.get(self.list.selected);
        let of_the_row = |allowed: fn(&Carried) -> bool| chosen.is_some_and(allowed);
        let actions = ACTIONS.map(|action| words.of(action));
        let of_the_second = SECOND.map(|action| words.of(action));
        let usual = [
            (&*actions[0], of_the_row(|it| it.can_use)),
            (&*actions[1], of_the_row(|it| !it.goes_with.is_empty())),
            (&*actions[2], of_the_row(|it| it.can_drop)),
            (&*actions[3], true),
        ];
        let second = [
            (
                &*of_the_second[0],
                first.is_some() && fits(self.list.selected),
            ),
            (&*of_the_second[1], true),
        ];
        let about = match first {
            Some(first) => {
                let label = words.of(&contents.rows[first].label);
                words.filled(words::TOGETHER_WITH, &[&label])
            }
            None => chosen.map_or(String::new(), |it| words.of(&it.about).into_owned()),
        };
        let keys = contents.keys.iter().map(|key| words.of(key).into_owned());
        let keys: Vec<String> = keys.collect();
        let message = message.map(|message| words.of(message));
        then(&Shown {
            heading: &words.of("PACK"),
            rows: &rows,
            empty: &words.of("Nothing."),
            about: &about,
            actions: if first.is_some() { &second } else { &usual },
            aside: &keys,
            message: message.as_deref(),
        })
    }

    fn actions(&self, contents: &Contents) -> usize {
        match self.first(contents) {
            Some(_) => SECOND.len(),
            None => ACTIONS.len(),
        }
    }

    pub fn hear(&mut self, nav: Nav, contents: &Contents) -> Option<Asked> {
        if nav == Nav::Back {
            if self.first(contents).is_some() {
                self.leave_combining();
                return None;
            }
            return Some(Asked::Close);
        }
        let (rows, actions) = (contents.rows.len(), self.actions(contents));
        let action = self.list.hear(nav, rows, actions)?;
        self.does(action, contents)
    }

    fn leave_combining(&mut self) {
        self.first = None;
        self.list.action = 0;
    }

    fn does(&mut self, action: usize, contents: &Contents) -> Option<Asked> {
        let row = self.list.selected;
        let is_a_row = row < contents.rows.len();
        if let Some(first) = self.first(contents) {
            if action == 0 && !contents.rows[first].goes_with.contains(&row) {
                return None;
            }
            self.leave_combining();
            return (action == 0).then_some(Asked::Combine(first, row));
        }
        match action {
            0 if is_a_row => Some(Asked::Use(row)),
            1 if is_a_row && !contents.rows[row].goes_with.is_empty() => {
                self.first = Some(row);
                self.list.action = 0;
                self.list.selected = contents.rows[row].goes_with[0];
                None
            }
            2 if is_a_row => Some(Asked::Drop(row)),
            3 => Some(Asked::Close),
            _ => None,
        }
    }

    pub fn point(&mut self, at: (f64, f64), size: (u32, u32), contents: &Contents) {
        let mut list = self.list.clone();
        self.with_shown(contents, None, |shown| list.point(at, size, shown));
        self.list = list;
    }

    pub fn click(
        &mut self,
        at: (f64, f64),
        size: (u32, u32),
        contents: &Contents,
    ) -> Option<Asked> {
        let mut list = self.list.clone();
        let action = self.with_shown(contents, None, |shown| list.click(at, size, shown));
        self.list = list;
        self.does(action?, contents)
    }

    pub fn draw(
        &self,
        canvas: &mut Canvas,
        look: &Look,
        contents: &Contents,
        message: Option<&str>,
    ) -> Vec<Hit<usize>> {
        let (rows, actions) = (contents.rows.len(), self.actions(contents));
        let mut fitted = self.clone();
        fitted.list.fit(rows, actions);
        let hits = fitted.with_shown(contents, message, |shown| {
            fitted.list.draw(canvas, look, shown)
        });
        self.list.scrolled.set(fitted.list.scrolled.get());
        hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::an_empty_and_a_long_language;

    const SIZE: (u32, u32) = (1280, 720);

    fn carried(label: &str, count: u32, goes_with: &[usize]) -> Carried {
        Carried {
            label: label.to_string(),
            count,
            about: "Clean enough to use, if one is not too particular about it.".to_string(),
            can_use: true,
            can_drop: true,
            goes_with: goes_with.to_vec(),
        }
    }

    fn contents() -> Contents {
        Contents {
            rows: vec![
                carried("cloth", 3, &[0]),
                carried("bottle", 1, &[2]),
                carried("can", 1, &[1]),
                carried("stone", 1, &[]),
            ],
            keys: vec!["door key".to_string()],
        }
    }

    fn hear(page: &mut PackPage, navs: &[Nav]) -> Option<Asked> {
        let mut asked = None;
        for nav in navs {
            asked = page.hear(*nav, &contents());
        }
        asked
    }

    #[test]
    fn keys_use_drop_combine_and_close() {
        let mut page = PackPage::default();
        assert_eq!(hear(&mut page, &[Nav::Pick]), Some(Asked::Use(0)));
        let drop = [Nav::Down, Nav::Right, Nav::Right, Nav::Pick];
        assert_eq!(hear(&mut page, &drop), Some(Asked::Drop(1)));
        assert_eq!(hear(&mut page, &[Nav::Left, Nav::Pick]), None);
        assert_eq!(page.selected(), 2);
        assert_eq!(hear(&mut page, &[Nav::Down, Nav::Pick]), None);
        let second = hear(&mut page, &[Nav::Up, Nav::Pick]);
        assert_eq!(second, Some(Asked::Combine(1, 2)));
        assert_eq!(hear(&mut page, &[Nav::Back]), Some(Asked::Close));
        let alone = [Nav::Down, Nav::Right, Nav::Pick, Nav::Pick];
        assert_eq!(hear(&mut page, &alone), None);
    }

    #[test]
    fn the_mouse_chooses_a_row_and_clicks_what_to_do() {
        let mut page = PackPage::default();
        let mut canvas = Canvas::new(SIZE.0, SIZE.1);
        let hits = page.draw(&mut canvas, &Look::PLAIN, &contents(), None);
        let middle = |hit: &Hit<usize>| {
            let half = |a: i32, b: i32| f64::from(a + b) / 2.0;
            (half(hit.from.0, hit.to.0), half(hit.from.1, hit.to.1))
        };
        let row = hits.iter().find(|hit| hit.tab.is_none() && hit.index == 2);
        let drop = hits.iter().find(|hit| hit.tab == Some(2));
        assert_eq!(page.click(middle(row.unwrap()), SIZE, &contents()), None);
        let asked = page.click(middle(drop.unwrap()), SIZE, &contents());
        assert_eq!(asked, Some(Asked::Drop(2)));
        assert_eq!(page.click((2.0, 2.0), SIZE, &contents()), None);
    }

    #[test]
    fn a_full_pack_and_an_empty_one_stay_in_every_picture() {
        let many = Contents {
            rows: (0..40)
                .map(|_| carried("a rather long name of a thing", 9, &[0]))
                .collect(),
            keys: (0..40)
                .map(|key| format!("a rather long key {key}"))
                .collect(),
        };
        for contents in [many, Contents::default()] {
            for (width, height) in [(320, 240), (640, 360), (1280, 720), (720, 1280)] {
                for selected in [0, 39] {
                    let mut page = PackPage::default();
                    page.list.selected = selected;
                    let mut canvas = Canvas::new(width, height);
                    page.draw(&mut canvas, &Look::PLAIN, &contents, Some("You have it"));
                    assert_eq!(canvas.spilled, 0, "{width}x{height} {selected}");
                }
            }
        }
    }

    #[test]
    fn the_pack_speaks_the_chosen_language_and_every_word_of_it_is_listed() {
        for language in 0..3 {
            let words = Words::new(&an_empty_and_a_long_language(), language);
            for first in [None, Some(0)] {
                let mut page = PackPage::default();
                page.speak(&words, Letters::default());
                page.first = first;
                let mut canvas = Canvas::new(640, 360);
                page.draw(&mut canvas, &Look::PLAIN, &contents(), None);
                page.draw(&mut canvas, &Look::PLAIN, &Contents::default(), None);
                assert_eq!(canvas.spilled, 0, "{language}");
            }
            let mut not_listed = words.not_listed();
            let contents = contents();
            let is_carried = |text: &String| {
                let mut rows = contents.rows.iter();
                rows.any(|row| [&row.label, &row.about].contains(&text))
                    || contents.keys.contains(text)
            };
            not_listed.retain(|text| !is_carried(text));
            assert_eq!(not_listed, [""; 0]);
        }
    }
}
