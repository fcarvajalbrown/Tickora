use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;

use tickora_project::Json;

pub const LONGEST_FIRST_LINE: usize = 4_096;
pub const LONGEST_LINE: usize = 64 * 1024 * 1024;

pub fn text(value: &str) -> Json {
    Json::Text(value.to_string())
}

pub fn count(value: usize) -> Json {
    Json::Number(value.to_string())
}

pub fn object(members: Vec<(&str, Json)>) -> Json {
    let mut members: Vec<(String, Json)> = members
        .into_iter()
        .map(|(name, json)| (name.to_string(), json))
        .collect();
    members.sort_by(|a, b| a.0.cmp(&b.0));
    Json::Object(members)
}

pub fn member<'a>(json: &'a Json, name: &str) -> Option<&'a Json> {
    match json {
        Json::Object(members) => members
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, item)| item),
        _ => None,
    }
}

pub fn number(json: &Json) -> Option<u64> {
    match json {
        Json::Number(digits) => digits.parse().ok(),
        _ => None,
    }
}

pub fn refused(why: &str) -> Json {
    object(vec![("ok", Json::Flag(false)), ("why", text(why))])
}

pub fn is_same(one: &str, other: &str) -> bool {
    let (one, other) = (one.as_bytes(), other.as_bytes());
    let mut differs = u8::from(one.len() != other.len());
    for (place, byte) in one.iter().enumerate() {
        differs |= byte ^ other.get(place).copied().unwrap_or(0);
    }
    differs == 0
}

pub struct Line {
    reader: BufReader<TcpStream>,
}

impl Line {
    pub fn on(stream: &TcpStream) -> std::io::Result<Line> {
        Ok(Line {
            reader: BufReader::new(stream.try_clone()?),
        })
    }

    pub fn read(&mut self, longest: usize) -> Result<Option<Json>, String> {
        let mut bytes = Vec::new();
        let mut limited = (&mut self.reader).take(longest as u64 + 1);
        let read = limited.read_until(b'\n', &mut bytes);
        match read {
            Ok(0) => return Ok(None),
            Ok(_) => {}
            Err(error) => return Err(error.to_string()),
        }
        if bytes.last() != Some(&b'\n') {
            return Err("the line has no end, or is too long".to_string());
        }
        let line = std::str::from_utf8(&bytes).map_err(|error| error.to_string())?;
        Json::parse(line.trim_end())
            .map(Some)
            .map_err(|fault| fault.reason)
    }

    pub fn write(&mut self, json: &Json) -> std::io::Result<()> {
        let mut line = json.compact();
        line.push('\n');
        let stream = self.reader.get_mut();
        stream.write_all(line.as_bytes())?;
        stream.flush()
    }
}
