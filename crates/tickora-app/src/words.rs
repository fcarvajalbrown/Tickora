use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

use crate::font::Font;
use crate::report::note;
use crate::sheet::NEW_PAGE;

pub const PLAYED: &str = "{1} played";
pub const TOGETHER_WITH: &str = "{1} and ...";
pub const SHEET_OF: &str = "{1} of {2}";
pub const DEGREES_A_SECOND: &str = "{1} degrees a second";
pub const NO_LONGER_DOES: &str = "{1} no longer does: {2}";
pub const PROGRESS_KEPT: &str = "The game was updated. Your progress was kept.";
const FILLED_BY_THE_ENGINE: [&str; 5] = [
    PLAYED,
    TOGETHER_WITH,
    SHEET_OF,
    DEGREES_A_SECOND,
    NO_LONGER_DOES,
];

pub const SHOWN: &[&str] = &[
    PLAYED,
    TOGETHER_WITH,
    SHEET_OF,
    DEGREES_A_SECOND,
    NO_LONGER_DOES,
    PROGRESS_KEPT,
    "{1} opens the menu and cannot be changed.",
    "(more below)",
    "All",
    "Back",
    "Back to the defaults",
    "Brightness",
    "CONTROLS",
    "Checkpoint",
    "Close",
    "Colour-blind mode",
    "Combine",
    "Continue",
    "Controller layout",
    "Controls",
    "Deuteranopia",
    "Drop",
    "Effects",
    "Frame limit",
    "Fullscreen",
    "Go back further",
    "Half",
    "Head movement",
    "Headphones",
    "Hold to crouch",
    "Invert Y",
    "JOURNAL",
    "LEAVE FOR THE MENU?",
    "LOAD",
    "Language",
    "Load",
    "Main menu",
    "Mirrors",
    "Mouse sensitivity",
    "Music",
    "New game",
    "No",
    "Nothing yet.",
    "Nothing.",
    "Off",
    "On",
    "PACK",
    "PAUSED",
    "Particles",
    "Protanopia",
    "QUIT THE GAME?",
    "Quit",
    "Read",
    "SETTINGS",
    "START AGAIN?",
    "Save",
    "Saved by you",
    "Settings",
    "Speech",
    "Speech and sounds",
    "Start again",
    "Stick dead zone",
    "Stick look speed",
    "Subtitles",
    "Text size",
    "Tritanopia",
    "Use",
    "VSync",
    "Voices",
    "Volume",
    "What is not saved will be lost.",
    "Width of the view",
    "Yes",
    "Your own",
    "cannot be loaded",
    "clear",
    "close",
    "faint",
    "not set",
    "press a key or button",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Language {
    pub code: String,
    pub name: String,
    pub words: BTreeMap<String, String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Book {
    words: BTreeMap<String, String>,
    patterns: Vec<String>,
}

#[derive(Debug, Default)]
struct Spoken {
    chosen: Book,
    first: Book,
    lacking: Option<String>,
    missed: Mutex<BTreeSet<String>>,
}

#[derive(Clone, Debug, Default)]
pub struct Words(Arc<Spoken>);

impl PartialEq for Words {
    fn eq(&self, other: &Words) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
            || (&self.0.chosen, &self.0.first) == (&other.0.chosen, &other.0.first)
    }
}

impl Eq for Words {}

fn slot(text: &str) -> Option<(&str, usize, &str)> {
    text.match_indices('{').find_map(|(at, _)| {
        let inside = &text[at + 1..];
        let number = inside.chars().next()?.to_digit(10).filter(|it| *it > 0)?;
        let after = inside[1..].strip_prefix('}')?;
        Some((&text[..at], number as usize, after))
    })
}

fn captured<'a>(mut pattern: &str, text: &'a str) -> Option<Vec<(usize, &'a str)>> {
    let mut rest = text;
    let mut found = Vec::new();
    while let Some((before, number, after)) = slot(pattern) {
        rest = rest.strip_prefix(before)?;
        let end = match slot(after) {
            Some((next, _, _)) => rest.find(next)?,
            None => rest.strip_suffix(after)?.len(),
        };
        if end == 0 {
            return None;
        }
        found.push((number, &rest[..end]));
        (rest, pattern) = (&rest[end..], after);
    }
    (rest == pattern).then_some(found)
}

