use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use tickora_core::path::AssetPath;
use tickora_project::graph::{Input, MOST_INPUTS, Sort};
use tickora_project::{
    Kind, Kinds, Level, Object, ObjectId, Project, SCRIPT_FOLDER, Saving, Type, Value, a, graph_of,
    is_graph, is_shared, kind_file, listed, script_of,
};

use crate::graph::{SHARED, all_it_takes};
use crate::uses::{self, Function, Origin, Thing, Use, What};
use crate::words::{CANCELS, IS_CREATURE, IS_PLAYER, SETTING, WORDS};
use crate::{Language, graph_uses};

const RUN: &str = "run";
const PLAYS_WITHOUT_AN_END: [&str; 12] = [
    "point_light",
    "spot_light",
    "save_place",
    "checkpoint",
    "echo_zone",
    "stick_area",
    "water",
    "zoom_area",
    "rope",
    "rail",
    "cart",
    "trolley",
];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BoxOf {
    pub function: String,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Found {
    pub file: Option<String>,
    pub line: Option<usize>,
    pub at_box: Option<BoxOf>,
    pub object: Option<String>,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    pub name: String,
    pub file: String,
    pub line: Option<usize>,
    pub takes: Vec<Input>,
    pub gives: Option<Sort>,
    pub run_by: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Checked {
    pub found: Vec<Found>,
    pub functions: Vec<Known>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Caller {
    Level,
    Object(ObjectId),
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Runs {
    by: BTreeSet<Caller>,
    happens: bool,
    me_is_unknown: bool,
    who_is_unknown: bool,
}

enum Lookup {
    One(usize),
    Unsuitable(usize),
    Several,
    Nowhere,
}

struct Check<'a> {
    level: &'a Level,
    kinds: &'a Kinds,
    now: Option<BoxOf>,
    functions: Vec<Function>,
    runs: Vec<Runs>,
    is_broken: bool,
    found: BTreeSet<Found>,
}

impl fmt::Display for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(file) = &self.file {
            write!(f, "{file}")?;
            if let Some(line) = self.line {
                write!(f, " line {line}")?;
            }
            if let Some(at) = &self.at_box {
                write!(f, ", {:?}, box {}", at.function, at.id)?;
            }
            write!(f, ": ")?;
        }
        if let Some(object) = &self.object {
            write!(f, "{object} ")?;
        }
        f.write_str(&self.reason)
    }
}

fn steps_between(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, one) in a.chars().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, other) in b.iter().enumerate() {
            let changed = corner + usize::from(one != *other);
            corner = row[j + 1];
            row[j + 1] = changed.min(row[j] + 1).min(corner + 1);
        }
    }
    row[b.len()]
}

fn did_you_mean<'a>(wanted: &str, known: impl Iterator<Item = &'a str>) -> String {
    let near = wanted.chars().count() / 3 + 1;
    known
        .map(|name| (steps_between(wanted, name), name))
        .filter(|(steps, _)| *steps <= near)
        .min()
        .map(|(_, name)| format!("; did you mean {name:?}?"))
        .unwrap_or_default()
}

fn place(function: &Function) -> String {
    match function.line {
        Some(line) => format!("{} line {line}", function.file),
        None => function.file.clone(),
    }
}

fn label(object: &Object) -> String {
    if object.name.is_empty() {
        object.id().to_string()
    } else {
        format!("{:?}", object.name)
    }
}

fn full_name(object: &Object) -> String {
    if object.name.is_empty() {
        object.id().to_string()
    } else {
        format!("{:?} ({})", object.name, object.id())
    }
}

fn actions(kind: &Kind) -> Vec<&str> {
    let names = kind.actions().iter().map(|it| it.name.as_str());
    let (common, own): (Vec<_>, Vec<_>) =
        names.partition(|name| ["switch_on", "switch_off"].contains(name));
    own.into_iter().chain(common).collect()
}

