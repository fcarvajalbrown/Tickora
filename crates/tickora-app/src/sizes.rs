use std::time::Instant;

use winit::keyboard::KeyCode;

use crate::bindings::Press;
use crate::bindings::tests::Deed;
use crate::canvas::Canvas;
use crate::controls_page::ControlsPage;
use crate::font::{self, Font, Letters, a_font_with_many_letters};
use crate::front::{BY_HAND, CHECKPOINT, Front, Situation};
use crate::journal_page::JournalPage;
use crate::nav::Nav;
use crate::options::Options;
use crate::pack_page::{Carried, Contents, PackPage};
use crate::pad::Device;
use crate::pictures::FONT_WITH_MANY_LETTERS;
use crate::saves::Kept;
use crate::screens::Look;
use crate::settings::{Chosen, Field, TEXT_SIZES, ViewWidths};
use crate::sheet::{Letter, Reader};
use crate::words::{Words, an_empty_and_a_long_language};
use crate::{Controls, Language};

const SCREENS: [(u32, u32); 2] = [(1280, 720), (1920, 1080)];
const PLAYING: Situation = Situation {
    save_is_offered: true,
    is_playing: true,
    may_go_back_further: false,
};
const NOTICE: &str =
    "This save is from before the level or the game was changed, so it cannot be loaded.";

fn spanish() -> Language {
    let file = include_str!("../../../templates/starter/languages/es.json");
    let rows = file.lines().filter_map(|row| {
        let (text, words) = row.trim().trim_end_matches(',').split_once("\": \"")?;
        let words = words.strip_suffix('"')?;
        Some((text.strip_prefix('"')?.to_string(), words.to_string()))
    });
    Language {
        code: "es".to_string(),
        name: "Espa\u{f1}ol".to_string(),
        words: rows.collect(),
    }
}

fn languages() -> Vec<Language> {
    let mut languages = an_empty_and_a_long_language();
    languages.truncate(1);
    languages.push(spanish());
    languages
}

fn fonts() -> [&'static Font; 2] {
    [Font::built_in(), a_font_with_many_letters()]
}

fn on_every_screen(what: &str, letters: Letters, draw: impl Fn(&mut Canvas)) {
    for (width, height) in SCREENS {
        let mut canvas = Canvas::new(width, height).with(letters);
        draw(&mut canvas);
        let told = format!("{what} at {width}x{height}: {letters:?}");
        assert!(!canvas.rects.is_empty(), "{told}");
        assert_eq!((canvas.cut, canvas.spilled), (0, 0), "{told}");
    }
}

fn every_way(mut then: impl FnMut(Letters, &Words)) {
    for font in fonts() {
        for steps in 0..TEXT_SIZES.len() {
            for language in 0..2 {
                let words = Words::new(&languages(), language);
                then(Letters::new(font, steps), &words);
            }
        }
    }
}

#[test]
fn no_menu_is_cut_off_at_any_text_size() {
    let widths = ViewWidths {
        least: 60,
        usual: 78,
        most: 100,
    };
    let kept = |name: &str| Kept {
        name: name.to_string(),
        ticks: Ok(3_660),
    };
    for font in fonts() {
        let settings = Chosen::open(&Options::default(), widths);
        let settings = settings.with_languages(languages()).with_font(font);
        let mut front = Front::new(settings, &Field::ALL);
        for (steps, language) in (0..TEXT_SIZES.len()).flat_map(|it| [(it, 0), (it, 1)]) {
            let is_first = (steps, language) == (0, 0);
            front.settings.turn(Field::Language, i32::from(!is_first));
            if language == 0 && steps > 0 {
                front.settings.turn(Field::TextSize, 1);
            }
            let letters = front.settings.letters();
            assert_eq!(letters, Letters::new(font, steps));
            let shows = |front: &Front, what: &str| {
                on_every_screen(what, letters, |canvas| {
                    front.draw(canvas, &Look::PLAIN, "THE DROWNED CHAPEL", PLAYING);
                });
            };
            let saves = || vec![kept(BY_HAND), kept(CHECKPOINT)];
            front.open_title(saves(), Some(BY_HAND.to_string()));
            shows(&front, "the title");
            front.open(saves());
            shows(&front, "the pause");
            for (downs, what) in [(2, "the saves"), (3, "the settings"), (7, "the question")] {
                front.open(saves());
                for _ in 0..downs {
                    front.hear(Press::Key(KeyCode::ArrowDown), PLAYING);
                }
                front.hear(Press::Key(KeyCode::Enter), PLAYING);
                for _ in 0..=Field::ALL.len() {
                    shows(&front, what);
                    front.hear(Press::Key(KeyCode::ArrowDown), PLAYING);
                }
            }
            front.open(saves());
            front.notice = Some(NOTICE.to_string());
            shows(&front, "a long notice");
        }
    }
}

