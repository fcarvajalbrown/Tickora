use std::collections::{BTreeMap, BTreeSet};

use tickora_core::path::AssetPath;

use crate::command::Field;
use crate::difference::fields;
use crate::id::ObjectId;
use crate::kind::{Kinds, Value, vector_json};
use crate::level::{Level, Object};
use crate::line::Line;
use crate::settings::Settings;

const LONGEST_SHOWN: usize = 60;
const WHOLE_FILE: &str = "the whole file";
const WHOLE_OBJECT: &str = "the whole object";
const USUAL: &str = "the usual";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    Mine,
    Theirs,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    pub file: AssetPath,
    pub what: String,
    pub mine: String,
    pub theirs: String,
}

pub(crate) struct Joining<'a> {
    pub file: &'a AssetPath,
    pub kinds: &'a Kinds,
    pub keep: Keep,
    pub clashes: Vec<Clash>,
}

fn short(text: String) -> String {
    if text.chars().count() <= LONGEST_SHOWN {
        return text;
    }
    let start: String = text.chars().take(LONGEST_SHOWN).collect();
    format!("{start}...")
}

fn setting(settings: &Settings, name: &str) -> Option<Value> {
    let mut written = settings.written();
    let found = written.find(|(known, _)| *known == name);
    found.map(|(_, value)| value.clone())
}

fn says_value(value: &Option<Value>) -> String {
    let text = value.as_ref().map(|value| value.to_json().compact());
    short(text.unwrap_or_else(|| USUAL.to_string()))
}

fn says_lines(lines: &[Line]) -> String {
    counted(lines.len())
}

fn counted(lines: usize) -> String {
    match lines {
        1 => "1 line".to_string(),
        count => format!("{count} lines"),
    }
}

fn says_text(text: &Option<&str>) -> String {
    let count = text.map(|text| counted(text.lines().count()));
    count.unwrap_or_else(|| "deleted".to_string())
}

fn says_level(level: &Option<&Level>) -> String {
    match level.map(|level| level.objects().len()) {
        None => "deleted".to_string(),
        Some(1) => "1 object".to_string(),
        Some(count) => format!("{count} objects"),
    }
}

fn says_object(object: &Option<&Object>) -> String {
    let there = if object.is_some() { "there" } else { "deleted" };
    there.to_string()
}

fn named(object: &Object) -> String {
    if object.name.is_empty() {
        object.id().to_string()
    } else {
        object.name.clone()
    }
}

fn is_same_field(one: &Field, other: &Field) -> bool {
    match (one, other) {
        (Field::Setting(one, _), Field::Setting(other, _)) => one == other,
        _ => std::mem::discriminant(one) == std::mem::discriminant(other),
    }
}

fn field_name(field: &Field) -> &str {
    match field {
        Field::Name(_) => "name",
        Field::Folder(_) => "folder",
        Field::At(_) => "location",
        Field::Turn(_) => "rotation",
        Field::On(_) => "what happens",
        Field::Setting(name, _) => name,
    }
}

fn says_field(field: &Field) -> String {
    match field {
        Field::Name(text) | Field::Folder(text) => short(format!("{text:?}")),
        Field::At(parts) | Field::Turn(parts) => vector_json(parts).compact(),
        Field::On(lines) => says_lines(lines),
        Field::Setting(_, value) => says_value(value),
    }
}

