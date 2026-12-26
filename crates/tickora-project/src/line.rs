use std::collections::{BTreeMap, BTreeSet};

use crate::json::Json;
use crate::kind::{Kind, is_plain_name};
use crate::warnings::{a, listed};
use crate::{read, write};

pub const MOST_LINES: usize = 64;
pub const MOST_LINES_IN_LEVEL: usize = 4_096;

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    when: String,
    run: String,
    once: bool,
    extra: BTreeMap<String, Json>,
}

fn plain_name(member: &str, name: &str) -> Result<String, String> {
    if is_plain_name(name) {
        Ok(name.to_string())
    } else {
        Err(format!(
            "{member:?} should be a name of small letters, digits and _, found {name:?}"
        ))
    }
}

impl Line {
    pub fn new(when: &str, run: &str, once: bool) -> Result<Line, String> {
        Ok(Line {
            when: plain_name("when", when)?,
            run: plain_name("run", run)?,
            once,
            extra: BTreeMap::new(),
        })
    }

    pub fn when(&self) -> &str {
        &self.when
    }

    pub fn run(&self) -> &str {
        &self.run
    }

    pub(crate) fn is_same(&self, other: &Line) -> bool {
        (&self.when, &self.run) == (&other.when, &other.run)
    }

    pub fn once(&self) -> bool {
        self.once
    }

    #[must_use]
    pub fn with_once(mut self, once: bool) -> Line {
        self.once = once;
        self
    }

    pub fn with_run(mut self, run: &str) -> Result<Line, String> {
        self.run = plain_name("run", run)?;
        Ok(self)
    }

    pub(crate) fn unknown(&self) -> impl Iterator<Item = &String> {
        self.extra.keys()
    }

    fn read(json: &Json) -> Result<Line, String> {
        let mut members = read::Members::of(json)?;
        members.need("when")?;
        members.need("run")?;
        let mut members = read::Members::of(json)?;
        let line = Line::new(
            members.text("when")?,
            members.text("run")?,
            members.flag("once")?,
        )?;
        Ok(Line {
            extra: members.rest(),
            ..line
        })
    }

    pub fn read_list(json: &Json) -> Result<Vec<Line>, String> {
        let Json::List(items) = json else {
            return Err(format!("\"on\" should be a list, found {}", json.what()));
        };
        let read = |(place, item)| {
            Line::read(item).map_err(|reason| format!("\"on\", line {}: {reason}", place + 1))
        };
        let lines: Vec<Line> = items
            .iter()
            .enumerate()
            .map(read)
            .collect::<Result<_, _>>()?;
        check(&lines)?;
        Ok(lines)
    }

    pub fn to_json(&self) -> Json {
        let mut members = write::Members::default();
        members.add_text("when", &self.when);
        members.add_text("run", &self.run);
        if self.once {
            members.add("once", Json::Flag(true));
        }
        members.finish(&self.extra)
    }
}

pub(crate) fn list_json(lines: &[Line]) -> Json {
    Json::List(lines.iter().map(Line::to_json).collect())
}

pub(crate) fn check(lines: &[Line]) -> Result<(), String> {
    if lines.len() > MOST_LINES {
        return Err(format!(
            "\"on\" holds {} lines; an object holds up to {MOST_LINES}",
            lines.len()
        ));
    }
    let mut known = BTreeSet::new();
    match lines.iter().find(|it| !known.insert((&it.when, &it.run))) {
        Some(Line { when, run, .. }) => Err(format!("runs {run:?} twice when {when:?}")),
        None => Ok(()),
    }
}

pub(crate) fn no_such_event(kind: &Kind, name: &str, line: &Line) -> Option<String> {
    let events: Vec<&str> = kind.events().iter().map(|it| it.name.as_str()).collect();
    if events.contains(&line.when()) {
        return None;
    }
    if events.is_empty() {
        return Some(format!(
            "waits for {:?}, but {} has no events",
            line.when,
            a(name)
        ));
    }
    Some(format!(
        "waits for {:?}, which {} does not have; it has {}",
        line.when,
        a(name),
        listed(&events, "and")
    ))
}

pub(crate) fn check_new(
    kind: Option<&Kind>,
    name: &str,
    old: &[Line],
    new: &[Line],
) -> Result<(), String> {
    check(new)?;
    let is_old = |line: &Line| old.iter().any(|it| it.is_same(line));
    for line in new.iter().filter(|line| !is_old(line)) {
        let kind = kind.ok_or_else(|| format!("the kind {name:?} is not known here"))?;
        if let Some(reason) = no_such_event(kind, name, line) {
            return Err(reason);
        }
    }
    Ok(())
}
