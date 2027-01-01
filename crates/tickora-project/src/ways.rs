use std::collections::BTreeSet;

use tickora_core::path::AssetPath;

use crate::command::{Command, Edit, Field};
use crate::error::Warning;
use crate::folder::level_name;
use crate::id::ObjectId;
use crate::item_file::{Items, item_file};
use crate::kind::{Kinds, Value};
use crate::level::{Level, Object};
use crate::project::Project;

const EXIT: &str = "exit";
const ARRIVAL: &str = "arrival";
const CREATURE: &str = "creature";
const LEADS_TO: &str = "leads_to";
const ARRIVES_AT: &str = "arrives_at";
pub const NAMES_AN_ITEM: [(&str, &str); 4] = [
    ("item", "item"),
    ("door", "opens_with"),
    ("zoom_area", "item"),
    ("loose_thing", "contains"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Way {
    pub exit: ObjectId,
    pub into: AssetPath,
    pub arrives_at: String,
}

fn text<'a>(object: &'a Object, kinds: &'a Kinds, name: &str) -> &'a str {
    match object.get(kinds, name) {
        Some(Value::Text(text)) => text,
        _ => "",
    }
}

fn of_base<'a>(
    level: &'a Level,
    kinds: &'a Kinds,
    base: &'static str,
) -> impl Iterator<Item = &'a Object> {
    level
        .objects()
        .filter(move |object| object.base_kind(kinds) == base)
}

fn shown(file: &AssetPath) -> &str {
    level_name(file).unwrap_or(file.as_str())
}

pub fn ways_out(level: &Level, kinds: &Kinds) -> Vec<Way> {
    let exits = of_base(level, kinds, EXIT);
    let ways = exits.filter_map(|exit| {
        Some(Way {
            exit: exit.id().clone(),
            into: AssetPath::new(text(exit, kinds, LEADS_TO)).ok()?,
            arrives_at: text(exit, kinds, ARRIVES_AT).to_string(),
        })
    });
    ways.collect()
}

pub fn arrivals<'a>(level: &'a Level, kinds: &'a Kinds) -> impl Iterator<Item = &'a Object> {
    of_base(level, kinds, ARRIVAL)
}

pub fn arrival<'a>(
    file: &AssetPath,
    level: &'a Level,
    kinds: &'a Kinds,
    wanted: &str,
) -> Result<Option<&'a Object>, String> {
    if wanted.is_empty() {
        return Ok(None);
    }
    if let Some(found) = arrivals(level, kinds).find(|it| it.id().as_str() == wanted) {
        return Ok(Some(found));
    }
    let mut named = arrivals(level, kinds).filter(|it| it.name == wanted);
    match (named.next(), named.next()) {
        (Some(found), None) => Ok(Some(found)),
        (Some(_), Some(_)) => Err(format!(
            "{} has two arrivals called {wanted:?}",
            shown(file)
        )),
        (None, _) => {
            let there = arrivals(level, kinds).map(|it| {
                let name = if it.name.is_empty() {
                    it.id().as_str()
                } else {
                    &it.name
                };
                format!("{name:?}")
            });
            let there: Vec<String> = there.collect();
            let there = match there.as_slice() {
                [] => "it has none".to_string(),
                there => format!("it has {}", there.join(", ")),
            };
            Err(format!(
                "arrives at {wanted:?}, but {} has no arrival with that name; {there}",
                shown(file)
            ))
        }
    }
}

fn name_to_arrive_at(level: &Level, kinds: &Kinds, id: &ObjectId, name: &str) -> String {
    let mut others = arrivals(level, kinds).filter(|it| it.id() != id);
    let is_taken = others.any(|it| it.name == name || it.id().as_str() == name);
    if name.is_empty() || is_taken {
        id.to_string()
    } else {
        name.to_string()
    }
}

fn is_left_alone(commands: &[Command], file: &AssetPath, exit: &ObjectId) -> bool {
    let touches = |edit: &Edit| match edit {
        Edit::DeleteFile | Edit::MoveFile(_) => true,
        Edit::Delete(id) => id == exit,
        Edit::Change(id, Field::Setting(name, _)) => {
            id == exit && [LEADS_TO, ARRIVES_AT].contains(&name.as_str())
        }
        _ => false,
    };
    let mut own = commands.iter().filter(|command| command.file == *file);
    !own.any(|command| touches(&command.edit))
}

pub fn exits_that_follow(project: &Project, commands: &[Command]) -> Vec<Command> {
    let kinds = project.kinds();
    let mut more = Vec::new();
    for command in commands {
        let Edit::Change(id, Field::Name(name)) = &command.edit else {
            continue;
        };
        let Some(level) = project.level(&command.file) else {
            continue;
        };
        let mut all = arrivals(level, kinds);
        let Some(before) = all.find(|it| it.id() == id).map(|it| &it.name) else {
            continue;
        };
        let was_found = arrival(&command.file, level, kinds, before);
        let is_it = matches!(was_found, Ok(Some(found)) if found.id() == id);
        if !is_it || before == name {
            continue;
        }
        let after = Value::Text(name_to_arrive_at(level, kinds, id, name));
        let played = project.levels();
        let played = played.filter(|(_, from)| from.no_longer_played(kinds).is_none());
        for (file, from) in played {
            let ways = ways_out(from, kinds).into_iter();
            let ways = ways.filter(|way| way.into == command.file && way.arrives_at == *before);
            for way in ways.filter(|way| is_left_alone(commands, file, &way.exit)) {
                let field = Field::Setting(ARRIVES_AT.to_string(), Some(after.clone()));
                more.push(Command::new(file, Edit::Change(way.exit, field)));
            }
        }
    }
    more
}

