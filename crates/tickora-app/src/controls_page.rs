use std::cell::Cell;
use std::ops::Range;

use winit::keyboard::KeyCode;

use crate::bindings::{Act, Controls, Press};
use crate::canvas::Canvas;
use crate::font::{Face, Letters};
use crate::nav::{Nav, scrolled};
use crate::pad::{Device, Names, PadButton};
use crate::paint::{DIM, Metrics, TEXT, centred, shadowed};
use crate::screens::{Look, rows_in_sight};
use crate::store::Stored;
use crate::words::{self, Words};

const EXTRA_ROWS: usize = 5;
const STEP: i32 = 5;
const SPEED_STEP: i32 = 10;
const ROWS_IN_SIGHT: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    Stay,
    Changed,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Row<A> {
    Act(A),
    Layout,
    DeadZone,
    LookSpeed,
    Defaults,
    Back,
}

#[derive(Debug, Default)]
pub struct ControlsPage {
    selected: usize,
    waiting: bool,
    notice: Option<String>,
    words: Words,
    letters: Letters,
    scrolled: Cell<usize>,
}

struct Layout {
    face: &'static Face,
    line: i32,
    top: i32,
    seen: Range<usize>,
}

fn rows<A: Act>() -> Vec<Row<A>> {
    let acts = A::ALL.iter().filter(|act| act.is_offered());
    let acts = acts.map(|act| Row::Act(*act));
    let rest: [Row<A>; EXTRA_ROWS] = [
        Row::Layout,
        Row::DeadZone,
        Row::LookSpeed,
        Row::Defaults,
        Row::Back,
    ];
    acts.chain(rest).collect()
}

impl ControlsPage {
    pub fn speaking(words: &Words, letters: Letters) -> ControlsPage {
        ControlsPage {
            words: words.clone(),
            letters,
            ..ControlsPage::default()
        }
    }

    pub fn is_waiting(&self) -> bool {
        self.waiting
    }

    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    fn row<A: Act>(&self) -> Row<A> {
        let rows = rows();
        rows[self.selected.min(rows.len() - 1)]
    }

    pub fn hear<A: Act>(&mut self, press: Press, controls: &mut Controls<A>) -> Said {
        if self.waiting {
            return self.give(press, controls);
        }
        match press {
            Press::Key(KeyCode::ArrowUp | KeyCode::KeyW) | Press::Pad(PadButton::Up) => {
                self.step::<A>(-1);
            }
            Press::Key(KeyCode::ArrowDown | KeyCode::KeyS) | Press::Pad(PadButton::Down) => {
                self.step::<A>(1);
            }
            Press::Key(KeyCode::ArrowLeft | KeyCode::KeyA) | Press::Pad(PadButton::Left) => {
                return self.turn(-1, controls);
            }
            Press::Key(KeyCode::ArrowRight | KeyCode::KeyD) | Press::Pad(PadButton::Right) => {
                return self.turn(1, controls);
            }
            Press::Key(KeyCode::Enter | KeyCode::Space) | Press::Pad(PadButton::South) => {
                return self.pick(controls);
            }
            Press::Key(KeyCode::Escape) | Press::Pad(PadButton::East | PadButton::Start) => {
                return Said::Back;
            }
            _ => {}
        }
        Said::Stay
    }

    fn give<A: Act>(&mut self, press: Press, controls: &mut Controls<A>) -> Said {
        self.waiting = false;
        self.notice = None;
        if matches!(
            press,
            Press::Key(KeyCode::Escape) | Press::Pad(PadButton::Start)
        ) {
            return Said::Stay;
        }
        let Row::Act(act) = self.row() else {
            return Said::Stay;
        };
        match controls.change(act, press) {
            Ok(loser) => {
                self.notice = loser.map(|loser| {
                    let shown = press.shown(Names::Xbox);
                    let label = self.words.of(loser.label());
                    self.words.filled(words::NO_LONGER_DOES, &[&shown, &label])
                });
                Said::Changed
            }
            Err(reason) => {
                self.notice = Some(self.words.of(&reason).into_owned());
                Said::Stay
            }
        }
    }

