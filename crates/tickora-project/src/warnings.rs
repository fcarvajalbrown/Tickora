use crate::animated_kind::{ANIMATED_MESH, ANIMATIONS};
use crate::error::Warning;
use crate::id::{LEVEL, ObjectId};
use crate::kind::{Kind, Kinds, Type, Value, no_longer_played};
use crate::level::{Level, Object};
use crate::line::{Line, no_such_event};
use crate::number::Hundredths;

const WALKING_PLAYER: Hundredths = Hundredths::whole(240);

struct Told<'a> {
    level: &'a Level,
    kinds: &'a Kinds,
    warnings: Vec<Warning>,
}

pub fn a(noun: &str) -> String {
    let article = if noun.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {noun}")
}

pub fn listed(names: &[&str], last: &str) -> String {
    match names {
        [] => "nothing".to_string(),
        [one] => one.to_string(),
        [rest @ .., end] => format!("{} {last} {end}", rest.join(", ")),
    }
}

impl Told<'_> {
    fn warn(&mut self, object: Option<&ObjectId>, reason: String) {
        self.warnings.push(Warning {
            object: object.map(ObjectId::to_string),
            reason,
        });
    }

    fn flag(&self, object: &Object, name: &str) -> bool {
        object.get(self.kinds, name) == Some(&Value::Flag(true))
    }

    fn text<'b>(&'b self, object: &'b Object, name: &str) -> &'b str {
        match object.get(self.kinds, name) {
            Some(Value::Text(text)) => text,
            _ => "",
        }
    }

    fn check_reference(&mut self, object: &Object, name: &str, id: &str, wanted: &[String]) {
        let there = ObjectId::new(id).ok().and_then(|id| self.level.object(&id));
        let is = match there {
            None => "which is not in this level".to_string(),
            Some(there)
                if wanted
                    .iter()
                    .any(|kind| kind == there.base_kind(self.kinds)) =>
            {
                return;
            }
            Some(there) => {
                let wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
                format!(
                    "which is {}; {} takes {}",
                    a(there.kind()),
                    a(object.kind()),
                    a(&listed(&wanted, "or"))
                )
            }
        };
        self.warn(Some(object.id()), format!("its {name} is {id:?}, {is}"));
    }

    fn check_settings(&mut self, object: &Object, kind: &Kind) {
        for name in object.settings().unknown(kind) {
            self.warn(
                Some(object.id()),
                format!("has an unknown setting {name:?}"),
            );
        }
        for setting in kind.settings() {
            if let Type::Object { kinds, .. } = &setting.takes {
                let id = self.text(object, &setting.name).to_string();
                if !id.is_empty() {
                    self.check_reference(object, &setting.name, &id, kinds);
                }
            }
        }
    }

    fn check_on(&mut self, id: Option<&ObjectId>, kind: &Kind, name: &str, lines: &[Line]) {
        let who = if id.is_none() { "the level " } else { "" };
        for line in lines {
            for unknown in line.unknown() {
                self.warn(
                    id,
                    format!("{who}holds an unknown {unknown:?} under \"on\""),
                );
            }
            if let Some(reason) = no_such_event(kind, name, line) {
                self.warn(id, format!("{who}{reason}"));
            }
        }
    }

    fn check_what_it_runs(&mut self, object: &Object) {
        let id = Some(object.id());
        let kinds = self.kinds;
        if object.base_kind(self.kinds) == "trigger"
            && object.lines(self.kinds).next().is_none()
            && self.text(object, "message").is_empty()
        {
            let reason = "runs no function and has no message, so it does nothing";
            self.warn(id, reason.to_string());
        }
        let loops: Vec<(&str, &str)> = match object.base_kind(kinds) {
            "sound" => vec![("loop", "finished")],
            ANIMATED_MESH => {
                let words = ANIMATIONS.iter();
                words.map(|it| (it.is_loop, it.finished)).collect()
            }
            _ => Vec::new(),
        };
        for (is_loop, finished) in loops {
            if !self.flag(object, is_loop) {
                continue;
            }
            for line in object.lines(kinds).filter(|line| line.when() == finished) {
                self.warn(
                    id,
                    format!(
                        "loops, so {finished:?} never happens, but {:?} waits for it",
                        line.run()
                    ),
                );
            }
        }
    }

    fn check_sense(&mut self, object: &Object) {
        let level = self.level;
        let mut others = level.objects();
        let reason = match object.base_kind(self.kinds) {
            "door"
                if !self.flag(object, "locked")
                    && ["key", "opens_with"]
                        .iter()
                        .any(|name| !self.text(object, name).is_empty()) =>
            {
                "has a key but is not locked"
            }
            "key"
                if !others.any(|door| {
                    door.base_kind(self.kinds) == "door"
                        && self.text(door, "key") == object.id().as_str()
                }) =>
            {
                "no door uses this key"
            }
            "trigger"
                if self.text(object, "who") == "creature"
                    && !others.any(|other| other.base_kind(self.kinds) == "creature") =>
            {
                "waits for a creature, but this level has none"
            }
            "creature" => match object.get(self.kinds, "hunt_speed") {
                Some(Value::Fixed(speed)) if *speed < WALKING_PLAYER => {
                    "is slower than a walking player and will not catch anyone"
                }
                _ => return,
            },
            _ => return,
        };
        self.warn(Some(object.id()), reason.to_string());
    }
}

impl Level {
    pub fn warnings(&self, kinds: &Kinds) -> Vec<Warning> {
        let mut told = Told {
            level: self,
            kinds,
            warnings: Vec::new(),
        };
        for name in self.extra.keys() {
            told.warn(None, format!("the level holds an unknown {name:?}"));
        }
        for name in self.world.unknown(kinds.world()) {
            told.warn(None, format!("the world has an unknown setting {name:?}"));
        }
        told.check_on(None, kinds.world(), LEVEL, &self.on);
        for object in self.objects() {
            let id = Some(object.id());
            for name in object.extra.keys() {
                told.warn(id, format!("holds an unknown {name:?}"));
            }
            match kinds.get(object.kind()) {
                None => {
                    let kind = object.kind();
                    let unknown = || format!("is of the unknown kind {kind:?}");
                    let reason = no_longer_played(kind).map_or_else(unknown, str::to_string);
                    told.warn(id, reason);
                }
                Some(kind) => {
                    told.check_settings(object, kind);
                    told.check_on(id, kind, kind.name(), object.on());
                    told.check_what_it_runs(object);
                    told.check_sense(object);
                }
            }
        }
        told.warnings
    }
}
