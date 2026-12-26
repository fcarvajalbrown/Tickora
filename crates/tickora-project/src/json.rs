use std::fmt;

use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;

const DEEPEST: usize = 32;
const LONGEST_INLINE_LIST: usize = 100;
const INDENT: &str = "  ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Json {
    Null,
    Flag(bool),
    Number(String),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub offset: usize,
    pub reason: String,
}

struct Members<'a>(Vec<(String, &'a RawValue)>);

struct MembersVisitor;

impl<'de> Visitor<'de> for MembersVisitor {
    type Value = Members<'de>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Members<'de>, A::Error> {
        let mut members = Vec::new();
        while let Some(member) = map.next_entry()? {
            members.push(member);
        }
        Ok(Members(members))
    }
}

fn offset_of(text: &str, error: &serde_json::Error) -> usize {
    let before = text
        .split_inclusive('\n')
        .take(error.line().saturating_sub(1))
        .map(str::len)
        .sum::<usize>();
    let mut offset = (before + error.column().saturating_sub(1)).min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

fn fault(text: &str, start: usize, error: &serde_json::Error) -> Fault {
    let full = error.to_string();
    let reason = full.split(" at line ").next().unwrap_or(&full);
    Fault {
        offset: start + offset_of(text, error),
        reason: format!("is not valid JSON: {reason}"),
    }
}

struct Parser<'a> {
    whole: &'a str,
}

impl<'a> Parser<'a> {
    fn value(&self, raw: &'a RawValue, depth: usize) -> Result<Json, Fault> {
        let text = raw.get();
        let start = text.as_ptr() as usize - self.whole.as_ptr() as usize;
        let failed = |error: serde_json::Error| fault(text, start, &error);
        if depth > DEEPEST {
            return Err(Fault {
                offset: start,
                reason: format!("is nested more than {DEEPEST} deep"),
            });
        }
        Ok(match text.as_bytes().first() {
            Some(b'n') => Json::Null,
            Some(b't') => Json::Flag(true),
            Some(b'f') => Json::Flag(false),
            Some(b'"') => Json::Text(serde_json::from_str(text).map_err(failed)?),
            Some(b'[') => {
                let items: Vec<&RawValue> = serde_json::from_str(text).map_err(failed)?;
                let items = items.into_iter().map(|item| self.value(item, depth + 1));
                Json::List(items.collect::<Result<_, _>>()?)
            }
            Some(b'{') => {
                let mut reader = serde_json::Deserializer::from_str(text);
                let Members(members) = reader.deserialize_map(MembersVisitor).map_err(failed)?;
                let mut object = members
                    .into_iter()
                    .map(|(name, item)| Ok((name, self.value(item, depth + 1)?)))
                    .collect::<Result<Vec<_>, Fault>>()?;
                object.sort_by(|a, b| a.0.cmp(&b.0));
                Json::Object(object)
            }
            _ => Json::Number(text.to_string()),
        })
    }
}

impl Json {
    pub fn parse(text: &str) -> Result<Json, Fault> {
        let raw: &RawValue = serde_json::from_str(text).map_err(|e| fault(text, 0, &e))?;
        Parser { whole: text }.value(raw, 0)
    }

    pub fn what(&self) -> &'static str {
        match self {
            Json::Null => "null",
            Json::Flag(_) => "true or false",
            Json::Number(_) => "a number",
            Json::Text(_) => "text",
            Json::List(_) => "a list",
            Json::Object(_) => "an object",
        }
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Json::Number(text) => text.parse().ok().filter(|n: &f64| n.is_finite()),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Json::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn repeated_name(&self) -> Option<&str> {
        match self {
            Json::List(items) => items.iter().find_map(Json::repeated_name),
            Json::Object(members) => members
                .windows(2)
                .find(|pair| pair[0].0 == pair[1].0)
                .map(|pair| pair[0].0.as_str())
                .or_else(|| members.iter().find_map(|(_, item)| item.repeated_name())),
            _ => None,
        }
    }

    pub fn print(&self) -> String {
        let mut out = String::new();
        self.print_into(&mut out, 0);
        out.push('\n');
        out
    }

    pub fn compact(&self) -> String {
        let mut out = String::new();
        self.compact_into(&mut out);
        out
    }