pub fn exits_that_stay(project: &Project, into: &AssetPath, name: &str) -> Vec<AssetPath> {
    let kinds = project.kinds();
    let leads_there = |way: &Way| way.into == *into && way.arrives_at == name;
    let kept = project.levels().filter(|(_, from)| {
        from.no_longer_played(kinds).is_some() && ways_out(from, kinds).iter().any(leads_there)
    });
    kept.map(|(file, _)| file.clone()).collect()
}

pub fn wrong_way(way: &Way, into: Option<(&Level, &Kinds)>) -> Option<String> {
    let Some((into, kinds)) = into else {
        return Some(format!(
            "leads to {}, which is not in this project",
            way.into
        ));
    };
    if let Some(reason) = into.no_longer_played(kinds) {
        return Some(format!("leads to a level that cannot be played: {reason}"));
    }
    arrival(&way.into, into, kinds, &way.arrives_at).err()
}

pub fn without_effect(level: &Level, kinds: &Kinds) -> Vec<Warning> {
    let exits = of_base(level, kinds, EXIT);
    let warnings = exits.filter_map(|exit| {
        let is_set = |name: &str| !text(exit, kinds, name).is_empty();
        let kind = kinds.get(exit.kind())?;
        let has_an_ending = exit.settings().get(kind, "ending").is_some_and(|ending| {
            Some(ending)
                != kind
                    .setting("ending")
                    .and_then(|setting| setting.default.as_ref())
        });
        let reason = if is_set(ARRIVES_AT) && !is_set(LEADS_TO) {
            "names an arrival but no level, so it wins the game"
        } else if is_set(LEADS_TO) && has_an_ending {
            "leads to another level, so its ending is never shown"
        } else {
            return None;
        };
        Some(Warning {
            object: Some(exit.id().to_string()),
            reason: reason.to_string(),
        })
    });
    warnings.collect()
}

fn bodies<'a>(level: &'a Level, kinds: &'a Kinds) -> impl Iterator<Item = (&'a Object, &'a str)> {
    let creatures = of_base(level, kinds, CREATURE);
    creatures.map(|creature| (creature, text(creature, kinds, "comes_along")))
}

pub fn about_creatures_that_come_along<'a>(
    file: &AssetPath,
    (level, kinds): (&Level, &Kinds),
    others: impl Iterator<Item = (&'a Level, &'a Kinds)>,
) -> Vec<Warning> {
    let elsewhere: BTreeSet<&str> = others
        .flat_map(|(level, kinds)| bodies(level, kinds))
        .map(|(_, name)| name)
        .collect();
    let mut seen = BTreeSet::new();
    let warnings = bodies(level, kinds).filter_map(|(creature, name)| {
        let reason = if name.is_empty() {
            let kind = kinds.get(creature.kind())?;
            let set = creature.settings().get(kind, "comes_after")?;
            let usual = kind.setting("comes_after")?.default.as_ref()?;
            if set == usual {
                return None;
            }
            "has no name under \"comes_along\", so it stays in its level".to_string()
        } else if !seen.insert(name) {
            format!(
                "{} has two creatures that come along as {name:?}; one creature has one body in a level",
                shown(file)
            )
        } else if !elsewhere.contains(name) {
            format!(
                "comes along as {name:?}, but no other level has a creature of that name, so it never leaves"
            )
        } else {
            return None;
        };
        Some(Warning {
            object: Some(creature.id().to_string()),
            reason,
        })
    });
    warnings.collect()
}

pub fn unknown_items(level: &Level, kinds: &Kinds, items: &Items) -> Vec<Warning> {
    let warnings = level.objects().filter_map(|object| {
        let base = object.base_kind(kinds);
        let (_, setting) = NAMES_AN_ITEM.iter().find(|(kind, _)| *kind == base)?;
        let item = text(object, kinds, setting);
        let reason = if item.is_empty() && base == "item" {
            "names no item, so it cannot be taken".to_string()
        } else if item.is_empty() || items.get(item).is_some() {
            return None;
        } else {
            format!(
                "names the item {item:?}, but there is no {} in this project",
                item_file(item)
            )
        };
        Some(Warning {
            object: Some(object.id().to_string()),
            reason,
        })
    });
    warnings.collect()
}

impl Project {
    pub fn wrong_way(&self, way: &Way) -> Option<String> {
        let into = self.level(&way.into).map(|into| (into, self.kinds()));
        wrong_way(way, into)
    }

    pub fn way_warnings(&self, file: &AssetPath) -> Vec<Warning> {
        let Some(level) = self.level(file) else {
            return Vec::new();
        };
        let ways = ways_out(level, self.kinds()).into_iter();
        let wrong = ways.filter_map(|way| {
            Some(Warning {
                reason: self.wrong_way(&way)?,
                object: Some(way.exit.to_string()),
            })
        });
        let others = self.levels().filter(|(other, _)| *other != file);
        let others = others.map(|(_, level)| (level, self.kinds()));
        let level = (level, self.kinds());
        wrong
            .chain(without_effect(level.0, level.1))
            .chain(about_creatures_that_come_along(file, level, others))
            .collect()
    }
}

pub fn reached_from<E>(
    first: &AssetPath,
    mut leads_to: impl FnMut(&AssetPath) -> Result<Vec<AssetPath>, E>,
) -> Result<BTreeSet<AssetPath>, E> {
    let mut reached = BTreeSet::from([first.clone()]);
    let mut left = vec![first.clone()];
    while let Some(file) = left.pop() {
        for into in leads_to(&file)? {
            if reached.insert(into.clone()) {
                left.push(into);
            }
        }
    }
    Ok(reached)
}
