use std::collections::BTreeMap;

use crate::error::LevelError;
use crate::id::ObjectId;
use crate::json::{Fault, Json};
use crate::kind::{Kinds, vector};
use crate::level::{Level, Object};
use crate::line::Line;
use crate::settings::Settings;
use crate::taken;
use crate::write::{FORMAT, VERSION};

const BYTE_ORDER_MARK: &str = "\u{feff}";
const CONFLICT: &str = "<<<<<<< ";

pub(crate) struct Members<'a>(BTreeMap<&'a str, &'a Json>);

impl<'a> Members<'a> {
    pub(crate) fn of(json: &'a Json) -> Result<Members<'a>, String> {
        match json {
            Json::Object(members) => Ok(Members(
                members
                    .iter()
                    .map(|(name, item)| (name.as_str(), item))
                    .collect(),
            )),
            other => Err(format!("should be an object, found {}", other.what())),
        }
    }

    pub(crate) fn need(&mut self, name: &str) -> Result<&'a Json, String> {
        self.0
            .remove(name)
            .ok_or_else(|| format!("has no {name:?}"))
    }

    pub(crate) fn take(&mut self, name: &str) -> Option<&'a Json> {
        self.0.remove(name)
    }

    pub(crate) fn text(&mut self, name: &str) -> Result<&'a str, String> {
        match self.0.remove(name) {
            None => Ok(""),
            Some(json) => as_text(name, json),
        }
    }

    pub(crate) fn flag(&mut self, name: &str) -> Result<bool, String> {
        match self.0.remove(name) {
            None => Ok(false),
            Some(Json::Flag(flag)) => Ok(*flag),
            Some(json) => Err(format!(
                "{name:?} should be true or false, found {}",
                json.what()
            )),
        }
    }

    fn lines(&mut self) -> Result<Vec<Line>, String> {
        self.0.remove("on").map_or(Ok(Vec::new()), Line::read_list)
    }

    pub(crate) fn rest(self) -> BTreeMap<String, Json> {
        self.0
            .into_iter()
            .map(|(name, json)| (name.to_string(), json.clone()))
            .collect()
    }
}

fn as_text<'a>(name: &str, json: &'a Json) -> Result<&'a str, String> {
    json.text()
        .ok_or_else(|| format!("{name:?} should be text, found {}", json.what()))
}

fn line_of(text: &str, offset: usize) -> usize {
    text[..offset].matches('\n').count() + 1
}

fn last_id(text: &str) -> Option<String> {
    text.rmatch_indices("\"id\"").find_map(|(at, key)| {
        let value = text[at + key.len()..].trim_start().strip_prefix(':')?;
        let value = value.trim_start().strip_prefix('"')?;
        let end = value.find(['"', '\n']).unwrap_or(value.len());
        (end > 0).then(|| value[..end].to_string())
    })
}

fn broken(text: &str, fault: Fault) -> LevelError {
    let conflict = text
        .match_indices(CONFLICT)
        .map(|(at, _)| at)
        .find(|at| *at == 0 || text[..*at].ends_with('\n'));
    let (offset, reason) = match conflict {
        Some(at) => (at, "has a Git conflict that is not settled".to_string()),
        None => (fault.offset, fault.reason),
    };
    LevelError {
        object: last_id(&text[..offset]),
        line: Some(line_of(text, offset)),
        reason,
    }
}

pub(crate) fn check_format(
    json: &Json,
    format: &str,
    reads: u32,
    what: &str,
) -> Result<(), String> {
    let text = as_text("format", json)?;
    let version = text
        .strip_prefix(format)
        .and_then(|rest| rest.strip_prefix(' '))
        .and_then(|version| version.parse::<u32>().ok())
        .ok_or_else(|| format!("is not a Tickora {what}; its format is {text:?}"))?;
    if version == reads {
        Ok(())
    } else {
        let help = if version > reads {
            "A newer Tickora made it"
        } else {
            "Open the project in the editor to convert it"
        };
        Err(format!(
            "is a {what} of format {version}; this Tickora reads format {reads}. {help}"
        ))
    }
}

