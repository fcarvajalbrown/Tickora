use std::ops::Range;

use crate::json::Json;

const INDENT: &str = "  ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub line: usize,
    pub member: Option<String>,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberText {
    pub name: String,
    pub value: Json,
    pub line: usize,
    whole: Range<usize>,
    inside: Range<usize>,
}

fn line_at(text: &str, offset: usize) -> usize {
    1 + text.as_bytes()[..offset.min(text.len())]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
}

fn after_text(bytes: &[u8], from: usize) -> usize {
    let mut at = from + 1;
    while at < bytes.len() && bytes[at] != b'"' {
        at += if bytes[at] == b'\\' { 2 } else { 1 };
    }
    (at + 1).min(bytes.len())
}

fn after_space(bytes: &[u8], from: usize) -> usize {
    let space = bytes[from.min(bytes.len())..]
        .iter()
        .take_while(|byte| byte.is_ascii_whitespace());
    from + space.count()
}

fn after_value(bytes: &[u8], from: usize) -> usize {
    let mut depth = 0_usize;
    let mut at = from;
    while at < bytes.len() {
        match bytes[at] {
            b'"' => {
                at = after_text(bytes, at);
                if depth == 0 {
                    return at;
                }
                continue;
            }
            b'[' | b'{' => depth += 1,
            b']' | b'}' if depth == 0 => return at,
            b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return at + 1;
                }
            }
            b',' if depth == 0 => return at,
            byte if depth == 0 && byte.is_ascii_whitespace() => return at,
            _ => {}
        }
        at += 1;
    }
    at
}

pub fn members(text: &str) -> Result<Vec<MemberText>, Mistake> {
    let mistake = |offset: usize, reason: String| Mistake {
        line: line_at(text, offset),
        member: None,
        reason,
    };
    let whole = Json::parse(text).map_err(|fault| mistake(fault.offset, fault.reason))?;
    if !matches!(whole, Json::Object(_)) {
        return Err(mistake(0, "should be one JSON object".to_string()));
    }
    let read = |part: Range<usize>| {
        let start = part.start;
        Json::parse(&text[part]).map_err(|fault| mistake(start + fault.offset, fault.reason))
    };
    let bytes = text.as_bytes();
    let mut at = after_space(bytes, 0) + 1;
    let mut found = Vec::new();
    loop {
        let start = after_space(bytes, at);
        if bytes.get(start) != Some(&b'"') {
            return Ok(found);
        }
        let named = after_text(bytes, start);
        let from = after_space(bytes, after_space(bytes, named) + 1);
        let end = after_value(bytes, from);
        let name = read(start..named)?;
        found.push(MemberText {
            name: name.text().unwrap_or_default().to_string(),
            value: read(from..end)?,
            line: line_at(text, start),
            whole: start..end,
            inside: from..end,
        });
        at = after_space(bytes, end) + 1;
    }
}

pub fn with_member(text: &str, name: &str, value: &Json) -> Result<String, Mistake> {
    let held = members(text)?;
    let value = spaced(value);
    if let Some(own) = held.iter().rev().find(|it| it.name == name) {
        let (before, after) = (&text[..own.inside.start], &text[own.inside.end..]);
        return Ok(format!("{before}{value}{after}"));
    }
    let name = Json::Text(name.to_string()).compact();
    let Some(last) = held.last() else {
        return Ok(format!("{{\n{INDENT}{name}: {value}\n}}\n"));
    };
    let start = last.whole.start;
    let space = text[..start].len() - text[..start].trim_end().len();
    let between = match &text[start - space..start] {
        "" => " ",
        between => between,
    };
    let (before, after) = text.split_at(last.whole.end);
    Ok(format!("{before},{between}{name}: {value}{after}"))
}

pub fn without_member(text: &str, name: &str) -> Result<String, Mistake> {
    let mut text = text.to_string();
    loop {
        let held = members(&text)?;
        let Some(at) = held.iter().position(|it| it.name == name) else {
            return Ok(text);
        };
        let gone = match (at.checked_sub(1), held.get(at + 1)) {
            (_, Some(next)) => held[at].whole.start..next.whole.start,
            (Some(before), None) => held[before].whole.end..held[at].whole.end,
            (None, None) => held[at].whole.clone(),
        };
        text.replace_range(gone, "");
    }
}

fn spaced(value: &Json) -> String {
    match value {
        Json::List(items) => {
            let items: Vec<String> = items.iter().map(spaced).collect();
            format!("[{}]", items.join(", "))
        }
        other => other.compact(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HAND_WRITTEN: &str = "{\r\n    \"rough\" : 0.5,\r\n\r\n    \"mine, \\\" {own}\": { \"a\": [1, {\"rough\": 2}] },\r\n    \"color\": [1.0, 0.9,\r\n        0.8]\r\n}\r\n";

    fn number(text: &str) -> Json {
        Json::Number(text.to_string())
    }

    #[test]
    fn one_value_changes_and_every_other_byte_stays() {
        let rough = with_member(HAND_WRITTEN, "rough", &number("0.25")).unwrap();
        assert_eq!(rough, HAND_WRITTEN.replace("0.5", "0.25"));
        let ones = Json::List(vec![number("1"), number("1"), number("1")]);
        let white = with_member(HAND_WRITTEN, "color", &ones).unwrap();
        let written = "[1.0, 0.9,\r\n        0.8]";
        assert_eq!(white, HAND_WRITTEN.replace(written, "[1, 1, 1]"));
    }

    #[test]
    fn a_new_value_goes_last_and_taking_it_out_brings_the_text_back() {
        let more = with_member(HAND_WRITTEN, "metal", &number("1")).unwrap();
        assert!(
            more.ends_with("0.8],\r\n    \"metal\": 1\r\n}\r\n"),
            "{more}"
        );
        assert_eq!(without_member(&more, "metal").unwrap(), HAND_WRITTEN);
        for text in ["{}", " { } ", "{\"a\":1}"] {
            let more = with_member(text, "b", &number("2")).unwrap();
            let names: Vec<String> = members(&more)
                .unwrap()
                .into_iter()
                .map(|it| it.name)
                .collect();
            assert_eq!(names.last().map(String::as_str), Some("b"), "{more}");
        }
    }

    #[test]
    fn any_value_can_be_taken_out() {
        for name in ["rough", "mine, \" {own}", "color"] {
            let less = without_member(HAND_WRITTEN, name).unwrap();
            let left = members(&less).unwrap();
            assert_eq!(left.len(), 2, "{less}");
            assert!(left.iter().all(|it| it.name != name));
        }
        let twice = "{\"a\": 1, \"b\": 2, \"a\": 3}";
        assert_eq!(without_member(twice, "a").unwrap(), "{\"b\": 2}");
        assert_eq!(without_member(HAND_WRITTEN, "no").unwrap(), HAND_WRITTEN);
    }

    #[test]
    fn values_and_mistakes_know_their_line() {
        let lines: Vec<usize> = members(HAND_WRITTEN)
            .unwrap()
            .iter()
            .map(|it| it.line)
            .collect();
        assert_eq!(lines, [2, 4, 5]);
        let broken = members("{\n  \"a\": 1,\n  \"b\": oh\n}").unwrap_err();
        assert_eq!(broken.line, 3, "{}", broken.reason);
        assert!(members("[1]").is_err());
    }
}
