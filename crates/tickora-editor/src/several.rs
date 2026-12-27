use std::collections::HashSet;

use tickora_project::{Kinds, Level, Value};

use crate::fields::{Entry, Section, Slot, Target, sections};

pub(crate) const DIFFERS: &str = "Multiple Values";
const PARTS: usize = 3;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Shared {
    pub sections: Vec<Section>,
    differing: HashSet<(Slot, usize)>,
    changed: HashSet<Slot>,
}

fn part(value: &Value, part: usize) -> Option<Value> {
    match value {
        Value::Vector(parts) => parts.get(part).map(|part| Value::Fixed(*part)),
        Value::Color(parts) => parts.get(part).map(|part| Value::Real(*part)),
        whole => Some(whole.clone()),
    }
}

pub(crate) fn carried(own: &Value, from: &Value, part: Option<usize>) -> Value {
    match (own, from, part) {
        (Value::Vector(own), Value::Vector(from), Some(part)) if part < PARTS => {
            let mut parts = *own;
            parts[part] = from[part];
            Value::Vector(parts)
        }
        (Value::Color(own), Value::Color(from), Some(part)) if part < PARTS => {
            let mut parts = *own;
            parts[part] = from[part];
            Value::Color(parts)
        }
        _ => from.clone(),
    }
}

fn entry<'a>(sections: &'a [Section], like: &Entry) -> Option<&'a Entry> {
    let mut entries = sections.iter().flat_map(|section| &section.entries);
    entries.find(|entry| entry.slot == like.slot && entry.takes == like.takes)
}

pub(crate) fn value_of(
    level: &Level,
    kinds: &Kinds,
    target: &Target,
    slot: &Slot,
) -> Option<Value> {
    let sections = sections(level, kinds, target)?;
    let mut entries = sections.into_iter().flat_map(|section| section.entries);
    let entry = entries.find(|entry| entry.slot == *slot)?;
    Some(entry.value)
}

impl Shared {
    pub fn of(level: &Level, kinds: &Kinds, main: &Target, others: &[Target]) -> Option<Shared> {
        let mut shared = Shared {
            sections: sections(level, kinds, main)?,
            ..Shared::default()
        };
        if others.is_empty() {
            return Some(shared);
        }
        for section in &mut shared.sections {
            section.unknown.clear();
            section.entries.retain(|entry| entry.slot != Slot::Name);
        }
        for other in others {
            let theirs = sections(level, kinds, other)?;
            for section in &mut shared.sections {
                section
                    .entries
                    .retain(|mine| entry(&theirs, mine).is_some());
            }
            let mine = shared.sections.iter().flat_map(|section| &section.entries);
            for (mine, its) in mine.filter_map(|mine| Some((mine, entry(&theirs, mine)?))) {
                for at in 0..PARTS {
                    if part(&mine.value, at) != part(&its.value, at) {
                        shared.differing.insert((mine.slot.clone(), at));
                    }
                }
                if its.default.as_ref().is_some_and(|it| *it != its.value) {
                    shared.changed.insert(mine.slot.clone());
                }
            }
        }
        shared
            .sections
            .retain(|section| !section.entries.is_empty());
        Some(shared)
    }

    pub fn alone(sections: &[Section]) -> Shared {
        Shared {
            sections: sections.to_vec(),
            ..Shared::default()
        }
    }

    pub fn differs(&self, slot: &Slot, part: usize) -> bool {
        self.differing.contains(&(slot.clone(), part))
    }

    pub fn differs_anywhere(&self, slot: &Slot) -> bool {
        (0..PARTS).any(|part| self.differs(slot, part))
    }

    pub fn is_changed(&self, entry: &Entry) -> bool {
        let default = entry.default.as_ref();
        default.is_some_and(|default| *default != entry.value) || self.changed.contains(&entry.slot)
    }
}

#[cfg(test)]
mod tests {
    use tickora_project::{Hundredths, Object, ObjectId};

    use super::*;

    fn target(id: &str) -> Target {
        Target::Object(ObjectId::new(id).unwrap())
    }

    fn setting(name: &str) -> Slot {
        Slot::Setting(name.to_string())
    }

    fn room() -> (Level, Kinds) {
        let kinds = Kinds::engine();
        let mut level = Level::new("Room");
        for (id, kind, x) in [
            ("point_light-aaaa", "point_light", 0),
            ("point_light-bbbb", "point_light", 100),
            ("area-cccc", "area", 0),
        ] {
            let at = [x, 0, 0].map(Hundredths::whole);
            let mut object = Object::new(ObjectId::new(id).unwrap(), kind, at);
            if x == 100 {
                object.set(&kinds, "intensity", Value::Real(9.0)).unwrap();
            }
            level.insert(&kinds, object).unwrap();
        }
        (level, kinds)
    }

    #[test]
    fn only_what_differs_is_said_to_differ_and_each_part_for_itself() {
        let (level, kinds) = room();
        let main = target("point_light-aaaa");
        let shared = Shared::of(&level, &kinds, &main, &[target("point_light-bbbb")]).unwrap();
        assert!(shared.differs(&setting("intensity"), 0));
        assert!(!shared.differs(&setting("color"), 0));
        assert!(shared.differs(&Slot::Location, 0));
        assert!(!shared.differs(&Slot::Location, 1));
        assert!(shared.differs_anywhere(&Slot::Location));
        let entries = || shared.sections.iter().flat_map(|section| &section.entries);
        assert!(entries().all(|entry| entry.slot != Slot::Name));
        let mut bright = entries().filter(|entry| entry.slot == setting("intensity"));
        assert!(shared.is_changed(bright.next().unwrap()));
    }

    #[test]
    fn different_kinds_share_only_what_both_have() {
        let (level, kinds) = room();
        let main = target("point_light-aaaa");
        let shared = Shared::of(&level, &kinds, &main, &[target("area-cccc")]).unwrap();
        let slots = shared.sections.iter().flat_map(|section| &section.entries);
        let slots: Vec<Slot> = slots.map(|entry| entry.slot.clone()).collect();
        assert_eq!(slots, [Slot::Folder, Slot::Location, Slot::Rotation]);
    }

    #[test]
    fn one_part_goes_over_and_the_others_stay() {
        let [one, two, three] = [1, 2, 3].map(Hundredths::whole);
        let own = Value::Vector([one; 3]);
        let from = Value::Vector([two, three, two]);
        assert_eq!(
            carried(&own, &from, Some(1)),
            Value::Vector([one, three, one])
        );
        assert_eq!(carried(&own, &from, None), from);
        let lit = Value::Flag(true);
        assert_eq!(carried(&Value::Flag(false), &lit, Some(0)), lit);
    }
}
