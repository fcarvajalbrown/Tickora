use std::cell::Cell;

use crate::bindings::Press;
use crate::canvas::Canvas;
use crate::list_page::Row;
use crate::nav::{Nav, nav, scrolled, stepped};
use crate::pacing::TICK_RATE;
use crate::paint::shadowed;
use crate::saves::Kept;
use crate::screens::{Hit, List, Look, clock};
use crate::settings::{Chosen, Field};
use crate::sheet::wrapped;
use crate::words::{self, Words};

pub const BY_HAND: &str = "hand";
pub const CHECKPOINT: &str = "checkpoint";
pub const CHECKPOINT_BEFORE: &str = "checkpoint_before";
pub const SAVES: [&str; 2] = [BY_HAND, CHECKPOINT];
const LOST: &str = "What is not saved will be lost.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    NewGame,
    Continue,
    Save,
    Load,
    Settings,
    Controls,
    Restart,
    MainMenu,
    Quit,
    Open(String),
    Back,
    No,
    Yes,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Situation {
    pub save_is_offered: bool,
    pub is_playing: bool,
    pub may_go_back_further: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    First,
    Saves,
    Settings,
    Ask(Pick),
}

#[derive(Debug)]
pub struct Front {
    pub settings: Chosen,
    pub notice: Option<String>,
    fields: &'static [Field],
    is_title: bool,
    page: Page,
    selected: usize,
    under: usize,
    scrolled: Cell<usize>,
    kept: Vec<Kept>,
    newest: Option<String>,
}

struct Offer {
    row: Row,
    pick: Pick,
}

fn offer(label: &str, pick: Pick, usable: bool) -> Offer {
    Offer {
        row: Row {
            label: label.to_string(),
            usable,
        },
        pick,
    }
}

fn described(kept: &Kept, words: &Words) -> Offer {
    let kind = if kept.name == CHECKPOINT {
        "Checkpoint"
    } else {
        "Saved by you"
    };
    let kind = words.of(kind);
    let state = match &kept.ticks {
        Ok(ticks) => {
            let played = clock(ticks / TICK_RATE as u64);
            words.filled(words::PLAYED, &[&played])
        }
        Err(_) => words.of("cannot be loaded").into_owned(),
    };
    let pick = Pick::Open(kept.name.clone());
    offer(&format!("{kind}, {state}"), pick, kept.ticks.is_ok())
}

impl Front {
    pub fn new(settings: Chosen, fields: &'static [Field]) -> Front {
        Front {
            settings,
            notice: None,
            fields,
            is_title: false,
            page: Page::First,
            selected: 0,
            under: 0,
            scrolled: Cell::default(),
            kept: Vec::new(),
            newest: None,
        }
    }

    fn turn_to(&mut self, page: Page) {
        self.under = self.selected;
        (self.page, self.selected, self.notice) = (page, 0, None);
        self.scrolled.set(0);
    }

    pub fn open(&mut self, kept: Vec<Kept>) {
        (self.is_title, self.kept, self.newest) = (false, kept, None);
        self.turn_to(Page::First);
    }

    pub fn open_title(&mut self, kept: Vec<Kept>, newest: Option<String>) {
        self.open(kept);
        (self.is_title, self.newest) = (true, newest);
    }

    pub fn close(&mut self) {
        self.is_title = false;
        self.turn_to(Page::First);
    }

    pub fn is_title(&self) -> bool {
        self.is_title
    }

    pub fn keep(&mut self, kept: Vec<Kept>) {
        self.kept = kept;
    }

    pub fn back(&mut self) -> bool {
        let was_deeper = self.page != Page::First;
        if was_deeper {
            (self.page, self.selected) = (Page::First, self.under);
        }
        self.notice = None;
        was_deeper || self.is_title
    }

    pub fn words(&self) -> &Words {
        self.settings.words()
    }

    fn fields(&self) -> Vec<Field> {
        let fields = self.fields.iter().copied();
        fields
            .filter(|field| self.settings.offers(*field))
            .collect()
    }