fn put(pattern: &str, value: impl Fn(usize) -> String) -> String {
    let mut whole = String::new();
    let mut rest = pattern;
    while let Some((before, number, after)) = slot(rest) {
        whole += before;
        whole += &value(number);
        rest = after;
    }
    whole + rest
}

impl Book {
    fn new(words: &BTreeMap<String, String>) -> Book {
        let is_open =
            |text: &&String| slot(text).is_some() && !FILLED_BY_THE_ENGINE.contains(&text.as_str());
        let mut patterns: Vec<String> = words.keys().filter(is_open).cloned().collect();
        patterns.sort_by_key(|pattern| Reverse(pattern.len()));
        Book {
            words: words.clone(),
            patterns,
        }
    }

    fn get(&self, text: &str) -> Option<&str> {
        self.words.get(text).map(String::as_str)
    }

    fn fitted(&self, text: &str, single: impl Fn(&str) -> String) -> Option<String> {
        self.patterns.iter().find_map(|pattern| {
            let found = captured(pattern, text)?;
            let value = |number: usize| {
                let part = found.iter().find(|(known, _)| *known == number);
                part.map_or(String::new(), |(_, part)| single(part))
            };
            Some(put(self.get(pattern)?, value))
        })
    }
}

impl Words {
    pub fn new(languages: &[Language], chosen: usize) -> Words {
        let book = |at: usize| {
            let language = languages.get(at);
            language.map_or_else(Book::default, |language| Book::new(&language.words))
        };
        let lacking = languages.get(chosen).filter(|_| chosen > 0);
        Words(Arc::new(Spoken {
            chosen: book(chosen),
            first: if chosen > 0 { book(0) } else { Book::default() },
            lacking: lacking.map(|language| language.name.clone()),
            missed: Mutex::default(),
        }))
    }

    fn miss(&self, text: &str) {
        let Some(language) = &self.0.lacking else {
            return;
        };
        let missed = self.0.missed.lock();
        let mut missed = missed.unwrap_or_else(PoisonError::into_inner);
        if !missed.contains(text) {
            missed.insert(text.to_string());
            note(format!("{language} has no words for {text:?}"));
        }
    }

    pub fn missed(&self) -> Vec<String> {
        let missed = self.0.missed.lock();
        let missed = missed.unwrap_or_else(PoisonError::into_inner);
        missed.iter().cloned().collect()
    }

    fn single(&self, text: &str) -> String {
        let Spoken { chosen, first, .. } = &*self.0;
        let found = chosen.get(text).or_else(|| first.get(text));
        found.unwrap_or(text).to_string()
    }

    pub fn of<'a>(&'a self, text: &'a str) -> Cow<'a, str> {
        if text.trim().is_empty() || text.trim() == NEW_PAGE {
            return Cow::Borrowed(text);
        }
        let find = |book: &'a Book| {
            let whole = book.get(text).map(Cow::Borrowed);
            whole.or_else(|| Some(Cow::Owned(book.fitted(text, |part| self.single(part))?)))
        };
        find(&self.0.chosen).unwrap_or_else(|| {
            self.miss(text);
            find(&self.0.first).unwrap_or(Cow::Borrowed(text))
        })
    }

    pub fn filled(&self, pattern: &str, values: &[&str]) -> String {
        let Spoken { chosen, first, .. } = &*self.0;
        let own = chosen.get(pattern).or_else(|| {
            self.miss(pattern);
            first.get(pattern)
        });
        put(own.unwrap_or(pattern), |number| {
            values
                .get(number - 1)
                .map_or("", |value| *value)
                .to_string()
        })
    }

    #[cfg(test)]
    pub(crate) fn not_listed(&self) -> Vec<String> {
        let mut missed = self.missed();
        missed.retain(|text| !SHOWN.contains(&text.as_str()));
        missed
    }
}