#[test]
fn the_controls_are_not_cut_off_at_any_text_size() {
    let controls = Controls::<Deed>::default();
    every_way(|letters, words| {
        let mut page = ControlsPage::speaking(words, letters);
        for _ in 0..8 {
            on_every_screen("the controls", letters, |canvas| {
                page.draw(canvas, &controls, Device::Keys);
            });
            page.scroll::<Deed>(Nav::Down);
        }
    });
}

#[test]
fn pack_and_journal_are_not_cut_off_at_any_text_size() {
    let carried = |label: &str| Carried {
        label: label.to_string(),
        count: 2,
        about: "Enough to light one lamp again.".to_string(),
        can_use: true,
        can_drop: true,
        goes_with: Vec::new(),
    };
    let contents = Contents {
        rows: ["flask of oil", "empty flask"].map(carried).to_vec(),
        keys: vec!["door key".to_string()],
    };
    let titles: Vec<String> = (0..9).map(|page| format!("Page {page}")).collect();
    let message = Some("That is of no use by itself.");
    every_way(|letters, words| {
        let (mut pack, mut journal) = (PackPage::default(), JournalPage::default());
        pack.speak(words, letters);
        journal.speak(words, letters);
        on_every_screen("the pack", letters, |canvas| {
            pack.draw(canvas, &Look::PLAIN, &contents, message);
        });
        on_every_screen("the journal", letters, |canvas| {
            journal.draw(canvas, &Look::PLAIN, &titles);
        });
    });
}

#[test]
fn every_line_of_a_note_is_reached_at_any_text_size() {
    let text = "The water came up through the floor in the night, and nobody rang the bell.";
    let text = vec![text.to_string(); 6];
    every_way(|letters, words| {
        let letter = Letter {
            title: "Note",
            text: &text,
            letters,
        };
        for size in SCREENS {
            let mut reader = Reader::default();
            let mut before = None;
            while before != Some(reader) {
                before = Some(reader);
                on_every_screen("a note", letters, |canvas| {
                    reader.draw(canvas, &letter, "E", words);
                });
                reader.scroll(1, &letter, size);
            }
        }
    });
}

#[test]
#[ignore = "a measurement"]
fn what_letters_cost() {
    const TIMES: u32 = 200;
    let text = "The water came up through the floor in the night, and nobody rang the bell.";
    let text = vec![text.to_string(); 12];
    let began = Instant::now();
    let font = Font::read(FONT_WITH_MANY_LETTERS.to_vec()).unwrap();
    println!("reading the font: {:?}", began.elapsed());
    for (name, font) in [("built in", Font::built_in()), ("Inter", font)] {
        for steps in [0, TEXT_SIZES.len() - 1] {
            let letters = Letters::new(font, steps);
            let letter = Letter {
                title: "Note",
                text: &text,
                letters,
            };
            let page = || {
                let mut canvas = Canvas::new(1920, 1080).with(letters);
                Reader::default().draw(&mut canvas, &letter, "E", &Words::default());
                canvas.rects.len()
            };
            let began = Instant::now();
            let rects = page();
            let first = began.elapsed();
            let began = Instant::now();
            for _ in 0..TIMES {
                assert_eq!(page(), rects);
            }
            let each = began.elapsed() / TIMES;
            println!("{name}, {steps} steps: first {first:?}, then {each:?}, {rects} rectangles");
        }
    }
    let alphabet: String = (' '..='\u{4ff}').filter(|it| font.has(*it)).collect();
    let mut canvas = Canvas::new(1920, 1080);
    let began = Instant::now();
    for size in font::faces().iter().map(|face| face.size) {
        font.face(size)
            .draw(&mut canvas, &alphabet, (0, 0), 0, [255; 4]);
    }
    let (letters, bytes) = font.kept();
    println!(
        "{letters} pictures of {} letters in 14 sizes: {bytes} bytes, {:?}",
        alphabet.chars().count(),
        began.elapsed()
    );
}