    fn offer(&self, label: &str, pick: Pick, usable: bool) -> Offer {
        offer(&self.words().of(label), pick, usable)
    }

    fn first_page(&self, now: Situation) -> Vec<Offer> {
        let offer = |label, pick, usable| self.offer(label, pick, usable);
        let load = offer("Load", Pick::Load, !self.kept.is_empty());
        let mut rows = Vec::new();
        if self.is_title {
            if self.newest.is_some() {
                rows.push(offer("Continue", Pick::Continue, true));
            }
            rows.push(offer("New game", Pick::NewGame, true));
            rows.push(load);
        } else {
            if now.may_go_back_further {
                let before = Pick::Open(CHECKPOINT_BEFORE.to_string());
                rows.push(offer("Go back further", before, true));
            }
            rows.push(offer("Continue", Pick::Continue, true));
            if now.save_is_offered && !now.may_go_back_further {
                rows.push(offer("Save", Pick::Save, now.is_playing));
            }
            rows.push(load);
        }
        rows.push(offer("Settings", Pick::Settings, true));
        rows.push(offer("Controls", Pick::Controls, true));
        if !self.is_title {
            rows.push(offer("Start again", Pick::Restart, true));
            rows.push(offer("Main menu", Pick::MainMenu, true));
        }
        rows.push(offer("Quit", Pick::Quit, true));
        rows
    }

    fn rows(&self, now: Situation) -> Vec<Offer> {
        let offer = |label, pick, usable| self.offer(label, pick, usable);
        let described = |kept| described(kept, self.words());
        let back = offer("Back", Pick::Back, true);
        match &self.page {
            Page::First => self.first_page(now),
            Page::Saves => self.kept.iter().map(described).chain([back]).collect(),
            Page::Settings => {
                let fields = self.fields().into_iter();
                let fields = fields.map(|field| offer(field.label(), Pick::Settings, true));
                fields.chain([back]).collect()
            }
            Page::Ask(_) => vec![offer("No", Pick::No, true), offer("Yes", Pick::Yes, true)],
        }
    }

    pub fn offers(&self, now: Situation) -> Vec<Pick> {
        self.rows(now).into_iter().map(|row| row.pick).collect()
    }

    fn picked(&mut self, now: Situation) -> Option<Pick> {
        let row = self.rows(now).into_iter().nth(self.selected)?;
        if !row.row.usable {
            if let Pick::Open(name) = &row.pick {
                let kept = self.kept.iter().find(|kept| kept.name == *name)?;
                self.notice = kept.ticks.clone().err();
            }
            return None;
        }
        self.notice = None;
        let is_lost = !self.is_title && now.is_playing;
        match row.pick {
            Pick::Load => self.turn_to(Page::Saves),
            Pick::Settings if self.page == Page::First => self.turn_to(Page::Settings),
            Pick::Settings => self.turn(1, false),
            Pick::Back | Pick::No => {
                self.back();
            }
            Pick::Restart | Pick::MainMenu | Pick::Quit if is_lost => {
                self.turn_to(Page::Ask(row.pick));
            }
            Pick::Yes => {
                if let Page::Ask(asked) = std::mem::take(&mut self.page) {
                    self.selected = self.under;
                    return Some(asked);
                }
            }
            Pick::Continue if self.is_title => return self.newest.clone().map(Pick::Open),
            other => return Some(other),
        }
        None
    }

    fn turn(&mut self, direction: i32, sliders_too: bool) {
        let field = self.fields().get(self.selected).copied();
        if let Some(field) = field.filter(|field| sliders_too || !field.is_slider()) {
            self.settings.turn(field, direction);
        }
    }

    pub fn hear(&mut self, press: Press, now: Situation) -> Option<Pick> {
        let rows = self.rows(now).len();
        match nav(press)? {
            up_or_down @ (Nav::Up | Nav::Down) => {
                self.selected = stepped(self.selected, up_or_down, rows);
            }
            Nav::Left if self.page == Page::Settings => self.turn(-1, true),
            Nav::Right if self.page == Page::Settings => self.turn(1, true),
            Nav::Left | Nav::Right => {}
            Nav::Pick => return self.picked(now),
            Nav::Back => {
                self.back();
            }
        }
        None
    }

