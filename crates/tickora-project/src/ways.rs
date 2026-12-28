use std::collections::BTreeSet;

use tickora_core::path::AssetPath;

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
const LETTERS: &str = "tiles";
pub const NAMES_AN_ITEM: [(&str, &str); 2] = [("item", "item"), ("door", "opens_with")];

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

fn is_drawn_with_letters(level: &Level, kinds: &Kinds) -> bool {
    of_base(level, kinds, LETTERS).next().is_some()
}

fn shown(file: &AssetPath) -> &str {
    level_name(file).unwrap_or(file.as_str())
}

pub fn ways_out(level: &Level, kinds: &Kinds) -> Vec<Way> {
    let exits = of_base(level, kinds, EXIT);
    let ways = exits.filter_map(|exit| {
        Some(Way {
            exit: exit.id().clone(),
            into: AssetPath::new(text(exit, kinds, "leads_to")).ok()?,
            arrives_at: text(exit, kinds, "arrives_at").to_string(),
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

pub fn wrong_way(
    file: &AssetPath,
    (from, kinds): (&Level, &Kinds),
    way: &Way,
    into: Option<(&Level, &Kinds)>,
) -> Option<String> {
    let Some((into, kinds_there)) = into else {
        return Some(format!(
            "leads to {}, which is not in this project",
            way.into
        ));
    };
    for (file, level, kinds) in [(file, from, kinds), (&way.into, into, kinds_there)] {
        if is_drawn_with_letters(level, kinds) {
            return Some(format!(
                "{} is drawn with letters, so it cannot be one of several levels",
                shown(file)
            ));
        }
    }
    arrival(&way.into, into, kinds_there, &way.arrives_at).err()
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
        let reason = if is_set("arrives_at") && !is_set("leads_to") {
            "names an arrival but no level, so it wins the game"
        } else if is_set("leads_to") && has_an_ending {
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
    pub fn wrong_way(&self, file: &AssetPath, way: &Way) -> Option<String> {
        let into = self.level(&way.into).map(|into| (into, self.kinds()));
        wrong_way(file, (self.level(file)?, self.kinds()), way, into)
    }

    pub fn way_warnings(&self, file: &AssetPath) -> Vec<Warning> {
        let Some(level) = self.level(file) else {
            return Vec::new();
        };
        let ways = ways_out(level, self.kinds()).into_iter();
        let wrong = ways.filter_map(|way| {
            Some(Warning {
                reason: self.wrong_way(file, &way)?,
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
