use tickora_mine::Outcome;

use crate::settings::Field;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Restart,
    Leave,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Graphics,
    Display,
    Audio,
    Controls,
    Engine,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::Graphics,
        Tab::Display,
        Tab::Audio,
        Tab::Controls,
        Tab::Engine,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Graphics => "GRAPHICS",
            Tab::Display => "DISPLAY",
            Tab::Audio => "AUDIO",
            Tab::Controls => "CONTROLS",
            Tab::Engine => "ENGINE",
        }
    }

    pub fn beside(self, direction: i32) -> Tab {
        let at = Tab::ALL.iter().position(|&tab| tab == self).unwrap_or(0) as i32;
        Tab::ALL[(at + direction).rem_euclid(Tab::ALL.len() as i32) as usize]
    }

    pub fn items(self) -> &'static [Item] {
        match self {
            Tab::Graphics => &GRAPHICS,
            Tab::Display => &DISPLAY,
            Tab::Audio => &AUDIO,
            Tab::Controls => &CONTROLS,
            Tab::Engine => &ENGINE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Settings(Tab),
    Controls,
    Credits,
    Confirm(Ask),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Title,
    Playing,
    Pause,
    Page(Page),
    End(Outcome),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Start,
    Resume,
    Restart,
    Settings,
    Controls,
    Credits,
    MainMenu,
    Quit,
    Set(Field),
    Back,
    No,
    Yes,
}

impl Item {
    pub fn label(self) -> &'static str {
        match self {
            Item::Start => "START",
            Item::Resume => "RESUME",
            Item::Restart => "RESTART",
            Item::Settings => "SETTINGS",
            Item::Controls => "CONTROLS",
            Item::Credits => "CREDITS",
            Item::MainMenu => "MAIN MENU",
            Item::Quit => "QUIT",
            Item::Set(field) => field.label(),
            Item::Back => "BACK",
            Item::No => "NO",
            Item::Yes => "YES",
        }
    }
}

const TITLE: [Item; 5] = [
    Item::Start,
    Item::Settings,
    Item::Controls,
    Item::Credits,
    Item::Quit,
];
const PAUSE: [Item; 6] = [
    Item::Resume,
    Item::Restart,
    Item::Settings,
    Item::Controls,
    Item::MainMenu,
    Item::Quit,
];
const GRAPHICS: [Item; 14] = [
    Item::Set(Field::Quality),
    Item::Set(Field::Shadows),
    Item::Set(Field::ShadowFilter),
    Item::Set(Field::NormalMaps),
    Item::Set(Field::Specular),
    Item::Set(Field::Filtering),
    Item::Set(Field::Fog),
    Item::Set(Field::Haze),
    Item::Set(Field::Bloom),
    Item::Set(Field::Grain),
    Item::Set(Field::Vignette),
    Item::Set(Field::ColourGrade),
    Item::Set(Field::BeamPattern),
    Item::Back,
];
const DISPLAY: [Item; 5] = [
    Item::Set(Field::Fullscreen),
    Item::Set(Field::Brightness),
    Item::Set(Field::VSync),
    Item::Set(Field::FrameLimit),
    Item::Back,
];
const AUDIO: [Item; 2] = [Item::Set(Field::Volume), Item::Back];
const CONTROLS: [Item; 4] = [
    Item::Set(Field::Sensitivity),
    Item::Set(Field::InvertY),
    Item::Set(Field::Run),
    Item::Back,
];
const ENGINE: [Item; 3] = [Item::Set(Field::View), Item::Set(Field::Stats), Item::Back];
const BACK: [Item; 1] = [Item::Back];
const CONFIRM: [Item; 2] = [Item::No, Item::Yes];
const END: [Item; 2] = [Item::Restart, Item::MainMenu];

impl View {
    pub fn items(self) -> &'static [Item] {
        match self {
            View::Title => &TITLE,
            View::Playing => &[],
            View::Pause => &PAUSE,
            View::Page(Page::Settings(tab)) => tab.items(),
            View::Page(Page::Controls | Page::Credits) => &BACK,
            View::Page(Page::Confirm(_)) => &CONFIRM,
            View::End(_) => &END,
        }
    }
}

#[derive(Debug, Default)]
pub struct Menu {
    pub in_run: bool,
    pub paused: bool,
    pub selected: usize,
    page: Option<Page>,
    under: usize,
}

impl Menu {
    pub fn view(&self, ended: Option<Outcome>) -> View {
        match (self.page, self.in_run, ended) {
            (Some(page), _, _) => View::Page(page),
            (None, false, _) => View::Title,
            (None, true, Some(outcome)) => View::End(outcome),
            (None, true, None) if self.paused => View::Pause,
            (None, true, None) => View::Playing,
        }
    }

    pub fn open(&mut self, page: Page) {
        self.under = self.selected;
        self.selected = 0;
        self.page = Some(page);
    }

    pub fn turn_to(&mut self, tab: Tab) {
        if let Some(Page::Settings(current)) = self.page
            && current != tab
        {
            self.page = Some(Page::Settings(tab));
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

    pub fn step(&mut self, view: View, direction: i32) {
        let count = view.items().len();
        if count > 0 {
            let next = self.selected as i32 + direction;
            self.selected = next.rem_euclid(count as i32) as usize;
        }
    }

    pub fn item(&self, view: View) -> Option<Item> {
        view.items().get(self.selected).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_wraps_and_returns_after_a_page() {
        let mut menu = Menu::default();
        assert_eq!(menu.view(None), View::Title);
        menu.step(View::Title, -1);
        assert_eq!(menu.item(View::Title), Some(Item::Quit));
        menu.step(View::Title, 1);
        menu.step(View::Title, 1);
        menu.open(Page::Settings(Tab::Graphics));
        assert_eq!(menu.selected, 0);
        assert_eq!(menu.view(None), View::Page(Page::Settings(Tab::Graphics)));
        menu.back();
        assert_eq!(menu.item(View::Title), Some(Item::Settings));
    }

    #[test]
    fn every_setting_is_on_exactly_one_tab() {
        for field in Field::ALL {
            let tabs = Tab::ALL
                .iter()
                .filter(|tab| tab.items().contains(&Item::Set(field)));
            assert_eq!(tabs.count(), 1, "{field:?}");
        }
        for tab in Tab::ALL {
            assert_eq!(tab.items().last(), Some(&Item::Back));
            assert_eq!(tab.beside(1).beside(-1), tab);
        }
        assert_eq!(Tab::Graphics.beside(-1), Tab::Engine);
    }

    #[test]
    fn the_view_follows_the_run() {
        let mut menu = Menu::default();
        menu.show(true, false);
        assert_eq!(menu.view(None), View::Playing);
        menu.paused = true;
        assert_eq!(menu.view(None), View::Pause);
        assert_eq!(menu.view(Some(Outcome::Caught)), View::End(Outcome::Caught));
        menu.step(View::Playing, 1);
        assert_eq!(menu.selected, 0);
    }
}