    fn hit(&self, at: (f64, f64), size: (u32, u32), now: Situation) -> Option<Hit> {
        let mut dry = Canvas::dry(size.0, size.1).with(self.settings.letters());
        let hits = self.draw(&mut dry, &Look::PLAIN, "", now);
        hits.into_iter().find(|hit| hit.contains(at.0, at.1))
    }

    pub fn scroll(&mut self, nav: Nav, now: Situation) {
        let last = self.rows(now).len().saturating_sub(1);
        let next = scrolled(self.selected, nav);
        self.selected = next.min(last);
    }

    pub fn point(&mut self, at: (f64, f64), size: (u32, u32), now: Situation) {
        if let Some(hit) = self.hit(at, size, now) {
            self.selected = hit.index;
        }
    }

    pub fn click(&mut self, at: (f64, f64), size: (u32, u32), now: Situation) -> Option<Pick> {
        let hit = self.hit(at, size, now)?;
        self.selected = hit.index;
        match hit.step {
            Some(direction) => {
                self.turn(direction, true);
                None
            }
            None => self.picked(now),
        }
    }

    pub fn draw(&self, canvas: &mut Canvas, look: &Look, title: &str, now: Situation) -> Vec<Hit> {
        let metrics = canvas.metrics();
        let height = canvas.height as i32;
        let small = metrics.face(metrics.small);
        let room = canvas.width - 2 * metrics.margin as u32;
        let mut hits = Vec::new();
        canvas.veil([0, 0, 0, 85]);
        canvas.shade_left(0.75, 210.0);
        if self.page == Page::Settings {
            let heading = self.words().of("SETTINGS");
            look.heading(canvas, &metrics, &heading, height * 10 / 100);
            let fields = self.fields();
            let settings = &self.settings;
            return settings.draw(canvas, look, &fields, self.selected, &self.scrolled);
        }
        let (heading, top) = match &self.page {
            Page::First if self.is_title => (title, 38),
            Page::First => ("PAUSED", 23),
            Page::Saves => ("LOAD", 23),
            Page::Settings => ("SETTINGS", 24),
            Page::Ask(Pick::Quit) => ("QUIT THE GAME?", 52),
            Page::Ask(Pick::MainMenu) => ("LEAVE FOR THE MENU?", 52),
            Page::Ask(_) => ("START AGAIN?", 52),
        };
        let translated = self.words().of(heading);
        let heading = &*translated;
        if self.is_title && self.page == Page::First {
            let face = metrics.fitted(metrics.title, heading, metrics.title / 12, room);
            let at = (metrics.margin, height * 14 / 100);
            shadowed(canvas, face, heading, at, face.size / 12, look.text);
        } else {
            let y = if top > 50 { 30 } else { 9 };
            look.heading(canvas, &metrics, heading, height * y / 100);
        }
        let mut top = height * top / 100;
        if let Page::Ask(_) = &self.page {
            let y = height * 42 / 100;
            let lost = self.words().of(LOST);
            for (line, text) in (0..).zip(wrapped(small, &lost, room)) {
                let at = (metrics.margin, y + line * small.line as i32);
                shadowed(canvas, small, &text, at, 0, look.dim);
                top = top.max(at.1 + small.line as i32 * 3 / 2);
            }
        }
        let rows: Vec<Row> = self.rows(now).into_iter().map(|offer| offer.row).collect();
        let bottom = self.draw_notice(canvas, look);
        let list = List {
            span: (top, bottom),
            in_sight: rows.len(),
            scrolled: &self.scrolled,
        };
        look.rows(canvas, &metrics, &rows, self.selected, list, &mut hits);
        hits
    }