fn describe(position: usize, json: &Json) -> String {
    let part = |name: &str| match json {
        Json::Object(members) => members
            .iter()
            .find(|(found, _)| found == name)
            .and_then(|(_, item)| item.text())
            .map(|text| format!(" {name} {text:?}")),
        _ => None,
    };
    let known: String = ["kind", "name"].into_iter().filter_map(part).collect();
    format!("object number {}{known}", position + 1)
}

pub(crate) fn read_id(json: &Json) -> Result<ObjectId, String> {
    let id = Members::of(json)?.need("id")?;
    ObjectId::new(as_text("id", id)?)
}

pub(crate) fn read_object(kinds: &Kinds, id: ObjectId, json: &Json) -> Result<Object, String> {
    if let Some(name) = json.repeated_name() {
        return Err(format!("has {name:?} twice"));
    }
    let mut members = Members::of(json)?;
    members.need("id")?;
    let kind = as_text("kind", members.need("kind")?)?;
    let place = |name: &str, json: &Json| {
        vector(json)
            .ok_or_else(|| format!("{name:?} should be three numbers up to 10000000 either way"))
    };
    let at = place("at", members.need("at")?)?;
    let mut object = Object::new(id, kind, at);
    if let Some(turn) = members.0.remove("turn") {
        object.turn = place("turn", turn)?;
    }
    object.name = members.text("name")?.to_string();
    object.folder = members.text("folder")?.to_string();
    let none = Json::Object(Vec::new());
    let set = members.0.remove("set").unwrap_or(&none);
    object.settings = Settings::read(kinds.get(kind), set)?;
    object.on = members.lines()?;
    object.extra = members.rest();
    Ok(object)
}

pub(crate) fn parse(bytes: &[u8]) -> Result<Json, LevelError> {
    let text = std::str::from_utf8(bytes).map_err(|error| {
        let good = String::from_utf8_lossy(&bytes[..error.valid_up_to()]);
        LevelError {
            object: last_id(&good),
            line: Some(line_of(&good, good.len())),
            reason: "is not UTF-8 text".to_string(),
        }
    })?;
    let text = text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text);
    Json::parse(text).map_err(|fault| broken(text, fault))
}

pub(crate) fn kind_of(bytes: &[u8], id: &str) -> Option<String> {
    let json = parse(bytes).ok()?;
    let Json::List(items) = Members::of(&json).ok()?.take("objects")? else {
        return None;
    };
    items.iter().find_map(|item| {
        let mut members = Members::of(item).ok()?;
        let is_it = members.text("id").ok()? == id;
        let kind = members.text("kind").ok()?;
        is_it.then(|| kind.to_string())
    })
}

impl Level {
    pub fn read(kinds: &Kinds, bytes: &[u8]) -> Result<Level, LevelError> {
        let json = parse(bytes)?;
        let mut members = Members::of(&json).map_err(LevelError::new)?;
        let format = members.need("format").map_err(LevelError::new)?;
        check_format(format, FORMAT, VERSION, "level").map_err(LevelError::new)?;
        let list = members.need("objects").map_err(LevelError::new)?;
        let Json::List(items) = list else {
            return Err(LevelError::new(format!(
                "\"objects\" should be a list, found {}",
                list.what()
            )));
        };

        let mut level = Level::new(members.text("name").map_err(LevelError::new)?);
        let on = members.lines();
        level.on = on.map_err(|reason| LevelError::about("the level", reason))?;
        for (position, item) in items.iter().enumerate() {
            let id = read_id(item)
                .map_err(|reason| LevelError::about(describe(position, item), reason))?;
            let is_new = level.object(&id).is_none();
            let read = read_object(kinds, id.clone(), item);
            read.map_err(|reason| LevelError::about(&id, reason))
                .and_then(|object| level.insert(kinds, object))
                .map_err(|error| match taken::what_to_rename(kinds, item) {
                    Some(advice) if is_new => LevelError {
                        reason: format!("{}. {advice}", error.reason),
                        ..error
                    },
                    _ => error,
                })?;
        }
        if let Some(name) = json.repeated_name() {
            return Err(LevelError::new(format!("has {name:?} twice")));
        }
        if let Some(world) = members.0.remove("world") {
            level.world = Settings::read(Some(kinds.world()), world)
                .map_err(|reason| LevelError::about("the world", reason))?;
        }
        level.extra = members.rest();
        Ok(level)
    }
}