fn readings(kind: &Kind) -> Vec<&str> {
    let names = kind.readings().iter().map(|it| it.name.as_str());
    let (common, own): (Vec<_>, Vec<_>) = names.partition(|name| *name == "is_on");
    own.into_iter().chain(common).collect()
}

fn has(kind: &Kind, word: &str, is_action: bool) -> bool {
    let words = if is_action {
        actions(kind)
    } else {
        readings(kind)
    };
    words.contains(&word) || (!is_action && [IS_PLAYER, IS_CREATURE].contains(&word))
}

fn unreadable(kind: &Kind, name: &str) -> Option<String> {
    let Some(setting) = kind.setting(name) else {
        let names = kind.settings().map(|it| it.name.as_str());
        return Some(format!(
            "has no setting {name:?}{}",
            did_you_mean(name, names)
        ));
    };
    let is_readable = matches!(
        setting.takes,
        Type::Flag
            | Type::Whole { .. }
            | Type::Fixed { .. }
            | Type::Text
            | Type::Choice(_)
            | Type::Asset { .. }
            | Type::Object { .. }
            | Type::Level
    );
    (!is_readable).then(|| {
        format!(
            "has the setting {name:?}, but a script cannot read it: it is {}",
            match setting.takes {
                Type::Real { .. } => "an ordinary float",
                _ => setting.takes.wants(),
            }
        )
    })
}

impl Runs {
    fn add_caller(&mut self, caller: Caller) {
        self.by.insert(caller);
        self.happens = true;
    }

    fn add(&mut self, more: Runs) {
        self.by.extend(more.by);
        self.happens |= more.happens;
        self.me_is_unknown |= more.me_is_unknown;
        self.who_is_unknown |= more.who_is_unknown;
    }
}

impl<'a> Check<'a> {
    fn tell(&mut self, file: &str, line: Option<usize>, reason: String) {
        self.found.insert(Found {
            file: Some(file.to_string()),
            line,
            at_box: self.now.clone(),
            object: None,
            reason,
        });
    }

    fn tell_owner(&mut self, owner: Option<String>, reason: String) {
        self.found.insert(Found {
            file: None,
            line: None,
            at_box: None,
            object: owner,
            reason,
        });
    }

    fn look_up(&self, name: &str) -> Lookup {
        let named = |events: bool| {
            let all = self.functions.iter().enumerate();
            all.filter(move |(_, it)| it.name == name && it.is_for_events() == events)
                .map(|(at, _)| at)
                .collect::<Vec<usize>>()
        };
        match (named(true).as_slice(), named(false).first()) {
            ([one], _) => Lookup::One(*one),
            ([], Some(other)) => Lookup::Unsuitable(*other),
            ([], None) => Lookup::Nowhere,
            _ => Lookup::Several,
        }
    }

    fn missing(&self, name: &str) -> String {
        let names = self.functions.iter().filter(|it| it.is_for_events());
        let where_from = if self.is_broken {
            "that can be read"
        } else {
            ""
        };
        let text = format!("runs {name:?}, which is in no script {where_from}");
        let meant = did_you_mean(name, names.map(|it| it.name.as_str()));
        format!("{}{meant}", text.trim_end())
    }

    fn find(&mut self, name: &str) -> Result<usize, Option<String>> {
        match self.look_up(name) {
            Lookup::One(at) => Ok(at),
            Lookup::Nowhere => Err(Some(self.missing(name))),
            Lookup::Several => Err(None),
            Lookup::Unsuitable(at) => {
                let function = &self.functions[at];
                let takes: Vec<&str> = function.takes.iter().map(String::as_str).collect();
                let reason = format!(
                    "{name:?} takes {}; a function for an event takes me and who",
                    listed(&takes, "and")
                );
                let (file, line) = (function.file.clone(), function.line);
                self.tell(&file, line, reason);
                Err(None)
            }
        }
    }

