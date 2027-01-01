use std::fmt::Write;

use rhai::{Engine, Position, Token};
use tickora_project::Hundredths;

use crate::uses::Tokens;
use crate::{Language, Mistake};

const INDENT: &str = "    ";
const PLACES_OF_A_NUMBER: usize = 2;
const PER_WHOLE: i64 = 100;
const WORDS_ABOUT_ITEMS: [&str; 4] = ["has", "count_of", "give", "take_away"];
const WORDS_ABOUT_FUNCTIONS: [&str; 3] = ["run", "cancel", "cancel_all"];
const AFTER: &str = "after";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Whom {
    Me,
    Level,
    Object(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Do { whom: Whom, action: String },
    Say(String),
    Wait(Hundredths),
    After { seconds: Hundredths, run: String },
    Remember(String),
    OnlyIf { test: Test, otherwise: Vec<Row> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fact {
    Reads { whom: Whom, reading: String },
    Remembered(String),
    Carries { item: String, least: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Test {
    pub fact: Fact,
    pub is: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Span {
    name: String,
    takes: usize,
    start: usize,
    end: usize,
}

pub struct Script {
    language: Language,
    file: String,
    text: String,
    spans: Vec<Span>,
}

struct Reader<'a> {
    rest: &'a str,
}

fn offset(text: &str, at: Position) -> Option<usize> {
    let (line, column) = (at.line()?, at.position()?);
    let start = match line {
        1 => 0,
        _ => text.match_indices('\n').nth(line - 2)?.0 + 1,
    };
    let inside = text[start..].char_indices().nth(column - 1);
    inside.map(|(inside, _)| start + inside)
}

fn spans(engine: &Engine, text: &str) -> Vec<Span> {
    let texts = [text];
    let mut tokens = Tokens::of(engine, &texts);
    let mut spans = Vec::new();
    while let Some((token, start)) = tokens.next() {
        if token != Token::Fn {
            continue;
        }
        let Some((Token::Identifier(name), _)) = tokens.next() else {
            continue;
        };
        let takes = tokens
            .by_ref()
            .take_while(|(token, _)| *token != Token::RightParen)
            .filter(|(token, _)| matches!(token, Token::Identifier(_)))
            .count();
        let mut depth = 0;
        let last = tokens.by_ref().find(|(token, _)| {
            match token {
                Token::LeftBrace => depth += 1,
                Token::RightBrace => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        let last = last.and_then(|(_, at)| offset(text, at));
        if let (Some(start), Some(last)) = (offset(text, start), last) {
            spans.push(Span {
                name: name.to_string(),
                takes,
                start,
                end: last + 1,
            });
        }
    }
    spans
}

fn is_one_of(token: &Token, words: &[&str]) -> bool {
    matches!(token, Token::Identifier(word) if words.contains(&word.as_str()))
}

fn is_of_a_word(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || letter == '_'
}

impl<'a> Reader<'a> {
    fn eat(&mut self, sign: &str) -> Option<()> {
        self.rest = self.rest.trim_start().strip_prefix(sign)?;
        Some(())
    }

    fn all(&mut self, signs: &[&str]) -> Option<()> {
        signs.iter().try_for_each(|sign| self.eat(sign))
    }

    fn word(&mut self) -> Option<&'a str> {
        let rest = self.rest.trim_start();
        let end = rest.find(|letter| !is_of_a_word(letter));
        let (word, rest) = rest.split_at(end.unwrap_or(rest.len()));
        self.rest = rest;
        (!word.is_empty()).then_some(word)
    }

    fn text(&mut self) -> Option<String> {
        self.eat("\"")?;
        let mut text = String::new();
        let mut letters = self.rest.char_indices();
        while let Some((at, letter)) = letters.next() {
            match letter {
                '"' => {
                    self.rest = &self.rest[at + 1..];
                    return Some(text);
                }
                '\\' => text.push(match letters.next()?.1 {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    same @ ('"' | '\\') => same,
                    _ => return None,
                }),
                '\n' | '\r' => return None,
                other => text.push(other),
            }
        }
        None
    }

    fn number(&mut self) -> Option<Hundredths> {
        let rest = self.rest.trim_start();
        let end = rest.find(|letter: char| !letter.is_ascii_digit() && letter != '.')?;
        let (number, rest) = rest.split_at(end);
        self.rest = rest;
        let (whole, part) = number.split_once('.').unwrap_or((number, "0"));
        if whole.is_empty() || part.is_empty() || part.len() > PLACES_OF_A_NUMBER {
            return None;
        }
        let whole = whole.parse::<i64>().ok()?.checked_mul(PER_WHOLE)?;
        let part = format!("{part:0<PLACES_OF_A_NUMBER$}")
            .parse::<i64>()
            .ok()?;
        Hundredths::new(whole.checked_add(part)?)
    }

    fn whom(&mut self, word: &str) -> Option<Whom> {
        Some(match word {
            "me" => Whom::Me,
            "level" => {
                self.all(&["(", ")"])?;
                Whom::Level
            }
            "object" => {
                self.eat("(")?;
                let name = self.text()?;
                self.eat(")")?;
                Whom::Object(name)
            }
            _ => return None,
        })
    }

    fn carried(&mut self) -> Option<Test> {
        self.eat("(")?;
        let item = self.text()?;
        self.eat(")")?;
        let is = self.eat_if_there("<");
        if !is {
            self.eat(">=")?;
        }
        let least = self.word()?.parse::<u32>().ok()?;
        let fact = Fact::Carries { item, least };
        (least > 1).then_some(Test { fact, is })
    }

    fn test(&mut self) -> Option<Test> {
        if self.eats_the_word("count_of") {
            return self.carried();
        }
        let is = self.eat_if_there("!");
        let fact = self.fact()?;
        Some(Test { fact, is })
    }

    fn fact(&mut self) -> Option<Fact> {
        let word = self.word()?;
        if word == "has" {
            self.eat("(")?;
            let item = self.text()?;
            self.eat(")")?;
            return Some(Fact::Carries { item, least: 1 });
        }
        if word == "get" {
            self.eat("(")?;
            let name = self.text()?;
            self.eat(",")?;
            (self.word()? == "false").then_some(())?;
            self.eat(")")?;
            return Some(Fact::Remembered(name));
        }
        let whom = self.whom(word)?;
        self.eat(".")?;
        let reading = self.word()?.to_string();
        Some(Fact::Reads { whom, reading })
    }

    fn only_if(&mut self) -> Option<Row> {
        let test = self.test()?;
        self.eat("{")?;
        let mut otherwise = Vec::new();
        while !self.eats_the_word("return") {
            match self.row()? {
                Row::OnlyIf { .. } => return None,
                row => otherwise.push(row),
            }
        }
        self.all(&[";", "}"])?;
        Some(Row::OnlyIf { test, otherwise })
    }

    fn eat_if_there(&mut self, sign: &str) -> bool {
        let before = self.rest;
        let is_there = self.eat(sign).is_some();
        if !is_there {
            self.rest = before;
        }
        is_there
    }

    fn eats_the_word(&mut self, word: &str) -> bool {
        let before = self.rest;
        let is_there = self.word() == Some(word);
        if !is_there {
            self.rest = before;
        }
        is_there
    }

    fn row(&mut self) -> Option<Row> {
        let row = match self.word()? {
            "if" => return self.only_if(),
            "set" => {
                self.eat("(")?;
                let name = self.text()?;
                self.eat(",")?;
                (self.word()? == "true").then_some(())?;
                self.eat(")")?;
                Row::Remember(name)
            }
            "say" => {
                self.eat("(")?;
                let text = self.text()?;
                self.eat(")")?;
                Row::Say(text)
            }
            "after" => {
                self.eat("(")?;
                let seconds = self.number()?;
                self.eat(",")?;
                let run = self.text()?;
                self.eat(")")?;
                Row::After { seconds, run }
            }
            word => {
                let whom = self.whom(word)?;
                self.eat(".")?;
                let action = self.word()?.to_string();
                self.all(&["(", ")"])?;
                Row::Do { whom, action }
            }
        };
        self.eat(";")?;
        Some(row)
    }

    fn function(&mut self, name: &str) -> Option<Vec<Row>> {
        (self.word()? == "fn" && self.word()? == name).then_some(())?;
        self.eat("(")?;
        (self.word()? == "me").then_some(())?;
        self.eat(",")?;
        (self.word()? == "who").then_some(())?;
        self.all(&[")", "{"])?;
        let mut rows = Vec::new();
        while self.eat("}").is_none() {
            rows.push(self.row()?);
        }
        self.rest.is_empty().then_some(rows)
    }
}

fn quoted(text: &str) -> String {
    let mut quoted = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

fn subject(whom: &Whom) -> String {
    match whom {
        Whom::Me => "me".to_string(),
        Whom::Level => "level()".to_string(),
        Whom::Object(name) => format!("object({})", quoted(name)),
    }
}

fn condition(test: &Test) -> String {
    let fact = match &test.fact {
        Fact::Reads { whom, reading } => format!("{}.{reading}", subject(whom)),
        Fact::Remembered(name) => format!("get({}, false)", quoted(name)),
        Fact::Carries { item, least: 0..=1 } => format!("has({})", quoted(item)),
        Fact::Carries { item, least } => {
            let stops_when = if test.is { "<" } else { ">=" };
            return format!("if count_of({}) {stops_when} {least}", quoted(item));
        }
    };
    let stops_when = if test.is { "!" } else { "" };
    format!("if {stops_when}{fact}")
}

fn write_rows(text: &mut String, rows: &[Row], indent: &str, newline: &str) {
    for row in rows {
        let words = match row {
            Row::Do { whom, action } => format!("{}.{action}();", subject(whom)),
            Row::Say(text) => format!("say({});", quoted(text)),
            Row::After { seconds, run } => format!("after({seconds}, {});", quoted(run)),
            Row::Remember(name) => format!("set({}, true);", quoted(name)),
            Row::OnlyIf { test, otherwise } => {
                let deeper = format!("{indent}{INDENT}");
                let mut words = format!("{} {{{newline}", condition(test));
                write_rows(&mut words, otherwise, &deeper, newline);
                let _ = write!(words, "{deeper}return;{newline}{indent}}}");
                words
            }
            Row::Wait(_) => continue,
        };
        let _ = write!(text, "{indent}{words}{newline}");
    }
}

fn written(name: &str, rows: &[Row], newline: &str) -> String {
    let mut text = format!("fn {name}(me, who) {{{newline}");
    write_rows(&mut text, rows, INDENT, newline);
    text.push('}');
    text
}

impl Script {
    pub fn read(file: &str, text: &str) -> Result<Script, Mistake> {
        let language = Language::new(|_| {});
        language.parse(file, text)?;
        let spans = spans(language.engine(), text);
        Ok(Script {
            language,
            file: file.to_string(),
            text: text.to_string(),
            spans,
        })
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn into_text(self) -> String {
        self.text
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.spans.iter().map(|span| span.name.as_str())
    }

    fn span(&self, name: &str) -> Option<&Span> {
        self.spans
            .iter()
            .find(|span| span.name == name && span.takes == 2)
    }

    pub fn holds(&self, name: &str) -> bool {
        self.span(name).is_some()
    }

    pub fn function(&self, name: &str) -> Option<&str> {
        let span = self.span(name)?;
        Some(&self.text[span.start..span.end])
    }

    pub fn rows(&self, name: &str) -> Option<Vec<Row>> {
        let rest = self.function(name)?;
        Reader { rest }.function(name)
    }

    fn become_text(&mut self, text: String) -> Result<(), Mistake> {
        self.language.parse(&self.file, &text)?;
        self.spans = spans(self.language.engine(), &text);
        self.text = text;
        Ok(())
    }

    fn newline(&self) -> &'static str {
        if self.text.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        }
    }

    pub fn put(&mut self, name: &str, rows: &[Row]) -> Result<(), Mistake> {
        let function = written(name, rows, self.newline());
        self.put_text(name, &function)
    }

    pub fn put_text(&mut self, name: &str, function: &str) -> Result<(), Mistake> {
        let newline = self.newline();
        let mut text = self.text.clone();
        match self.span(name) {
            Some(span) => text.replace_range(span.start..span.end, function),
            None => {
                let kept = text.trim_end().len();
                text.truncate(kept);
                if !text.is_empty() {
                    text.push_str(newline);
                    text.push_str(newline);
                }
                text.push_str(function);
                text.push_str(newline);
            }
        }
        self.become_text(text)
    }

    pub fn remove(&mut self, name: &str) -> Result<(), Mistake> {
        let Some(span) = self.span(name) else {
            return Ok(());
        };
        let before = &self.text[..span.start];
        let after = self.text[span.end..].trim_start_matches(['\n', '\r']);
        let text = if after.is_empty() && !before.trim_end().is_empty() {
            format!("{}{}", before.trim_end(), self.newline())
        } else {
            format!("{before}{after}")
        };
        self.become_text(text)
    }

    pub fn call_objects(&mut self, names: impl Fn(&str) -> Option<String>) -> Result<(), Mistake> {
        self.call(&["object"], names)
    }

    pub fn call_items(&mut self, names: impl Fn(&str) -> Option<String>) -> Result<(), Mistake> {
        self.call(&WORDS_ABOUT_ITEMS, names)
    }

    pub fn call_functions(
        &mut self,
        names: impl Fn(&str) -> Option<String>,
    ) -> Result<(), Mistake> {
        let mut open = 0_usize;
        let mut of_after = None;
        self.rename_texts(
            |[word, sign]| match sign {
                Token::LeftParen => {
                    open += 1;
                    if is_one_of(word, &[AFTER]) {
                        of_after = Some(open);
                    }
                    is_one_of(word, &WORDS_ABOUT_FUNCTIONS)
                }
                Token::RightParen => {
                    if of_after == Some(open) {
                        of_after = None;
                    }
                    open = open.saturating_sub(1);
                    false
                }
                Token::Comma => of_after == Some(open),
                _ => false,
            },
            names,
        )
    }

    fn call(
        &mut self,
        words: &[&str],
        names: impl Fn(&str) -> Option<String>,
    ) -> Result<(), Mistake> {
        self.rename_texts(
            |[word, paren]| *paren == Token::LeftParen && is_one_of(word, words),
            names,
        )
    }

    fn rename_texts(
        &mut self,
        mut follows: impl FnMut(&[Token; 2]) -> bool,
        names: impl Fn(&str) -> Option<String>,
    ) -> Result<(), Mistake> {
        let mut changes = Vec::new();
        let texts = [self.text.as_str()];
        let mut before = [Token::EOF, Token::EOF];
        for (token, at) in Tokens::of(self.language.engine(), &texts) {
            let is_named = follows(&before);
            if let (true, Token::StringConstant(name)) = (is_named, &token)
                && let (Some(new), Some(start)) = (names(name), offset(&self.text, at))
            {
                let mut reader = Reader {
                    rest: &self.text[start..],
                };
                if reader.text().is_some() {
                    let end = self.text.len() - reader.rest.len();
                    changes.push((start..end, quoted(&new)));
                }
            }
            let [_, paren] = before;
            before = [paren, token];
        }
        if changes.is_empty() {
            return Ok(());
        }
        let mut text = self.text.clone();
        for (place, new) in changes.into_iter().rev() {
            text.replace_range(place, &new);
        }
        self.become_text(text)
    }
}

#[cfg(test)]
mod tests {
    use tickora_core::rng::Rng;

    use super::*;

    const FILE: &str = "levels/room.rhai";
    const LAMP: &str = "// The dark\nfn dark(me, who) {\n    object(\"Lamp\").put_out();\n    after(1.5, \"slam\");\n}\n\nfn slam(me, who) {\n    object(\"Door\").shut();\n    say(\"It is \\\"shut\\\".\");\n    level().win();\n}\n";

    fn read(text: &str) -> Script {
        Script::read(FILE, text).unwrap()
    }

    fn seconds(count: i64) -> Hundredths {
        Hundredths::new(count).unwrap()
    }

    fn told(whom: Whom, action: &str) -> Row {
        Row::Do {
            whom,
            action: action.to_string(),
        }
    }

    #[test]
    fn a_function_reads_as_rows_and_writes_back_the_same_bytes() {
        let mut script = read(LAMP);
        let dark = script.rows("dark").unwrap();
        assert_eq!(
            dark,
            [
                told(Whom::Object("Lamp".to_string()), "put_out"),
                Row::After {
                    seconds: seconds(150),
                    run: "slam".to_string()
                },
            ]
        );
        let slam = script.rows("slam").unwrap();
        assert_eq!(slam[1], Row::Say("It is \"shut\".".to_string()));
        script.put("dark", &dark).unwrap();
        script.put("slam", &slam).unwrap();
        assert_eq!(script.text(), LAMP);
    }

    #[test]
    fn what_rows_cannot_say_is_left_alone() {
        for body in [
            "if count_of(\"fuse\") < 1 { return; }",
            "if count_of(\"fuse\") <= 2 { return; }",
            "if !count_of(\"fuse\") < 2 { return; }",
            "if !has(\"fuse\", 2) { return; }",
            "if true { say(\"a\"); }",
            "if me.is_lit { say(\"a\"); }",
            "if me.is_lit { return; } else { say(\"a\"); }",
            "if me.is_lit && me.is_on { return; }",
            "if me.is_lit == true { return; }",
            "if me.times_used > 2 { return; }",
            "if !!me.is_lit { return; }",
            "if get(\"a\", 0) { return; }",
            "if me.is_lit { if me.is_on { return; } return; }",
            "if me.is_lit { return; say(\"a\"); }",
            "if who.is_player { return; }",
            "let a = 1;",
            "say(\"a\"); // why",
            "say(\"a\" + \"b\");",
            "after(1.005, \"a\");",
            "who.wake();",
            "set(\"a\", 1);",
        ] {
            let script = read(&format!("fn a(me, who) {{ {body}\n}}"));
            assert_eq!(script.rows("a"), None, "{body}");
        }
        assert_eq!(read("fn a(x, who) {}").rows("a"), None);
        assert_eq!(read("fn a(me, who) {}").rows("a"), Some(Vec::new()));
    }

    #[test]
    fn a_condition_reads_as_a_step_and_writes_back_the_same_bytes() {
        let text = "fn a(me, who) {\n    if !object(\"Lamp\").is_lit {\n        say(\"Too dark.\");\n        return;\n    }\n    if get(\"the bang\", false) {\n        return;\n    }\n    set(\"the bang\", true);\n    me.open();\n}\n";
        let mut script = read(text);
        let rows = script.rows("a").unwrap();
        let lit = Fact::Reads {
            whom: Whom::Object("Lamp".to_string()),
            reading: "is_lit".to_string(),
        };
        let bang = "the bang".to_string();
        assert_eq!(
            rows,
            [
                Row::OnlyIf {
                    test: Test {
                        fact: lit,
                        is: true
                    },
                    otherwise: vec![Row::Say("Too dark.".to_string())],
                },
                Row::OnlyIf {
                    test: Test {
                        fact: Fact::Remembered(bang.clone()),
                        is: false
                    },
                    otherwise: Vec::new(),
                },
                Row::Remember(bang),
                told(Whom::Me, "open"),
            ]
        );
        script.put("a", &rows).unwrap();
        assert_eq!(script.text(), text);
    }

    #[test]
    fn a_function_is_found_among_braces_in_texts_and_comments() {
        let text = "fn b(me, who) { say(\"} fn a(me, who) {\"); }\n/* } */ fn a(me, who) { say(`${ if true { 1 } else { 2 } }`); }\nfn c(me, who) { say(\"\u{f1}\"); me.stop(); }";
        let mut script = read(text);
        assert_eq!(script.names().collect::<Vec<_>>(), ["b", "a", "c"]);
        assert_eq!(script.rows("a"), None);
        assert_eq!(script.rows("c").unwrap().len(), 2);
        script.remove("c").unwrap();
        script.put("b", &[]).unwrap();
        assert!(script.text().contains("else { 2 } }`); }"));
        assert!(!script.holds("c"));
    }

    #[test]
    fn a_new_name_reaches_what_a_script_calls_and_not_what_it_says() {
        let mut script = read(
            "fn a(me, who) { object( \"Lamp\" ).put_out(); say(\"object(Lamp) Lamp\"); if object(\"Lamp\").is_lit { object(\"Door\").shut(); } }",
        );
        script
            .call_objects(|name| (name == "Lamp").then(|| "A \"lamp\"".to_string()))
            .unwrap();
        assert_eq!(
            script.text(),
            "fn a(me, who) { object( \"A \\\"lamp\\\"\" ).put_out(); say(\"object(Lamp) Lamp\"); if object(\"A \\\"lamp\\\"\").is_lit { object(\"Door\").shut(); } }"
        );
    }

    #[test]
    fn a_new_name_of_an_item_reaches_every_word_about_items_and_nothing_else() {
        let mut script = read(
            "fn a(me, who) { if has(\"rag\") { give(\"rag\", 2); } take_away( \"rag\", count_of(\"rag\")); say(\"rag\"); object(\"rag\").open(); }",
        );
        script
            .call_items(|name| (name == "rag").then(|| "cloth".to_string()))
            .unwrap();
        assert_eq!(
            script.text(),
            "fn a(me, who) { if has(\"cloth\") { give(\"cloth\", 2); } take_away( \"cloth\", count_of(\"cloth\")); say(\"rag\"); object(\"rag\").open(); }"
        );
    }

    #[test]
    fn a_new_name_of_a_function_reaches_every_place_that_runs_or_cancels_it() {
        let mut script = read(
            "fn a(me, who) { run(\"b\", 1); after(max(1, 2), \"b\"); cancel(\"b\"); cancel_all( \"b\"); say(\"b\"); set(\"b\", get(\"b\", 0)); }",
        );
        script
            .call_functions(|name| (name == "b").then(|| "c".to_string()))
            .unwrap();
        assert_eq!(
            script.text(),
            "fn a(me, who) { run(\"c\", 1); after(max(1, 2), \"c\"); cancel(\"c\"); cancel_all( \"c\"); say(\"b\"); set(\"b\", get(\"b\", 0)); }"
        );
    }

    #[test]
    fn a_file_keeps_its_line_ends() {
        let mut script = read("fn a(me, who) {\r\n}\r\n");
        script
            .put("b", &[Row::Say("x".to_string()), told(Whom::Me, "stop")])
            .unwrap();
        assert_eq!(
            script.text(),
            "fn a(me, who) {\r\n}\r\n\r\nfn b(me, who) {\r\n    say(\"x\");\r\n    me.stop();\r\n}\r\n"
        );
        script.remove("b").unwrap();
        assert_eq!(script.text(), "fn a(me, who) {\r\n}\r\n");
    }

    #[test]
    fn a_thousand_functions_made_by_chance_come_back_as_they_were() {
        let mut rng = Rng::from_seed(11);
        let names = [
            "Lamp",
            "\u{d1}u\u{f1}oa",
            "a \"b\" \\ c",
            "tab\there",
            "{",
            "//",
        ];
        for _ in 0..1_000 {
            let rows: Vec<Row> = (0..rng.below(6))
                .map(|_| {
                    let name = names[rng.below(6) as usize].to_string();
                    let other = names[rng.below(6) as usize].to_string();
                    match rng.below(8) {
                        5 => Row::Remember(name),
                        6 | 7 => Row::OnlyIf {
                            test: Test {
                                is: rng.below(2) == 0,
                                fact: match rng.below(3) {
                                    0 => Fact::Remembered(name),
                                    1 => Fact::Carries {
                                        item: name,
                                        least: 1 + rng.below(4),
                                    },
                                    _ => Fact::Reads {
                                        whom: Whom::Object(name),
                                        reading: "is_lit".to_string(),
                                    },
                                },
                            },
                            otherwise: match rng.below(3) {
                                0 => Vec::new(),
                                1 => vec![Row::Say(other)],
                                _ => vec![Row::Remember(other), told(Whom::Me, "stop")],
                            },
                        },
                        0 => told(Whom::Me, "stop"),
                        1 => told(Whom::Level, "lose"),
                        2 => told(Whom::Object(name), "put_out"),
                        3 => Row::Say(name),
                        _ => Row::After {
                            seconds: seconds(i64::from(rng.below(100_000))),
                            run: "a".to_string(),
                        },
                    }
                })
                .collect();
            let mut script = read("fn first(me, who) { let a = 1; }\n");
            script.put("made", &rows).unwrap();
            assert_eq!(script.rows("made").as_ref(), Some(&rows));
            let text = script.text().to_string();
            script.put("made", &rows).unwrap();
            assert_eq!(script.text(), text);
        }
    }
}
