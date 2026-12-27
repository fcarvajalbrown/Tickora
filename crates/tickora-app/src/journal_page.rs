use crate::canvas::Canvas;
use crate::font::Letters;
use crate::list_page::{ListPage, Row, Shown};
use crate::nav::Nav;
use crate::screens::{Hit, Look};
use crate::words::Words;

const ACTIONS: [&str; 2] = ["Read", "Close"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turned {
    Close,
    Read(usize),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JournalPage {
    list: ListPage,
    words: Words,
}

fn with_shown<T>(titles: &[String], words: &Words, then: impl FnOnce(&Shown) -> T) -> T {
    let rows = titles.iter().map(|title| Row {
        label: words.of(title).into_owned(),
        usable: true,
    });
    let rows: Vec<Row> = rows.collect();
    let actions = ACTIONS.map(|action| words.of(action));
    let actions = actions.each_ref().map(|action| (&**action, true));
    then(&Shown {
        heading: &words.of("JOURNAL"),
        rows: &rows,
        empty: &words.of("Nothing yet."),
        about: "",
        actions: &actions,
        aside: &[],
        message: None,
    })
}

impl JournalPage {
    pub fn speak(&mut self, words: &Words, letters: Letters) {
        self.words = words.clone();
        self.list.letters = letters;
    }

    pub fn at_the_newest(pages: usize) -> JournalPage {
        let mut page = JournalPage::default();
        page.list.selected = pages.saturating_sub(1);
        page
    }

    pub fn hear(&mut self, nav: Nav, titles: &[String]) -> Option<Turned> {
        if nav == Nav::Back {
            return Some(Turned::Close);
        }
        let action = self.list.hear(nav, titles.len(), ACTIONS.len())?;
        self.does(action, titles)
    }

    fn does(&self, action: usize, titles: &[String]) -> Option<Turned> {
        match action {
            0 => (self.list.selected < titles.len()).then_some(Turned::Read(self.list.selected)),
            _ => Some(Turned::Close),
        }
    }

    pub fn point(&mut self, at: (f64, f64), size: (u32, u32), titles: &[String]) {
        with_shown(titles, &self.words, |shown| {
            self.list.point(at, size, shown)
        });
    }

    pub fn click(&mut self, at: (f64, f64), size: (u32, u32), titles: &[String]) -> Option<Turned> {
        let action = with_shown(titles, &self.words, |shown| {
            self.list.click(at, size, shown)
        });
        self.does(action?, titles)
    }

    pub fn draw(&self, canvas: &mut Canvas, look: &Look, titles: &[String]) -> Vec<Hit<usize>> {
        with_shown(titles, &self.words, |shown| {
            self.list.draw(canvas, look, shown)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::an_empty_and_a_long_language;

    #[test]
    fn it_opens_at_the_newest_page_and_reads_the_chosen_one() {
        let titles: Vec<String> = (0..30).map(|page| format!("Page {page}")).collect();
        let mut page = JournalPage::at_the_newest(titles.len());
        assert_eq!(page.hear(Nav::Pick, &titles), Some(Turned::Read(29)));
        assert_eq!(page.hear(Nav::Down, &titles), None);
        assert_eq!(page.hear(Nav::Pick, &titles), Some(Turned::Read(0)));
        page.hear(Nav::Right, &titles);
        assert_eq!(page.hear(Nav::Pick, &titles), Some(Turned::Close));
        assert_eq!(JournalPage::default().hear(Nav::Pick, &[]), None);
        for language in 0..3 {
            let words = Words::new(&an_empty_and_a_long_language(), language);
            page.speak(&words, Letters::default());
            for titles in [&titles[..], &[]] {
                let mut canvas = Canvas::new(640, 360);
                page.draw(&mut canvas, &Look::PLAIN, titles);
                assert_eq!(canvas.spilled, 0);
            }
            let mut not_listed = words.not_listed();
            not_listed.retain(|text| !text.starts_with("Page "));
            assert_eq!(not_listed, [""; 0]);
        }
    }
}