    fn check_names(&mut self) {
        let mut places: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for function in self.functions.iter().filter(|it| it.is_for_events()) {
            places
                .entry(&function.name)
                .or_default()
                .push(place(function));
        }
        let twice: Vec<String> = places
            .into_iter()
            .filter(|(_, places)| places.len() > 1)
            .map(|(name, places)| format!("{name:?} is in {}", places.join(" and in ")))
            .collect();
        for reason in twice {
            self.tell_owner(None, reason);
        }
    }

    fn check_lines(&mut self) {
        let level = self.level;
        let kinds = self.kinds;
        let level_lines = level.on().iter().map(|line| (None, line));
        let lines = level.objects().flat_map(|object| {
            let lines = object.lines(kinds);
            lines.map(move |line| (Some(object), line))
        });
        for (object, line) in level_lines.chain(lines) {
            let kind = object.and_then(|object| kinds.get(object.kind()));
            if let Some(kind) = kind.filter(|kind| kind.on().contains(line)) {
                let id = object.map(Object::id);
                self.check_line_of_a_kind(kind.name(), line.run(), id);
                continue;
            }
            let owner = object.map_or("the level".to_string(), full_name);
            match self.find(line.run()) {
                Ok(at) => {
                    let caller = object.map_or(Caller::Level, |it| Caller::Object(it.id().clone()));
                    self.runs[at].add_caller(caller);
                    if let Some(reason) = self.needs_values(at) {
                        self.tell_owner(Some(owner), reason);
                    }
                }
                Err(Some(reason)) => self.tell_owner(Some(owner), reason),
                Err(None) => {}
            }
        }
    }

    fn needs_values(&self, at: usize) -> Option<String> {
        let function = &self.functions[at];
        (!function.inputs.is_empty()).then(|| {
            format!(
                "runs {:?}, which takes {}; an event gives a function no values",
                function.name,
                all_it_takes(&function.inputs)
            )
        })
    }

    fn unfit(&self, file: &str, function: &str, input: &Input, origin: &Origin) -> Option<String> {
        let found = match origin {
            Origin::Unknown => return None,
            Origin::Of(sort) => *sort,
            Origin::Written(_) if input.sort == Sort::Text => return None,
            Origin::Written(id) if input.sort == Sort::Object => {
                let id = id.as_str();
                let is_known = || {
                    let id = ObjectId::new(id).ok();
                    id.is_some_and(|id| self.level.object(&id).is_some())
                };
                return match id {
                    "me" | "who" | "level" => None,
                    _ if is_shared(file) => Some(SHARED.to_string()),
                    _ if is_known() => None,
                    _ => Some(format!("no object has the id {id:?}")),
                };
            }
            Origin::Written(_) => Sort::Text,
            Origin::GivenBy(other) => match self.look_up(other) {
                Lookup::One(at) => self.functions[at].gives?,
                _ => return None,
            },
        };
        (found != input.sort).then(|| {
            let (wanted, found) = (input.sort.what(), found.what());
            let name = &input.name;
            format!("{function:?} takes {name:?} as {wanted}, and {found} is given")
        })
    }

    fn check_what_is_handed(
        &mut self,
        (file, line): (&str, Option<usize>),
        function: &str,
        given: &[(Option<String>, Origin)],
    ) {
        let Lookup::One(to) = self.look_up(function) else {
            return;
        };
        let inputs = self.functions[to].inputs.clone();
        if !is_graph(&self.functions[to].file) {
            if !given.is_empty() {
                let reason = format!("{function:?} is written as a script and takes no values");
                self.tell(file, line, reason);
            }
            return;
        }
        let takes = all_it_takes(&inputs);
        let is_by_place = given.iter().all(|(name, _)| name.is_none());
        if is_by_place && is_graph(file) && given.is_empty() && !inputs.is_empty() {
            let reason = format!("{function:?} takes {takes}, and this box gives nothing");
            self.tell(file, line, reason);
            return;
        }
        if is_by_place && given.len() != inputs.len() {
            let values = if given.len() == 1 { "value" } else { "values" };
            let reason = format!("{function:?} takes {takes}, found {} {values}", given.len());
            self.tell(file, line, reason);
            return;
        }
        for (place, (name, origin)) in given.iter().enumerate() {
            let input = match name {
                Some(name) => inputs.iter().find(|input| input.name == *name),
                None => inputs.get(place),
            };
            let reason = match (input, name) {
                (Some(input), _) => self.unfit(file, function, input, origin),
                (None, Some(name)) => Some(format!("{function:?} takes {takes}, not {name:?}")),
                (None, None) => None,
            };
            if let Some(reason) = reason {
                self.tell(file, line, reason);
            }
        }
        let is_given = |input: &Input| {
            let mut names = given.iter().filter_map(|(name, _)| name.as_ref());
            is_by_place || names.any(|name| *name == input.name)
        };
        for input in inputs.iter().filter(|input| !is_given(input)) {
            let name = &input.name;
            let reason = format!("{function:?} takes {name:?}, and this box does not give it");
            self.tell(file, line, reason);
        }
    }

