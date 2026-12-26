use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Plain,
    Word,
    Known,
    Text,
    Number,
    Comment,
}

const LANGUAGE: [&str; 17] = [
    "fn", "if", "else", "let", "const", "return", "for", "in", "while", "loop", "do", "until",
    "break", "continue", "switch", "true", "false",
];

fn is_of_a_word(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || letter == '_'
}

fn end_of_a_comment(rest: &str) -> usize {
    if rest.starts_with("//") {
        return rest.find('\n').unwrap_or(rest.len());
    }
    let (mut depth, mut at) = (0_usize, 0);
    while at < rest.len() {
        if rest[at..].starts_with("/*") {
            depth += 1;
            at += 2;
        } else if rest[at..].starts_with("*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return at;
            }
        } else {
            at += rest[at..].chars().next().map_or(1, char::len_utf8);
        }
    }
    rest.len()
}

fn end_of_a_text(rest: &str, quote: char) -> usize {
    let mut letters = rest.char_indices().skip(1);
    while let Some((at, letter)) = letters.next() {
        match letter {
            '\\' => drop(letters.next()),
            '\n' if quote != '`' => return at,
            letter if letter == quote => return at + letter.len_utf8(),
            _ => {}
        }
    }
    rest.len()
}

pub(crate) fn parts(text: &str, is_known: impl Fn(&str) -> bool) -> Vec<(Range<usize>, Part)> {
    let mut parts: Vec<(Range<usize>, Part)> = Vec::new();
    let mut at = 0;
    while let Some(first) = text[at..].chars().next() {
        let rest = &text[at..];
        let (long, part) = match first {
            '/' if rest.starts_with("//") || rest.starts_with("/*") => {
                (end_of_a_comment(rest), Part::Comment)
            }
            '"' | '`' | '\'' => (end_of_a_text(rest, first), Part::Text),
            letter if is_of_a_word(letter) => {
                let end = rest.find(|letter| !is_of_a_word(letter));
                let word = &rest[..end.unwrap_or(rest.len())];
                let part = if letter.is_ascii_digit() {
                    Part::Number
                } else if LANGUAGE.contains(&word) {
                    Part::Word
                } else if is_known(word) {
                    Part::Known
                } else {
                    Part::Plain
                };
                (word.len(), part)
            }
            other => (other.len_utf8(), Part::Plain),
        };
        match parts.last_mut() {
            Some((place, last)) if *last == part => place.end = at + long,
            _ => parts.push((at..at + long, part)),
        }
        at += long;
    }
    parts
}

#[cfg(test)]
mod tests {
    use tickora_core::rng::Rng;

    use super::*;

    fn told(text: &str) -> Vec<(&str, Part)> {
        let parts = parts(text, |word| word == "say");
        parts
            .into_iter()
            .map(|(place, part)| (&text[place], part))
            .collect()
    }

    #[test]
    fn words_texts_numbers_and_comments_have_their_own_colour() {
        assert_eq!(
            told("fn a() { say(\"// \\\" no\"); } // say 12\n12"),
            [
                ("fn", Part::Word),
                (" a() { ", Part::Plain),
                ("say", Part::Known),
                ("(", Part::Plain),
                ("\"// \\\" no\"", Part::Text),
                ("); } ", Part::Plain),
                ("// say 12", Part::Comment),
                ("\n", Part::Plain),
                ("12", Part::Number),
            ]
        );
        assert_eq!(told("/* a /* b */ c */fn").len(), 2);
    }

    #[test]
    fn every_letter_of_any_text_is_in_exactly_one_part() {
        let mut rng = Rng::from_seed(3);
        let pieces = [
            "fn", " ", "\"", "\\", "//", "/*", "*/", "\n", "\u{f1}", "`", "'", "12", ".", "say",
        ];
        for _ in 0..2_000 {
            let count = rng.below(12);
            let text: String = (0..count)
                .map(|_| pieces[rng.below(pieces.len() as u32) as usize])
                .collect();
            let joined: String = told(&text).into_iter().map(|(part, _)| part).collect();
            assert_eq!(joined, text);
        }
    }
}