    fn step<A: Act>(&mut self, by: i32) {
        let count = rows::<A>().len() as i32;
        self.selected = (self.selected as i32 + by).rem_euclid(count) as usize;
        self.notice = None;
    }

    fn turn<A: Act>(&mut self, by: i32, controls: &mut Controls<A>) -> Said {
        let before = controls.clone();
        let changed = |value: u32, step: i32| (value as i32 + by * step).max(0).to_string();
        match self.row::<A>() {
            Row::Layout => {
                let count = A::LAYOUTS.len() as i32;
                let next = controls.layout().map_or(0, |now| now as i32 + by);
                if count > 0 {
                    controls.lay_out(next.rem_euclid(count) as usize);
                }
            }
            Row::DeadZone => {
                controls.read("stick_dead_zone", &changed(controls.dead_zone, STEP));
            }
            Row::LookSpeed => {
                controls.read(
                    "stick_look_speed",
                    &changed(controls.look_speed, SPEED_STEP),
                );
            }
            Row::Act(_) | Row::Defaults | Row::Back => {}
        }
        if *controls == before {
            Said::Stay
        } else {
            Said::Changed
        }
    }

    fn pick<A: Act>(&mut self, controls: &mut Controls<A>) -> Said {
        match self.row::<A>() {
            Row::Act(_) => {
                self.waiting = true;
                self.notice = None;
                Said::Stay
            }
            Row::Defaults => {
                *controls = Controls::default();
                Said::Changed
            }
            Row::Back => Said::Back,
            Row::Layout | Row::DeadZone | Row::LookSpeed => self.turn(1, controls),
        }
    }

    fn layout<A: Act>(&self, metrics: &Metrics) -> Layout {
        let height = metrics.height as i32;
        let rows = rows::<A>().len();
        let room = height * 70 / 100;
        let usual_line = |face: &Face| (face.line as i32 * 5 / 4).min(room / rows as i32);
        let least = metrics.usual().small;
        let face = metrics.between((least, metrics.small), |face| {
            room / usual_line(face).max(face.line as i32) >= ROWS_IN_SIGHT.min(rows as i32)
        });
        let (line, seen) = if metrics.letters.is_larger() {
            let line = usual_line(face).max(face.line as i32);
            let fits = usize::try_from(room / line).unwrap_or(0);
            let seen = rows_in_sight(rows, fits, self.selected, &self.scrolled);
            (line, seen)
        } else {
            (usual_line(face), 0..rows)
        };
        let whole = seen.len() as i32 * line;
        Layout {
            face,
            line,
            top: ((height - whole) / 2).max(height * 17 / 100),
            seen,
        }
    }

    fn row_at<A: Act>(&self, y: f64, size: (u32, u32)) -> Option<usize> {
        let layout = self.layout::<A>(&Metrics::of(size, self.letters));
        let inside = y - f64::from(layout.top);
        let row = (inside / f64::from(layout.line.max(1))).floor();
        let row = (row >= 0.0).then_some(layout.seen.start + row as usize)?;
        layout.seen.contains(&row).then_some(row)
    }

    pub fn point<A: Act>(&mut self, y: f64, size: (u32, u32)) {
        if let (false, Some(row)) = (self.waiting, self.row_at::<A>(y, size)) {
            self.selected = row;
        }
    }

    pub fn scroll<A: Act>(&mut self, nav: Nav) {
        if !self.waiting {
            let last = rows::<A>().len() - 1;
            self.selected = scrolled(self.selected, nav).min(last);
        }
    }

    pub fn click<A: Act>(&mut self, y: f64, size: (u32, u32), controls: &mut Controls<A>) -> Said {
        let Some(row) = self.row_at::<A>(y, size) else {
            return Said::Stay;
        };
        self.selected = row;
        self.pick(controls)
    }