    fn check_what_is_fed(&mut self, file: &str, what: &What) {
        let What::Fed {
            entry,
            wanted,
            by,
            function,
            until_done,
        } = what
        else {
            return;
        };
        let Lookup::One(at) = self.look_up(function) else {
            return;
        };
        let giver = &self.functions[at];
        if !is_graph(&giver.file) {
            return;
        }
        let reason = match (giver.gives, wanted) {
            (None, _) => format!("its {entry:?} needs a value of {function:?}, which gives none"),
            (Some(gives), Some(wanted)) if gives != *wanted => {
                let (wanted, gives) = (wanted.what(), gives.what());
                format!("its {entry:?} is {wanted}, and {function:?} gives {gives}")
            }
            _ if giver.waits && !until_done => format!(
                "its {entry:?} needs what {function:?} gives, but that function waits first; let box {by} go on only when it is done"
            ),
            _ => return,
        };
        self.tell(file, None, reason);
    }

    fn check_line_of_a_kind(&mut self, kind: &str, run: &str, id: Option<&ObjectId>) {
        let file = kind_file(kind);
        match self.find(run) {
            Ok(at) if !is_shared(&self.functions[at].file) => {
                let script = &self.functions[at].file;
                let reason = format!(
                    "runs {run:?}, which is in {script}; a function of a kind goes in {SCRIPT_FOLDER}"
                );
                self.tell(&file, None, reason);
            }
            Ok(at) => {
                if let Some(id) = id {
                    self.runs[at].add_caller(Caller::Object(id.clone()));
                }
                if let Some(reason) = self.needs_values(at) {
                    self.tell(&file, None, reason);
                }
            }
            Err(Some(reason)) => self.tell(&file, None, reason),
            Err(None) => {}
        }
    }

