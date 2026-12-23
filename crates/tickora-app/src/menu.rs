use std::fmt::Debug;

pub trait Book: Copy + Debug + PartialEq {
    type Page: Copy + Debug + PartialEq;
    type Ending: Copy + Debug + PartialEq;
    type Item: Copy + Debug + PartialEq + 'static;

    fn items(view: View<Self>) -> &'static [Self::Item];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View<B: Book> {
    Title,
    Playing,
    Pause,
    Page(B::Page),
    End(B::Ending),
}

impl<B: Book> View<B> {
    pub fn items(self) -> &'static [B::Item] {
        B::items(self)
    }
}

#[derive(Debug)]
pub struct Menu<B: Book> {
    pub in_run: bool,
    pub paused: bool,
    pub selected: usize,
    page: Option<B::Page>,
    under: usize,
}

impl<B: Book> Default for Menu<B> {
    fn default() -> Self {
        Menu {
            in_run: false,
            paused: false,
            selected: 0,
            page: None,
            under: 0,
        }
    }
}

impl<B: Book> Menu<B> {
    pub fn view(&self, ended: Option<B::Ending>) -> View<B> {
        match (self.page, self.in_run, ended) {
            (Some(page), _, _) => View::Page(page),
            (None, false, _) => View::Title,
            (None, true, Some(ending)) => View::End(ending),
            (None, true, None) if self.paused => View::Pause,
            (None, true, None) => View::Playing,
        }
    }

    pub fn open(&mut self, page: B::Page) {
        self.under = self.selected;
        self.selected = 0;
        self.page = Some(page);
    }

    pub fn turn_to(&mut self, page: B::Page) {
        if self.page.is_some_and(|open| open != page) {
            self.page = Some(page);
            self.selected = 0;
        }
    }

    pub fn back(&mut self) {
        if self.page.take().is_some() {
            self.selected = self.under;
        }
    }

    pub fn show(&mut self, in_run: bool, paused: bool) {
        self.in_run = in_run;
        self.paused = paused;
        self.page = None;
        self.selected = 0;
        self.under = 0;
    }

    pub fn step(&mut self, view: View<B>, direction: i32) {
        let count = view.items().len();
        if count > 0 {
            let next = self.selected as i32 + direction;
            self.selected = next.rem_euclid(count as i32) as usize;
        }
    }

    pub fn item(&self, view: View<B>) -> Option<B::Item> {
        view.items().get(self.selected).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Pages;

    impl Book for Pages {
        type Page = u8;
        type Ending = bool;
        type Item = &'static str;

        fn items(view: View<Self>) -> &'static [&'static str] {
            match view {
                View::Title => &["start", "help", "quit"],
                View::Pause => &["resume", "quit"],
                View::Page(_) => &["back"],
                View::Playing | View::End(_) => &[],
            }
        }
    }

    #[test]
    fn a_page_opens_turns_and_comes_back_to_the_same_item() {
        let mut menu = Menu::<Pages>::default();
        menu.turn_to(4);
        assert_eq!(menu.view(None), View::Title);
        menu.step(View::Title, -1);
        assert_eq!(menu.item(View::Title), Some("quit"));
        menu.open(1);
        assert_eq!(menu.item(menu.view(None)), Some("back"));
        menu.turn_to(2);
        assert_eq!(menu.view(None), View::Page(2));
        menu.back();
        assert_eq!(menu.item(View::Title), Some("quit"));
    }

    #[test]
    fn an_ending_covers_the_pause_and_nothing_selects_in_play() {
        let mut menu = Menu::<Pages>::default();
        menu.show(true, true);
        assert_eq!(menu.view(None), View::Pause);
        assert_eq!(menu.view(Some(true)), View::End(true));
        menu.show(true, false);
        menu.step(View::Playing, 1);
        assert_eq!((menu.view(None), menu.selected), (View::Playing, 0));
    }
}
