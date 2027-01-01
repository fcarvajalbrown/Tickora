use std::collections::BTreeSet;
use std::fmt;
use std::sync::{Mutex, PoisonError};

pub const LONGEST_LINE: usize = 200;
pub const MARK: &str = "tickora developer console";
pub const IS_BUILT_IN: bool = is_built_in(option_env!("TICKORA_CONSOLE"));

static KNOWN: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());

const fn is_built_in(said: Option<&str>) -> bool {
    match said {
        Some(said) => !matches!(said.as_bytes(), b"off"),
        None => true,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Line(&'static str);

impl Line {
    pub fn new(text: &str) -> Option<Line> {
        let text = text.trim();
        let is_good = !text.is_empty()
            && text.len() <= LONGEST_LINE
            && !text.contains(|letter: char| letter.is_control());
        if !IS_BUILT_IN || !is_good {
            return None;
        }
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(line) = known.get(text) {
            return Some(Line(line));
        }
        let kept: &'static str = Box::leak(text.to_string().into_boxed_str());
        known.insert(kept);
        Some(Line(kept))
    }

    pub fn text(self) -> &'static str {
        self.0
    }

    pub fn words(self) -> Vec<String> {
        words(self.0)
    }
}

impl fmt::Debug for Line {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "Line({:?})", self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub name: String,
    pub takes: String,
    pub about: String,
}

pub struct Order<G: 'static> {
    pub name: &'static str,
    pub takes: &'static str,
    pub about: &'static str,
    pub run: fn(&mut G, &[String]) -> Result<String, String>,
}

impl Word {
    pub fn new(name: &str, takes: &str, about: &str) -> Word {
        Word {
            name: name.to_string(),
            takes: takes.to_string(),
            about: about.to_string(),
        }
    }

    pub fn usage(&self) -> String {
        format!("{} {}", self.name, self.takes)
            .trim_end()
            .to_string()
    }
}

impl<G> Order<G> {
    pub fn word(&self) -> Word {
        Word::new(self.name, self.takes, self.about)
    }
}

pub fn words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut is_quoted = false;
    for letter in text.chars() {
        if letter == '"' {
            is_quoted = !is_quoted;
            word.get_or_insert_default();
        } else if letter.is_whitespace() && !is_quoted {
            words.extend(word.take());
        } else {
            word.get_or_insert_default().push(letter);
        }
    }
    words.extend(word);
    words
}

pub fn quoted(word: &str) -> String {
    if word.is_empty() || word.contains(char::is_whitespace) {
        format!("\"{word}\"")
    } else {
        word.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_split_at_its_spaces_and_quotes_keep_a_name_whole() {
        assert_eq!(
            words("  act \"Tub cart\" release "),
            ["act", "Tub cart", "release"]
        );
        assert_eq!(words("go \"Tub c"), ["go", "Tub c"]);
        assert_eq!(words("say \"\""), ["say", ""]);
        assert_eq!(quoted("Tub cart"), "\"Tub cart\"");
        assert_eq!(quoted("Switch"), "Switch");
    }

    #[test]
    fn only_an_environment_that_says_off_leaves_the_console_out() {
        assert!(is_built_in(None) && is_built_in(Some("on")));
        assert!(!is_built_in(Some("off")));
    }

    #[test]
    fn a_line_is_one_short_line_or_none() {
        assert_eq!(
            Line::new(" fly ").map(Line::text),
            IS_BUILT_IN.then_some("fly")
        );
        assert_eq!(Line::new(" fly "), Line::new("fly"));
        assert_eq!(Line::new("a\nb"), None);
        assert_eq!(Line::new("  "), None);
        assert_eq!(Line::new(&"a".repeat(LONGEST_LINE + 1)), None);
    }
}