    fn object(&self, wanted: &str) -> Result<&'a Object, String> {
        let level = self.level;
        let id = ObjectId::new(wanted).ok().and_then(|id| level.object(&id));
        if let Some(object) = id {
            return Ok(object);
        }
        let mut named = level.objects().filter(|it| it.name == wanted);
        match (named.next(), named.next()) {
            (Some(object), None) => Ok(object),
            (Some(first), Some(second)) => Err(format!(
                "two objects are called {wanted:?}: {} and {}. Rename one or write its id",
                first.id(),
                second.id()
            )),
            _ => {
                let names = level.objects().map(|it| it.name.as_str());
                let names = names.filter(|name| !name.is_empty());
                Err(format!(
                    "no object is called {wanted:?}{}",
                    did_you_mean(wanted, names)
                ))
            }
        }
    }

    fn called(&self, from: usize, word: &str, given: usize) -> Option<usize> {
        let file = &self.functions[from].file;
        let is_it = |it: &Function| it.file == *file && it.name == word && it.takes.len() == given;
        self.functions.iter().position(is_it)
    }

    fn runs_of_an_object(&self, name: &str) -> BTreeSet<Caller> {
        let object = self.object(name).ok();
        let caller = object.map(|it| Caller::Object(it.id().clone()));
        caller.into_iter().collect()
    }

    fn passed_on(&self, at: usize, one: &Use) -> Option<(usize, Runs)> {
        let from = &self.runs[at];
        let happens = Runs {
            happens: from.happens,
            ..Runs::default()
        };
        let with_me = |me: &Thing| match me {
            Thing::Me => Runs {
                by: from.by.clone(),
                me_is_unknown: from.me_is_unknown,
                ..happens.clone()
            },
            Thing::Object(name) => Runs {
                by: self.runs_of_an_object(name),
                ..happens.clone()
            },
            Thing::Level => Runs {
                by: BTreeSet::from([Caller::Level]),
                ..happens.clone()
            },
            Thing::Who => Runs {
                me_is_unknown: from.who_is_unknown,
                ..happens.clone()
            },
            _ => Runs {
                me_is_unknown: true,
                ..happens.clone()
            },
        };
        match &one.what {
            What::Named { word, function } if !CANCELS.contains(&word.as_str()) => {
                match self.look_up(function) {
                    Lookup::One(to) => {
                        let mut runs = with_me(&Thing::Me);
                        runs.me_is_unknown |= !self.functions[at].is_for_events();
                        Some((to, runs))
                    }
                    _ => None,
                }
            }
            What::Call {
                word,
                given,
                first,
                second,
            } => {
                let to = self.called(at, word, *given)?;
                let runs = if self.functions[to].is_for_events() {
                    Runs {
                        who_is_unknown: from.who_is_unknown || *second != Thing::Who,
                        ..with_me(first)
                    }
                } else {
                    happens
                };
                Some((to, runs))
            }
            _ => None,
        }
    }

    fn spread_runs(&mut self) {
        loop {
            let mut next = self.runs.clone();
            for (at, function) in self.functions.iter().enumerate() {
                for (to, runs) in function.uses.iter().filter_map(|it| self.passed_on(at, it)) {
                    next[to].add(runs);
                }
            }
            if next == self.runs {
                return;
            }
            self.runs = next;
        }
    }

    fn kind_of(&self, caller: &Caller) -> Option<&'a Kind> {
        match caller {
            Caller::Level => Some(self.kinds.world()),
            Caller::Object(id) => self.kinds.get(self.level.object(id)?.kind()),
        }
    }

    fn shown(&self, caller: &Caller) -> String {
        match caller {
            Caller::Level => "the level".to_string(),
            Caller::Object(id) => self.level.object(id).map(label).unwrap_or_default(),
        }
    }

    fn check_me(&mut self, at: usize, line: Option<usize>, word: &str, given: Option<&str>) {
        let is_action = given.is_some();
        let (mut can, mut cannot) = (Vec::new(), Vec::new());
        for caller in &self.runs[at].by {
            match self.kind_of(caller) {
                Some(kind) if has(kind, word, is_action) => can.push(caller.clone()),
                Some(kind) => cannot.push((caller.clone(), kind)),
                None => {}
            }
        }
        let also = if can.is_empty() { "" } else { "also " };
        for (caller, kind) in cannot {
            let who = match caller {
                Caller::Level => "the level,".to_string(),
                Caller::Object(_) => {
                    format!("{}, {},", self.shown(&caller), a(kind.name()))
                }
            };
            let lacks = if is_action {
                format!("cannot {word:?}")
            } else {
                format!("has no reading {word:?}")
            };
            let function = &self.functions[at];
            let reason = format!("{:?} is {also}run by {who} which {lacks}", function.name);
            self.tell(&function.file.clone(), line, reason);
        }
    }

    fn lacking(&self, thing: &Thing, word: &str, is_action: bool) -> Option<String> {
        let kind = match thing {
            Thing::Level => self.kinds.world(),
            Thing::Object(name) => self.kinds.get(self.object(name).ok()?.kind())?,
            _ => return None,
        };
        if has(kind, word, is_action) {
            return None;
        }
        let who = match thing {
            Thing::Object(name) => format!("the {} {name:?}", kind.name()),
            _ => "the level".to_string(),
        };
        let words = if is_action {
            actions(kind)
        } else {
            readings(kind)
        };
        let words = listed(&words, "and");
        Some(if is_action {
            let can = if words == "nothing" {
                "do nothing".to_string()
            } else {
                words
            };
            format!("{who} cannot {word:?}; it can {can}")
        } else {
            format!("{who} has no reading {word:?}; it has {words}")
        })
    }

    fn lacking_everywhere(&self, thing: &Thing, word: &str, is_action: bool) -> Option<String> {
        let all = || self.kinds.iter().chain([self.kinds.world()]);
        if *thing == Thing::Who {
            let mut creatures = all().filter(|kind| kind.base() == "creature");
            if creatures.any(|kind| has(kind, word, is_action)) {
                return None;
            }
            let lacks = if is_action {
                format!("can {word:?}")
            } else {
                format!("has the reading {word:?}")
            };
            return Some(format!(
                "who is the player, a creature or nobody, and none of them {lacks}"
            ));
        }
        if all().any(|kind| has(kind, word, is_action)) {
            return None;
        }
        let (what, words): (&str, Vec<&str>) = if is_action {
            ("can", all().flat_map(actions).collect())
        } else {
            ("has the reading", all().flat_map(readings).collect())
        };
        Some(format!(
            "no object {what} {word:?}{}",
            did_you_mean(word, words.into_iter())
        ))
    }

    fn check_setting(&mut self, at: usize, one: &Use, of: &Thing, given: &[Option<String>]) {
        let [Some(name)] = given else {
            return;
        };
        let kinds: Vec<&Kind> = match of {
            Thing::Level => vec![self.kinds.world()],
            Thing::Object(name) => {
                let object = self.object(name).ok();
                let kind = object.and_then(|object| self.kinds.get(object.kind()));
                kind.into_iter().collect()
            }
            Thing::Me => {
                let callers = self.runs[at].by.iter();
                callers.filter_map(|it| self.kind_of(it)).collect()
            }
            _ => Vec::new(),
        };
        let reasons: BTreeSet<String> = kinds
            .into_iter()
            .filter_map(|kind| Some((kind, unreadable(kind, name)?)))
            .map(|(kind, reason)| format!("{} {reason}", a(kind.name())))
            .collect();
        let file = self.functions[at].file.clone();
        for reason in reasons {
            self.tell(&file, one.line, reason);
        }
    }

    fn check_member(
        &mut self,
        at: usize,
        one: &Use,
        of: &Thing,
        word: &str,
        given: Option<&[Option<String>]>,
    ) {
        let file = self.functions[at].file.clone();
        if let Some(given) = given {
            if word == SETTING && *of != Thing::Value {
                return self.check_setting(at, one, of, given);
            }
            let wanted =
                |(known, count): &(&str, usize)| (*known, *count) == (word, given.len() + 1);
            if WORDS.iter().any(wanted) {
                return;
            }
            if !given.is_empty() {
                let reason = format!("{word:?} takes no value");
                self.tell(&file, one.line, reason);
            }
        }
        let is_action = given.is_some();
        let of = match of {
            Thing::Who if self.runs[at].who_is_unknown => &Thing::Unknown,
            of => of,
        };
        let reason = match of {
            Thing::Value => Some(format!("only an object has {word:?}")),
            Thing::Me if !self.runs[at].by.is_empty() => {
                return self.check_me(at, one.line, word, given.map(|_| ""));
            }
            Thing::Object(_) | Thing::Level => self.lacking(of, word, is_action),
            _ => self.lacking_everywhere(of, word, is_action),
        };
        if let Some(reason) = reason {
            self.tell(&file, one.line, reason);
        }
    }

    fn check_call(&mut self, at: usize, line: Option<usize>, word: &str, given: usize) {
        let file = self.functions[at].file.clone();
        let is_here = |it: &Function| it.file == file && it.name == word;
        let here: Vec<usize> = self
            .functions
            .iter()
            .filter(|it| is_here(it))
            .map(|it| it.takes.len())
            .collect();
        if word == RUN && here.is_empty() && (1..=MOST_INPUTS + 1).contains(&given) {
            return;
        }
        let known = WORDS.iter().find(|(known, _)| *known == word);
        let takes = here.first().copied().or(known.map(|(_, count)| *count));
        if here.contains(&given) || known.is_some_and(|(_, count)| *count == given) {
            return;
        }
        let reason = match takes {
            Some(takes) => {
                let values = if takes == 1 { "value" } else { "values" };
                format!("{word:?} takes {takes} {values}, found {given}")
            }
            None => match self.look_up(word) {
                Lookup::One(other) => format!(
                    "{word:?} is in {}; write run({word:?})",
                    self.functions[other].file
                ),
                _ => {
                    let words = WORDS.iter().map(|(word, _)| *word);
                    let here = self.functions.iter().filter(|it| it.file == file);
                    let names = words.chain(here.map(|it| it.name.as_str()));
                    format!("there is no function {word:?}{}", did_you_mean(word, names))
                }
            },
        };
        self.tell(&file, line, reason);
    }

    fn check_uses(&mut self) {
        for at in 0..self.functions.len() {
            let file = self.functions[at].file.clone();
            let is_shared = is_shared(&file);
            for one in std::mem::take(&mut self.functions[at].uses) {
                self.now = one.at.clone().map(|id| BoxOf {
                    function: self.functions[at].name.clone(),
                    id,
                });
                match &one.what {
                    What::Object { .. } if is_shared => self.tell(
                        &file,
                        one.line,
                        "a shared script cannot name an object of a level; use me or who"
                            .to_string(),
                    ),
                    What::Object { name: None } => self.tell(
                        &file,
                        one.line,
                        "object takes a name written out, so that it can be checked".to_string(),
                    ),
                    What::Object { name: Some(name) } => {
                        if let Err(reason) = self.object(name) {
                            self.tell(&file, one.line, reason);
                        }
                    }
                    What::Named { word, function } => {
                        if let Err(Some(reason)) = self.find(function) {
                            let name = &self.functions[at].name;
                            let reason = if CANCELS.contains(&word.as_str()) {
                                reason.replacen("runs", "cancels", 1)
                            } else {
                                reason
                            };
                            let reason = format!("{name:?} {reason}");
                            self.tell(&file, one.line, reason);
                        }
                    }
                    What::Member { of, .. } if is_shared && matches!(of, Thing::Object(_)) => {}
                    What::Member { of, word, given } => {
                        self.check_member(at, &one, of, word, given.as_deref());
                    }
                    What::Call { word, given, .. } => self.check_call(at, one.line, word, *given),
                    What::Hands { function, given } => {
                        self.check_what_is_handed((file.as_str(), one.line), function, given);
                    }
                    What::Fed { .. } => self.check_what_is_fed(&file, &one.what),
                    What::Change => self.tell(
                        &file,
                        one.line,
                        "a reading cannot be changed; use an action".to_string(),
                    ),
                }
            }
        }
        self.now = None;
    }

    fn may_do(&self, wanted: &str, to: &Caller) -> bool {
        self.functions.iter().enumerate().any(|(at, function)| {
            let runs = &self.runs[at];
            runs.happens
                && function.uses.iter().any(|one| match &one.what {
                    What::Member {
                        of,
                        word,
                        given: Some(_),
                    } if word == wanted => match of {
                        Thing::Me => runs.me_is_unknown || runs.by.contains(to),
                        Thing::Who => runs.who_is_unknown,
                        Thing::Level => *to == Caller::Level,
                        Thing::Object(name) => self
                            .object(name)
                            .is_ok_and(|it| *to == Caller::Object(it.id().clone())),
                        Thing::Unknown => true,
                        _ => false,
                    },
                    _ => false,
                })
        })
    }

    fn check_the_save_places(&mut self, saving: Saving) {
        let reason = match saving {
            Saving::Places => return,
            Saving::Menu => "does nothing: this project saves from the menu",
            Saving::Automatic => "does nothing: this project saves only by itself",
        };
        let (level, kinds) = (self.level, self.kinds);
        let places = level.objects();
        for place in places.filter(|it| it.base_kind(kinds) == "save_place") {
            self.tell_owner(Some(full_name(place)), reason.to_string());
        }
    }

    fn check_the_way_out(&mut self) {
        let mut reasons = Vec::new();
        let mut objects = self.level.objects();
        let is_working = |object: &Object| {
            let kind = self.kinds.get(object.kind());
            kind.is_some_and(Kind::is_working)
                && !PLAYS_WITHOUT_AN_END.contains(&object.base_kind(self.kinds))
        };
        let (level, kinds) = (self.level, self.kinds);
        let of_base = |base: &'static str| {
            let objects = level.objects();
            objects.filter(move |it| it.base_kind(kinds) == base)
        };
        if objects.any(is_working)
            && of_base("exit").next().is_none()
            && !self.may_do("win", &Caller::Level)
        {
            let reason = "This level cannot be won. Place an exit.".to_string();
            reasons.push((None, reason));
        }
        for door in of_base("door") {
            let is_locked = door.get(self.kinds, "locked") == Some(&Value::Flag(true));
            let has_a_key = ["key", "opens_with"]
                .iter()
                .any(|name| door.get(self.kinds, name) != Some(&Value::Text(String::new())));
            if is_locked && !has_a_key && !self.may_do("unlock", &Caller::Object(door.id().clone()))
            {
                let reason = "is locked, but it has no key and no function unlocks it, so nobody can open it";
                reasons.push((Some(full_name(door)), reason.to_string()));
            }
        }
        for (owner, reason) in reasons {
            self.tell_owner(owner, reason);
        }
    }
}