    fn draw_notice(&self, canvas: &mut Canvas, look: &Look) -> i32 {
        let metrics = canvas.metrics();
        let height = canvas.height as i32;
        let usual_bottom = height * 91 / 100;
        let Some(notice) = &self.notice else {
            return usual_bottom;
        };
        let notice = self.words().of(notice).into_owned();
        let room = canvas.width - 2 * metrics.margin as u32;
        let (left, y) = (metrics.margin, height * 93 / 100);
        if !metrics.letters.is_larger() {
            let (face, notice) = canvas.fitted(metrics.small, &notice, room);
            shadowed(canvas, face, &notice, (left, y), 0, look.text);
            return usual_bottom;
        }
        let face = metrics.face(metrics.small);
        let line = face.line as i32;
        let lines = wrapped(face, &notice, room);
        let top = y - line * (lines.len() as i32 - 1);
        for (row, text) in (0..).zip(&lines) {
            shadowed(canvas, face, text, (left, top + row * line), 0, look.text);
        }
        usual_bottom.min(top - line / 2)
    }
}

#[cfg(test)]
mod tests {
    use winit::keyboard::KeyCode;

    use super::*;
    use crate::options::Options;
    use crate::settings::ViewWidths;
    use crate::words::an_empty_and_a_long_language;

    const SIZE: (u32, u32) = (1280, 720);
    const PLAYING: Situation = Situation {
        save_is_offered: true,
        is_playing: true,
        may_go_back_further: false,
    };
    const ENDED: Situation = Situation {
        save_is_offered: true,
        is_playing: false,
        may_go_back_further: false,
    };
    const DOWN: KeyCode = KeyCode::ArrowDown;
    const ENTER: KeyCode = KeyCode::Enter;

    fn front() -> Front {
        let widths = ViewWidths {
            least: 60,
            usual: 78,
            most: 100,
        };
        Front::new(Chosen::open(&Options::default(), widths), &Field::ALL)
    }

    fn front_in(language: i32) -> Front {
        let mut front = front();
        let languages = an_empty_and_a_long_language();
        front.settings = front.settings.with_languages(languages);
        front.settings.turn(Field::Language, language);
        front
    }

    fn kept(name: &str) -> Kept {
        Kept {
            name: name.to_string(),
            ticks: Ok(3_660),
        }
    }

    fn keys(front: &mut Front, now: Situation, codes: &[KeyCode]) -> Option<Pick> {
        let mut pick = None;
        for code in codes {
            pick = front.hear(Press::Key(*code), now);
        }
        pick
    }

    #[test]
    fn the_title_goes_on_from_the_newest_save_and_begins_anew_without_one() {
        let mut front = front();
        front.open_title(Vec::new(), None);
        let offers = front.offers(PLAYING);
        assert_eq!(offers[0], Pick::NewGame);
        assert!(!offers.contains(&Pick::Continue) && !offers.contains(&Pick::Save));
        assert_eq!(keys(&mut front, PLAYING, &[ENTER]), Some(Pick::NewGame));
        assert_eq!(keys(&mut front, PLAYING, &[DOWN, ENTER]), None);
        front.open_title(vec![kept(BY_HAND)], Some(BY_HAND.to_string()));
        let pick = keys(&mut front, PLAYING, &[ENTER]);
        assert_eq!(pick, Some(Pick::Open(BY_HAND.to_string())));
        assert!(front.back());
        assert_eq!(
            keys(&mut front, PLAYING, &[KeyCode::ArrowUp, ENTER]),
            Some(Pick::Quit)
        );
    }

    #[test]
    fn a_dead_player_cannot_save_and_leaving_a_run_asks_once() {
        let mut front = front();
        front.open(Vec::new());
        assert_eq!(keys(&mut front, ENDED, &[DOWN, ENTER]), None);
        assert_eq!(keys(&mut front, PLAYING, &[ENTER]), Some(Pick::Save));
        front.open(Vec::new());
        assert_eq!(keys(&mut front, PLAYING, &[KeyCode::ArrowUp, ENTER]), None);
        assert_eq!(front.offers(PLAYING), [Pick::No, Pick::Yes]);
        assert_eq!(keys(&mut front, PLAYING, &[DOWN, ENTER]), Some(Pick::Quit));
        front.open(Vec::new());
        let quit = keys(&mut front, ENDED, &[KeyCode::ArrowUp, ENTER]);
        assert_eq!(quit, Some(Pick::Quit));
        assert!(!front.back());
    }