    fn compact_into(&self, out: &mut String) {
        match self {
            Json::List(items) => {
                out.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    item.compact_into(out);
                }
                out.push(']');
            }
            Json::Object(members) => {
                out.push('{');
                for (index, (name, item)) in members.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    print_text(name, out);
                    out.push(':');
                    item.compact_into(out);
                }
                out.push('}');
            }
            plain => plain.print_into(out, 0),
        }
    }

    fn print_into(&self, out: &mut String, depth: usize) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Flag(true) => out.push_str("true"),
            Json::Flag(false) => out.push_str("false"),
            Json::Number(text) => out.push_str(text),
            Json::Text(text) => print_text(text, out),
            Json::List(items) if items.is_empty() => out.push_str("[]"),
            Json::Object(members) if members.is_empty() => out.push_str("{}"),
            Json::List(items) => match inline(items) {
                Some(line) => out.push_str(&line),
                None => print_lines(out, depth, ['[', ']'], items, |item, out| {
                    item.print_into(out, depth + 1);
                }),
            },
            Json::Object(members) => {
                print_lines(out, depth, ['{', '}'], members, |(name, item), out| {
                    print_text(name, out);
                    out.push_str(": ");
                    item.print_into(out, depth + 1);
                });
            }
        }
    }
}

fn print_text(text: &str, out: &mut String) {
    let plain = |byte: u8| byte >= b' ' && byte != b'"' && byte != b'\\';
    if text.bytes().all(plain) {
        out.push('"');
        out.push_str(text);
        out.push('"');
    } else {
        out.push_str(&serde_json::Value::from(text).to_string());
    }
}

fn print_lines<T>(
    out: &mut String,
    depth: usize,
    [open, close]: [char; 2],
    items: &[T],
    print: impl Fn(&T, &mut String),
) {
    out.push(open);
    for (index, item) in items.iter().enumerate() {
        out.push_str(if index == 0 { "\n" } else { ",\n" });
        indent(out, depth + 1);
        print(item, out);
    }
    out.push('\n');
    indent(out, depth);
    out.push(close);
}

fn indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str(INDENT);
    }
}

fn inline(items: &[Json]) -> Option<String> {
    let mut line = String::from("[");
    for (index, item) in items.iter().enumerate() {
        if matches!(item, Json::Text(_) | Json::List(_) | Json::Object(_)) {
            return None;
        }
        if index > 0 {
            line.push_str(", ");
        }
        item.print_into(&mut line, 0);
        if line.len() >= LONGEST_INLINE_LIST {
            return None;
        }
    }
    line.push(']');
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_keep_the_text_they_were_written_with() {
        let text = "[0.1000, 123456789012345678901234567890, 1e999, -0]\n";
        assert_eq!(Json::parse(text).unwrap().print(), text);
    }

    #[test]
    fn printing_sorts_names_and_keeps_short_number_lists_on_one_line() {
        let json = Json::parse(r##"{"b":[1,2],"a":{"rows":["#","."],"none":[],"empty":{}}}"##);
        assert_eq!(
            json.unwrap().print(),
            "{\n  \"a\": {\n    \"empty\": {},\n    \"none\": [],\n    \"rows\": [\n      \"#\",\n      \".\"\n    ]\n  },\n  \"b\": [1, 2]\n}\n"
        );
    }

    #[test]
    fn a_long_list_of_numbers_takes_one_line_each() {
        let json = Json::List(vec![Json::Number("1234567890".to_string()); 12]);
        assert_eq!(json.print().lines().count(), 14);
    }

    #[test]
    fn a_fault_says_where_it_is() {
        let text = "{\n  \"a\": 1,\n  \"b\": oops\n}";
        let fault = Json::parse(text).unwrap_err();
        assert_eq!(text[..fault.offset].lines().count(), 3);
        assert!(fault.reason.starts_with("is not valid JSON"), "{fault:?}");
    }

    #[test]
    fn a_name_written_twice_is_found_at_any_depth() {
        let json = Json::parse(r#"{"a":[{"x":1,"y":2,"x":3}]}"#).unwrap();
        assert_eq!(json.repeated_name(), Some("x"));
        assert_eq!(
            Json::parse(r#"{"a":1,"b":1}"#).unwrap().repeated_name(),
            None
        );
    }

    #[test]
    fn deep_nesting_is_an_error_and_not_a_crash() {
        let deep = "[".repeat(100_000) + &"]".repeat(100_000);
        assert!(Json::parse(&deep).unwrap_err().reason.contains("nested"));
    }
}