pub fn scripts_of<'a>(
    project: &'a Project,
    level: &AssetPath,
) -> impl Iterator<Item = (&'a str, &'a str)> {
    let own = [script_of(level), graph_of(level)];
    project
        .functions()
        .filter(move |(file, _)| {
            own.iter().flatten().any(|own| own == *file) || is_shared(file.as_str())
        })
        .map(|(file, text)| (file.as_str(), text))
}

pub fn check(project: &Project, file: &AssetPath, saving: Saving) -> Checked {
    let Some(level) = project.level(file) else {
        return Checked::default();
    };
    let language = Language::new(|_| {});
    let mut check = Check {
        level,
        kinds: project.kinds(),
        now: None,
        functions: Vec::new(),
        runs: Vec::new(),
        is_broken: false,
        found: BTreeSet::new(),
    };
    for warning in level.warnings(project.kinds()) {
        let object = warning.object.map(|id| {
            let object = ObjectId::new(&id).ok().and_then(|id| level.object(&id));
            object.map_or(id, full_name)
        });
        check.tell_owner(object, warning.reason);
    }
    for (script, text) in scripts_of(project, file) {
        let read = if is_graph(script) {
            let kinds = project.kinds();
            graph_uses::functions(script, text, Some((level, kinds))).map(|read| {
                check.found.extend(read.found);
                read.functions
            })
        } else {
            uses::functions(&language, script, text)
        };
        match read {
            Ok(functions) => check.functions.extend(functions),
            Err(found) => {
                check.is_broken = true;
                check.found.insert(*found);
            }
        }
    }
    check.runs = vec![Runs::default(); check.functions.len()];
    check.check_names();
    check.check_lines();
    check.spread_runs();
    if !check.is_broken {
        check.check_the_way_out();
    }
    check.check_uses();
    check.check_the_save_places(saving);
    let functions = check.functions.iter().zip(&check.runs);
    let functions = functions.map(|(function, runs)| Known {
        name: function.name.clone(),
        file: function.file.clone(),
        line: function.line,
        takes: function.inputs.clone(),
        gives: function.gives,
        run_by: runs.by.iter().map(|caller| check.shown(caller)).collect(),
    });
    Checked {
        functions: functions.collect(),
        found: check.found.into_iter().collect(),
    }
}