    #[test]
    fn going_back_further_is_the_first_row_only_when_it_is_offered() {
        let further = Situation {
            may_go_back_further: true,
            ..ENDED
        };
        let mut front = front();
        front.open(vec![kept(CHECKPOINT)]);
        let mut usual = front.offers(ENDED);
        usual.retain(|pick| *pick != Pick::Save);
        let offers = front.offers(further);
        let before = Pick::Open(CHECKPOINT_BEFORE.to_string());
        assert_eq!(offers[0], before);
        assert_eq!(offers[1..], usual);
        assert_eq!(keys(&mut front, further, &[ENTER]), Some(before));
        front.open_title(vec![kept(CHECKPOINT)], None);
        assert_eq!(front.offers(further)[0], Pick::NewGame);
    }

    #[test]
    fn keys_and_the_mouse_change_a_setting_on_its_page() {
        let mut front = front();
        front.open_title(Vec::new(), None);
        keys(
            &mut front,
            PLAYING,
            &[DOWN, DOWN, ENTER, KeyCode::ArrowLeft],
        );
        assert_eq!(front.settings.shown(Field::Volume), "9");
        assert_eq!(keys(&mut front, PLAYING, &[ENTER]), None);
        assert_eq!(front.settings.shown(Field::Volume), "9");
        let mut canvas = Canvas::new(SIZE.0, SIZE.1);
        let hits = front.draw(&mut canvas, &Look::PLAIN, "GAME", PLAYING);
        let less = hits
            .iter()
            .find(|hit| hit.index == 1 && hit.step == Some(-1));
        let from = less.unwrap().from;
        let at = (f64::from(from.0) + 2.0, f64::from(from.1) + 2.0);
        front.click(at, SIZE, PLAYING);
        assert_eq!(front.settings.shown(Field::Brightness), "-1");
        front.back();
        assert_eq!(front.offers(PLAYING)[front.selected], Pick::Settings);
    }

    #[test]
    fn every_page_stays_in_every_picture_and_every_row_can_be_clicked() {
        const FURTHER: Situation = Situation {
            may_go_back_further: true,
            ..PLAYING
        };
        const NOTICE: &str = "A long notice about what went wrong. ";
        let sizes = [(320, 240), (640, 360), (1280, 720), (720, 1280)];
        let in_languages = |language| sizes.map(|size| (language, size));
        for (language, (width, height)) in [0, 1, 2].into_iter().flat_map(in_languages) {
            for is_title in [true, false] {
                for page in [
                    Page::First,
                    Page::Saves,
                    Page::Settings,
                    Page::Ask(Pick::Quit),
                    Page::Ask(Pick::MainMenu),
                    Page::Ask(Pick::Restart),
                ] {
                    let mut front = front_in(language);
                    let saves = vec![kept(BY_HAND), kept(CHECKPOINT)];
                    front.open(saves);
                    front.newest = Some(BY_HAND.to_string());
                    (front.is_title, front.page) = (is_title, page);
                    front.notice = Some(NOTICE.repeat(6));
                    let mut canvas = Canvas::new(width, height);
                    let name = "THE LONG NAME OF A GAME";
                    let hits = front.draw(&mut canvas, &Look::PLAIN, name, FURTHER);
                    let place = format!("{language} {width}x{height} {is_title} {:?}", front.page);
                    let mut not_listed = front.words().not_listed();
                    not_listed.retain(|text| text != name && !text.starts_with(NOTICE));
                    assert_eq!(not_listed, [""; 0], "{place}");
                    assert_eq!(canvas.spilled, 0, "{place}");
                    for row in 0..front.rows(FURTHER).len() {
                        assert!(hits.iter().any(|hit| hit.index == row), "{place} {row}");
                    }
                }
            }
        }
    }
}
