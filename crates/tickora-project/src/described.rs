use std::collections::BTreeMap;

use crate::json::Json;
use crate::kind::{Type, Value, is_plain_name};
use crate::number::Hundredths;
use crate::read::Members;

pub(crate) fn value(
    members: &mut Members,
    name: &str,
    takes: &Type,
) -> Result<Option<Value>, String> {
    let read = |json: &Json| takes.read(json).map_err(|why| format!("{name:?} {why}"));
    members.take(name).map(read).transpose()
}

pub(crate) fn text(members: &mut Members, name: &str, takes: &Type) -> Result<String, String> {
    Ok(match value(members, name, takes)? {
        Some(Value::Text(text)) => text,
        _ => String::new(),
    })
}

pub(crate) fn needed(members: &mut Members, name: &str, takes: &Type) -> Result<String, String> {
    let text = text(members, name, takes)?;
    if text.is_empty() {
        Err(format!("needs {name:?}, {}", takes.wants()))
    } else {
        Ok(text)
    }
}

pub(crate) fn plain(member: &str, name: &str) -> Result<String, String> {
    if is_plain_name(name) {
        Ok(name.to_string())
    } else {
        Err(format!(
            "{member:?} should be a name of small letters, digits and _, found {name:?}"
        ))
    }
}

pub(crate) fn name(members: &mut Members, member: &str) -> Result<String, String> {
    match members.text(member)? {
        "" => Ok(String::new()),
        name => plain(member, name),
    }
}

pub(crate) fn number(
    members: &mut Members,
    name: &str,
    [min, max]: [Hundredths; 2],
    default: Hundredths,
) -> Result<Hundredths, String> {
    Ok(match value(members, name, &Type::Fixed { min, max })? {
        Some(Value::Fixed(number)) => number,
        _ => default,
    })
}

pub(crate) fn needed_number(
    members: &mut Members,
    name: &str,
    [min, max]: [Hundredths; 2],
) -> Result<Hundredths, String> {
    match value(members, name, &Type::Fixed { min, max })? {
        Some(Value::Fixed(number)) => Ok(number),
        _ => Err(format!("needs {name:?}, a number")),
    }
}

pub(crate) fn yes_or_no(
    members: &mut Members,
    name: &str,
    default: bool,
) -> Result<bool, String> {
    Ok(match value(members, name, &Type::Flag)? {
        Some(Value::Flag(flag)) => flag,
        _ => default,
    })
}

pub(crate) fn chosen<T: Copy>(name: &str, found: &str, all: &[(&str, T)]) -> Result<T, String> {
    let known = all.iter().find(|(known, _)| *known == found);
    known.map(|(_, choice)| *choice).ok_or_else(|| {
        let names: Vec<&str> = all.iter().map(|(name, _)| *name).collect();
        format!(
            "{name:?} should be one of {}, found {found:?}",
            names.join(", ")
        )
    })
}

pub(crate) fn name_of<T: Copy + PartialEq>(choice: T, all: &[(&'static str, T)]) -> &'static str {
    let known = all.iter().find(|(_, known)| *known == choice);
    known.map_or("", |(name, _)| *name)
}

pub(crate) fn list<T>(
    members: &mut Members,
    name: &str,
    most: usize,
    read: impl Fn(&Json) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    let items = match members.take(name) {
        None => return Ok(Vec::new()),
        Some(Json::List(items)) => items,
        Some(other) => {
            return Err(format!("{name:?} should be a list, found {}", other.what()));
        }
    };
    if items.len() > most {
        return Err(format!("{name:?} holds {}, and up to {most}", items.len()));
    }
    let numbered = items.iter().enumerate();
    let read = numbered.map(|(place, item)| {
        read(item).map_err(|why| format!("{name:?}, number {}: {why}", place + 1))
    });
    read.collect()
}

pub(crate) fn nothing_else(members: Members) -> Result<(), String> {
    match members.rest().into_keys().next() {
        Some(unknown) => Err(format!("holds an unknown {unknown:?}")),
        None => Ok(()),
    }
}

pub(crate) fn unknown_members(extra: &BTreeMap<String, Json>) -> Vec<String> {
    let unknown = extra.keys();
    unknown
        .map(|name| format!("holds an unknown {name:?}"))
        .collect()
}

pub(crate) fn number_json(number: Hundredths) -> Json {
    Value::Fixed(number).to_json()
}

pub(crate) fn texts_json(texts: &[String]) -> Json {
    Json::List(texts.iter().cloned().map(Json::Text).collect())
}