impl Joining<'_> {
    fn clash(&mut self, what: String, mine: String, theirs: String) -> bool {
        self.clashes.push(Clash {
            file: self.file.clone(),
            what,
            mine,
            theirs,
        });
        self.keep == Keep::Theirs
    }

    fn takes<T: PartialEq>(
        &mut self,
        [base, mine, theirs]: [&T; 3],
        what: impl FnOnce() -> String,
        says: impl Fn(&T) -> String,
    ) -> bool {
        if theirs == base || theirs == mine {
            false
        } else if mine == base {
            true
        } else {
            self.clash(what(), says(mine), says(theirs))
        }
    }

    pub fn text(&mut self, versions: [Option<&str>; 3]) -> Option<String> {
        let [base, mine, theirs] = &versions;
        let takes = self.takes(
            [base, mine, theirs],
            || WHOLE_FILE.to_string(),
            |text| says_text(text),
        );
        let kept = if takes { theirs } else { mine };
        kept.map(str::to_string)
    }

    pub fn level(&mut self, versions: [Option<&Level>; 3]) -> Option<Level> {
        let whole = |joining: &mut Self| {
            let [base, mine, theirs] = &versions;
            let takes = joining.takes(
                [base, mine, theirs],
                || WHOLE_FILE.to_string(),
                |level| says_level(level),
            );
            let kept = if takes { theirs } else { mine };
            kept.cloned()
        };
        let [Some(base), Some(mine), Some(theirs)] = versions else {
            return whole(self);
        };
        if mine == base || theirs == base || mine == theirs {
            return whole(self);
        }
        let before = self.clashes.len();
        let joined = self.parts([base, mine, theirs]);
        let bytes = joined.write().into_bytes();
        if Level::read(self.kinds, &bytes).is_ok() {
            return Some(joined);
        }
        self.clashes.truncate(before);
        whole(self)
    }

    fn settings(&mut self, [base, mine, theirs]: [&Settings; 3]) -> Settings {
        let mut joined = mine.clone();
        let written = base.written().chain(theirs.written());
        let names: BTreeSet<&str> = written.map(|(name, _)| name).collect();
        for name in names {
            let [base, mine, wanted] = [base, mine, theirs].map(|it| setting(it, name));
            let what = || format!("the level: {name}");
            if self.takes([&base, &mine, &wanted], what, says_value) {
                joined.swap(name, wanted);
            }
        }
        joined
    }

    fn parts(&mut self, [base, mine, theirs]: [&Level; 3]) -> Level {
        let mut joined = mine.clone();
        let names = [&base.name, &mine.name, &theirs.name];
        let what = || "the level: name".to_string();
        if self.takes(names, what, |name| short(format!("{name:?}"))) {
            joined.name = theirs.name.clone();
        }
        joined.world = self.settings([&base.world, &mine.world, &theirs.world]);
        let what = || "the level: what happens".to_string();
        if self.takes([&base.on, &mine.on, &theirs.on], what, |on| says_lines(on)) {
            joined.on = theirs.on.clone();
        }
        if theirs.extra != base.extra {
            joined.extra = theirs.extra.clone();
        }
        let ids: BTreeSet<&ObjectId> = base.objects.keys().chain(theirs.objects.keys()).collect();
        let mut objects: BTreeMap<ObjectId, Object> = std::mem::take(&mut joined.objects);
        for id in ids {
            let versions = [base, mine, theirs].map(|level| level.object(id));
            match self.object(versions) {
                Some(object) => objects.insert(id.clone(), object),
                None => objects.remove(id),
            };
        }
        joined.objects = objects;
        joined
    }

    fn object(&mut self, versions: [Option<&Object>; 3]) -> Option<Object> {
        if let [Some(base), Some(mine), Some(theirs)] = versions
            && base.kind() == mine.kind()
            && mine.kind() == theirs.kind()
        {
            return Some(self.fields([base, mine, theirs]));
        }
        let [base, mine, theirs] = &versions;
        let what = || {
            let object = mine.or(*theirs).or(*base);
            format!("{}: {WHOLE_OBJECT}", object.map(named).unwrap_or_default())
        };
        let takes = self.takes([base, mine, theirs], what, |object| says_object(object));
        let kept = if takes { theirs } else { mine };
        kept.cloned()
    }

    fn fields(&mut self, [base, mine, theirs]: [&Object; 3]) -> Object {
        let mut joined = mine.clone();
        let ours = fields(base, mine);
        for field in fields(base, theirs) {
            let same = ours.iter().find(|it| is_same_field(it, &field));
            let takes = match same {
                None => true,
                Some(same) if *same == field => false,
                Some(same) => {
                    let what = format!("{}: {}", named(mine), field_name(&field));
                    self.clash(what, says_field(same), says_field(&field))
                }
            };
            if takes {
                joined.swap(field);
            }
        }
        if theirs.extra != base.extra {
            joined.extra = theirs.extra.clone();
        }
        joined
    }
}