pub fn letters_without_a_picture(language: &Language, font: &Font) -> Vec<String> {
    let words = language.words.values().chain([&language.name]);
    let told = words.filter_map(|words| {
        let letter = words.chars().find(|letter| !font.has(*letter))?;
        Some(format!(
            "{}: the font has no {letter:?}, so {words:?} is shown with a question mark",
            language.name
        ))
    });
    told.collect()
}

#[cfg(test)]
pub(crate) fn an_empty_and_a_long_language() -> Vec<Language> {
    let named = |code: &str, words: BTreeMap<String, String>| Language {
        code: code.to_string(),
        name: format!("The language {code}"),
        words,
    };
    let twice = |text: &&str| (text.to_string(), format!("{text} {text}"));
    vec![
        named("en", BTreeMap::new()),
        named("empty", BTreeMap::new()),
        named("long", SHOWN.iter().map(twice).collect()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::a_font_with_many_letters;

    const GREEK: &[(&str, &str)] = &[("a", "\u{3b1}")];

    fn language(name: &str, words: &[(&str, &str)]) -> Language {
        let words = words.iter();
        Language {
            code: name.to_lowercase(),
            name: name.to_string(),
            words: words.map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        }
    }

    fn two() -> [Language; 2] {
        [
            language("English", &[("letter.old", "Burn this."), ("lost", "Gone")]),
            language(
                "Spanish",
                &[
                    ("letter.old", "Quema esto."),
                    ("door key", "llave de la puerta"),
                    ("take the {1}", "tomar: {1}"),
                    ("take the {1} of {2}", "tomar de {2}: {1}"),
                    ("take the old lamp", "tomar la l\u{e1}mpara vieja"),
                    (SHEET_OF, "{1} de {2}"),
                ],
            ),
        ]
    }

    #[test]
    fn the_chosen_language_comes_first_and_then_the_first_one_and_then_the_text() {
        let languages = two();
        let words = Words::new(&languages, 1);
        assert_eq!(words.of("letter.old"), "Quema esto.");
        assert_eq!(words.of("lost"), "Gone");
        assert_eq!(words.of("Nobody wrote this"), "Nobody wrote this");
        assert_eq!(words.missed(), ["Nobody wrote this", "lost"]);
        let words = Words::new(&languages, 0);
        assert_eq!(words.of("letter.old"), "Burn this.");
        assert_eq!(words.of("door key"), "door key");
        assert_eq!(words.missed(), [""; 0]);
        assert_eq!(Words::default().of("door key"), "door key");
        assert_eq!(Words::new(&[], 3).of("door key"), "door key");
    }

    #[test]
    fn a_text_with_a_place_for_another_fits_and_the_longest_one_wins() {
        let words = Words::new(&two(), 1);
        assert_eq!(words.of("take the door key"), "tomar: llave de la puerta");
        assert_eq!(words.of("take the old lamp"), "tomar la l\u{e1}mpara vieja");
        assert_eq!(words.of("take the oil of Ana"), "tomar de Ana: oil");
        assert_eq!(words.of("take the "), "take the ");
        assert_eq!(words.of("one of us"), "one of us");
        assert_eq!(words.filled(SHEET_OF, &["2", "{1}"]), "2 de {1}");
        assert_eq!(words.filled("{1} left", &["2"]), "2 left");
    }

    #[test]
    fn an_empty_text_and_a_new_page_are_never_missed() {
        let words = Words::new(&two(), 1);
        for text in ["", "  ", NEW_PAGE] {
            assert_eq!(words.of(text), text);
        }
        assert_eq!(words.missed(), [""; 0]);
    }

    #[test]
    fn a_letter_the_font_lacks_is_named() {
        let told = letters_without_a_picture(&language("Greek", GREEK), Font::built_in());
        assert_eq!(told.len(), 1);
        assert!(told[0].contains('\u{3b1}'), "{told:?}");
        assert!(letters_without_a_picture(&two()[1], Font::built_in()).is_empty());
        let font = a_font_with_many_letters();
        assert!(letters_without_a_picture(&language("Greek", GREEK), font).is_empty());
    }
}