    pub fn draw<A: Act>(&self, canvas: &mut Canvas, controls: &Controls<A>, device: Device) {
        let metrics = canvas.metrics();
        let layout = self.layout::<A>(&metrics);
        let small = layout.face;
        let names = match device {
            Device::Pad(names) => names,
            Device::Keys => Names::Xbox,
        };
        let (width, height) = (canvas.width as i32, canvas.height as i32);
        let word = |text: &str| self.words.of(text).into_owned();
        let margins = canvas.width * 9 / 10;
        let (heading, title) = canvas.fitted(metrics.heading, &word("CONTROLS"), margins);
        centred(canvas, heading, &title, height / 12, 0, TEXT);
        let from = (layout.top, layout.line);
        let look = Look::PLAIN;
        look.scroll_bar(canvas, &metrics, from, rows::<A>().len(), &layout.seen);
        let columns = if metrics.letters.is_larger() {
            [width * 8 / 100, width * 46 / 100, width * 70 / 100]
        } else {
            [width / 5, width / 2, width * 7 / 10]
        };
        let gap = small.size as i32 / 2;
        let shown = rows::<A>().into_iter().enumerate();
        let shown = shown.filter(|(place, _)| layout.seen.contains(place));
        for (place, row) in shown {
            let selected = place == self.selected;
            let words: [String; 3] = match row {
                Row::Act(act) if selected && self.waiting => [
                    word(act.label()),
                    word("press a key or button"),
                    String::new(),
                ],
                Row::Act(act) => [
                    word(act.label()),
                    controls.shown_in(act, Device::Keys, &self.words),
                    controls.shown_in(act, Device::Pad(names), &self.words),
                ],
                Row::Layout => {
                    let layout = controls.layout().map(|layout| A::LAYOUTS[layout].0);
                    let layout = layout.unwrap_or("Your own");
                    [word("Controller layout"), String::new(), word(layout)]
                }
                Row::DeadZone => {
                    let zone = format!("{}%", controls.dead_zone);
                    [word("Stick dead zone"), String::new(), zone]
                }
                Row::LookSpeed => {
                    let speed = controls.look_speed.to_string();
                    let speed = self.words.filled(words::DEGREES_A_SECOND, &[&speed]);
                    [word("Stick look speed"), String::new(), speed]
                }
                Row::Defaults => [word("Back to the defaults"), String::new(), String::new()],
                Row::Back => [word("Back"), String::new(), String::new()],
            };
            let color = if selected { TEXT } else { DIM };
            let y = layout.top + (place - layout.seen.start) as i32 * layout.line;
            for (column, text) in words.iter().enumerate() {
                let mut after = (column + 1..3).filter(|after| !words[*after].is_empty());
                let end = after
                    .next()
                    .map_or(width * 97 / 100, |after| columns[after] - gap);
                let room = u32::try_from(end - columns[column]).unwrap_or(0);
                let (face, text) = canvas.fitted(small.size, text, room);
                shadowed(canvas, face, &text, (columns[column], y), 0, color);
            }
            if selected {
                let x = columns[0] - small.width(">  ", 0) as i32;
                shadowed(canvas, small, ">", (x, y), 0, color);
            }
        }
        if let Some(notice) = &self.notice {
            let (face, notice) = canvas.fitted(small.size, notice, margins);
            centred(canvas, face, &notice, height * 9 / 10, 0, TEXT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::tests::Deed;
    use crate::words::an_empty_and_a_long_language;

    const SIZE: (u32, u32) = (1280, 720);

    fn key(page: &mut ControlsPage, controls: &mut Controls<Deed>, code: KeyCode) -> Said {
        page.hear(Press::Key(code), controls)
    }

    #[test]
    fn an_action_takes_the_next_key_or_button_and_the_page_says_who_lost_it() {
        let (mut page, mut controls) = (ControlsPage::default(), Controls::<Deed>::default());
        key(&mut page, &mut controls, KeyCode::ArrowDown);
        key(&mut page, &mut controls, KeyCode::Enter);
        assert!(page.is_waiting());
        assert_eq!(key(&mut page, &mut controls, KeyCode::KeyE), Said::Changed);
        assert_eq!(page.notice(), Some("E no longer does: Use"));
        assert_eq!(controls.act(Press::Key(KeyCode::KeyE)), Some(Deed::Run));
        page.hear(Press::Pad(PadButton::South), &mut controls);
        let north = Press::Pad(PadButton::North);
        assert_eq!(page.hear(north, &mut controls), Said::Changed);
        assert_eq!(controls.act(north), Some(Deed::Run));
        key(&mut page, &mut controls, KeyCode::Enter);
        let before = controls.clone();
        assert_eq!(key(&mut page, &mut controls, KeyCode::Escape), Said::Stay);
        assert!(!page.is_waiting() && controls == before);
        assert_eq!(key(&mut page, &mut controls, KeyCode::Escape), Said::Back);
    }

    #[test]
    fn layouts_dead_zone_and_defaults_are_changed_on_the_page() {
        let (mut page, mut controls) = (ControlsPage::default(), Controls::<Deed>::default());
        (0..3).for_each(|_| page.step::<Deed>(1));
        assert_eq!(
            page.hear(Press::Pad(PadButton::Right), &mut controls),
            Said::Changed
        );
        assert_eq!(controls.layout(), Some(1));
        page.step::<Deed>(1);
        (0..40).for_each(|_| {
            key(&mut page, &mut controls, KeyCode::ArrowLeft);
        });
        assert_eq!(controls.dead_zone, 0);
        assert_eq!(
            key(&mut page, &mut controls, KeyCode::ArrowLeft),
            Said::Stay
        );
        (0..2).for_each(|_| page.step::<Deed>(1));
        assert_eq!(key(&mut page, &mut controls, KeyCode::Enter), Said::Changed);
        assert_eq!(controls, Controls::default());
    }

    #[test]
    fn every_word_of_the_page_is_listed() {
        let words = Words::new(&an_empty_and_a_long_language(), 1);
        let mut controls = Controls::<Deed>::default();
        let mut page = ControlsPage::speaking(&words, Letters::default());
        let mut canvas = Canvas::new(SIZE.0, SIZE.1);
        page.draw(&mut canvas, &controls, Device::Keys);
        key(&mut page, &mut controls, KeyCode::Enter);
        page.draw(&mut canvas, &controls, Device::Keys);
        let run = Press::Key(KeyCode::ShiftLeft);
        assert_eq!(page.hear(run, &mut controls), Said::Changed);
        page.draw(&mut canvas, &controls, Device::Keys);
        let mut not_listed = words.not_listed();
        let of_the_game = ["Run", "Lamp", "Face buttons"];
        not_listed.retain(|text| !of_the_game.contains(&text.as_str()));
        assert_eq!(not_listed, [""; 0]);
        assert!(page.notice().is_some());
    }

    #[test]
    fn every_row_is_on_the_screen_and_a_click_picks_it() {
        let (mut page, mut controls) = (ControlsPage::default(), Controls::<Deed>::default());
        for size in [SIZE, (640, 360), (3840, 2160)] {
            let mut canvas = Canvas::new(size.0, size.1);
            page.draw(&mut canvas, &controls, Device::Keys);
            assert!(canvas.spilled == 0 && !canvas.rects.is_empty(), "{size:?}");
        }
        let layout = page.layout::<Deed>(&Metrics::new(SIZE.0, SIZE.1));
        let y = f64::from(layout.top + 7 * layout.line) + 2.0;
        assert_eq!(page.click(y, SIZE, &mut controls), Said::Back);
        assert_eq!(page.click(1.0, SIZE, &mut controls), Said::Stay);
    }
}
