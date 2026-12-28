use tickora_app::menu::{self, Book};
use tickora_mine::{Language, Outcome, Words};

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

    pub fn label(self) -> Words {
        match self {
            Tab::Graphics => Words::new("GRAPHICS", "GRÁFICOS"),
            Tab::Display => Words::new("DISPLAY", "PANTALLA"),
            Tab::Audio => Words::same("AUDIO"),
            Tab::Controls => Words::new("CONTROLS", "CONTROLES"),
            Tab::Engine => Words::new("ENGINE", "MOTOR"),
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
    Language,
    Confirm(Ask),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MineBook;

pub type View = menu::View<MineBook>;
pub type Menu = menu::Menu<MineBook>;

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
    Speak(Language),
    Back,
    No,
    Yes,
}

impl Item {
    pub fn label(self) -> Words {
        match self {
            Item::Start => Words::new("START", "EMPEZAR"),
            Item::Resume => Words::new("RESUME", "SEGUIR"),
            Item::Restart => Words::new("RESTART", "REINICIAR"),
            Item::Settings => Words::new("SETTINGS", "AJUSTES"),
            Item::Controls => Words::new("CONTROLS", "CONTROLES"),
            Item::Credits => Words::new("CREDITS", "CRÉDITOS"),
            Item::MainMenu => Words::new("MAIN MENU", "MENÚ PRINCIPAL"),
            Item::Quit => Words::new("QUIT", "SALIR"),
            Item::Set(field) => field.label(),
            Item::Speak(Language::English) => Words::same("ENGLISH"),
            Item::Speak(Language::Spanish) => Words::same("ESPA\u{d1}OL"),
            Item::Back => Words::new("BACK", "VOLVER"),
            Item::No => Words::same("NO"),
            Item::Yes => Words::new("YES", "SÍ"),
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
const GRAPHICS: [Item; 18] = [
    Item::Set(Field::Quality),
    Item::Set(Field::Shadows),
    Item::Set(Field::ShadowFilter),
    Item::Set(Field::ContactShadows),
    Item::Set(Field::NormalMaps),
    Item::Set(Field::Relief),
    Item::Set(Field::Specular),
    Item::Set(Field::RealSurfaces),
    Item::Set(Field::SmoothEdges),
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
const DISPLAY: [Item; 8] = [
    Item::Set(Field::Language),
    Item::Set(Field::Fullscreen),
    Item::Set(Field::ResolutionScale),
    Item::Set(Field::ViewWidth),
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
const LANGUAGES: [Item; 2] = [
    Item::Speak(Language::English),
    Item::Speak(Language::Spanish),
];
const CONFIRM: [Item; 2] = [Item::No, Item::Yes];
const END: [Item; 2] = [Item::Restart, Item::MainMenu];

impl Book for MineBook {
    type Page = Page;
    type Ending = Outcome;
    type Item = Item;

    fn items(view: View) -> &'static [Item] {
        match view {
            View::Title => &TITLE,
            View::Playing => &[],
            View::Pause => &PAUSE,
            View::Page(Page::Settings(tab)) => tab.items(),
            View::Page(Page::Controls | Page::Credits) => &BACK,
            View::Page(Page::Language) => &LANGUAGES,
            View::Page(Page::Confirm(_)) => &CONFIRM,
            View::End(_) => &END,
        }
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
