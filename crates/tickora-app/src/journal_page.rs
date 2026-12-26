use crate::canvas::Canvas;
use crate::list_page::{ListPage, Row, Shown};
use crate::nav::Nav;
use crate::screens::{Hit, Look};

const ACTIONS: [(&str, bool); 2] = [("Read", true), ("Close", true)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turned {
    Close,
    Read(usize),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JournalPage {
    list: ListPage,
}

fn with_shown<T>(titles: &[String], then: impl FnOnce(&Shown) -> T) -> T {
    let rows = titles.iter().map(|title| Row {
        label: title.clone(),
        usable: true,
    });
    let rows: Vec<Row> = rows.collect();
    then(&Shown {
        heading: "JOURNAL",
        rows: &rows,
        empty: "Nothing yet.",
        about: "",
        actions: &ACTIONS,
        aside: &[],
        message: None,
    })
}

impl JournalPage {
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
        with_shown(titles, |shown| self.list.point(at, size, shown));
    }

    pub fn click(&mut self, at: (f64, f64), size: (u32, u32), titles: &[String]) -> Option<Turned> {
        let action = with_shown(titles, |shown| self.list.click(at, size, shown));
        self.does(action?, titles)
    }

    pub fn draw(&self, canvas: &mut Canvas, look: &Look, titles: &[String]) -> Vec<Hit<usize>> {
        with_shown(titles, |shown| self.list.draw(canvas, look, shown))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        for titles in [&titles[..], &[]] {
            let mut canvas = Canvas::new(640, 360);
            page.draw(&mut canvas, &Look::PLAIN, titles);
            assert_eq!(canvas.spilled, 0);
        }
    }
}
