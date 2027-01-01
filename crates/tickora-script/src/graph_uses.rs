use std::collections::{BTreeMap, BTreeSet};

use tickora_project::graph::{
    EXITS, Function as Drawn, Given, GraphBox, GraphFile, Is, Run, START, Sort, Step,
    name_of_an_input,
};
use tickora_project::{Answers, Kinds, Level, Object, ObjectId, is_shared, listed};

use crate::check::{BoxOf, Found};
use crate::graph::SHARED;
use crate::uses::{Function, Origin, Thing, Use, What};
use crate::words::{IS_CREATURE, IS_PLAYER};

pub(crate) struct Read {
    pub functions: Vec<Function>,
    pub found: Vec<Found>,
}

struct Looked<'a> {
    file: &'a str,
    name: &'a str,
    drawn: &'a Drawn,
    level: Option<(&'a Level, &'a Kinds)>,
    uses: Vec<Use>,
    found: Vec<Found>,
}

fn about_the_file(file: &str, reason: String) -> Found {
    Found {
        file: Some(file.to_string()),
        line: None,
        at_box: None,
        object: None,
        reason,
    }
}

fn shown(level: &Level, object: &Object) -> String {
    let name = &object.name;
    let same = level.objects().filter(|it| it.name == *name).count();
    let is_an_id = ObjectId::new(name).is_ok_and(|id| level.object(&id).is_some());
    if name.is_empty() || same > 1 || is_an_id {
        object.id().to_string()
    } else {
        name.clone()
    }
}

fn origin(wire: &str) -> (&str, Option<&str>) {
    match wire.split_once('.') {
        Some((origin, exit)) => (origin, Some(exit)),
        None => (wire, None),
    }
}

fn spins(one: &GraphBox) -> bool {
    match &one.step {
        Step::Wait(_) | Step::Give(_) | Step::Unknown => false,
        Step::Run(run) => !run.until_done,
        step => !step.has_two_exits(),
    }
}

fn waits(one: &GraphBox) -> bool {
    match &one.step {
        Step::Wait(_) => true,
        Step::Run(run) => run.until_done,
        _ => false,
    }
}

fn origin_of(given: &Given) -> Origin {
    match given {
        Given::Flag(_) => Origin::Of(Sort::YesOrNo),
        Given::Number(_) => Origin::Of(Sort::Number),
        Given::Text(text) => Origin::Written(text.clone()),
    }
}

impl<'a> Looked<'a> {
    fn tell(&mut self, id: &str, reason: String) {
        self.found.push(Found {
            at_box: Some(BoxOf {
                function: self.name.to_string(),
                id: id.to_string(),
            }),
            ..about_the_file(self.file, reason)
        });
    }

    fn tell_of_a_wire(&mut self, reason: String) {
        let reason = format!("{:?}, {reason}", self.name);
        self.found.push(about_the_file(self.file, reason));
    }

    fn uses(&mut self, id: &str, what: What) {
        self.uses.push(Use {
            line: None,
            at: Some(id.to_string()),
            what,
        });
    }

    fn object(&mut self, id: &str, wanted: &str) -> Option<&Object> {
        let (level, _) = self.level?;
        let known = ObjectId::new(wanted).ok();
        let known = known.and_then(|wanted| level.object(&wanted));
        if known.is_none() {
            let named = level.objects().find(|it| it.name == wanted);
            self.tell(
                id,
                match named {
                    Some(named) => format!(
                        "{wanted:?} is the name of an object; write its id, {:?}",
                        named.id().as_str()
                    ),
                    None => format!("no object has the id {wanted:?}"),
                },
            );
        }
        known
    }

    fn thing(&mut self, id: &str, wanted: &str) -> Option<Thing> {
        match wanted {
            "me" => Some(Thing::Me),
            "who" => Some(Thing::Who),
            "level" => Some(Thing::Level),
            _ if is_shared(self.file) => {
                self.tell(id, SHARED.to_string());
                None
            }
            _ => match self.level {
                None => Some(Thing::Object(wanted.to_string())),
                Some((level, _)) => {
                    let object = self.object(id, wanted)?;
                    Some(Thing::Object(shown(level, object)))
                }
            },
        }
    }

    fn answers(&self, wanted: &str, reading: &str) -> Option<Answers> {
        if [IS_PLAYER, IS_CREATURE].contains(&reading) {
            return Some(Answers::YesOrNo);
        }
        let (level, kinds) = self.level?;
        let object = level.object(&ObjectId::new(wanted).ok()?)?;
        let mut readings = kinds.get(object.kind())?.readings().iter();
        let known = readings.find(|it| it.name == reading);
        known.map(|it| it.answers)
    }

    fn check_the_sort(&mut self, id: &str, object: &str, reading: &str, to: Option<&Given>) {
        let reason = match (self.answers(object, reading), to) {
            (Some(Answers::Number), None) => {
                format!("{reading:?} answers with a number; say what to compare it with")
            }
            (Some(Answers::Number), Some(to)) if !matches!(to, Given::Number(_)) => format!(
                "{reading:?} answers with a number, and it is compared with {}",
                to.what()
            ),
            (Some(Answers::YesOrNo), Some(to)) if !matches!(to, Given::Flag(_)) => format!(
                "{reading:?} answers yes or no, and it is compared with {}",
                to.what()
            ),
            _ => return,
        };
        self.tell(id, reason);
    }

    fn check_the_order(&mut self, id: &str, is: Is, to: &Given) {
        if is.is_an_order() && !matches!(to, Given::Number(_)) {
            let reason = format!(
                "{:?} puts numbers in order, and {} is none; use equal or not_equal",
                is.name(),
                to.what()
            );
            self.tell(id, reason);
        }
    }

    fn told_to(&mut self, id: &str, object: &str) -> Option<Thing> {
        if self.drawn.fed(id, "object").is_some() {
            Some(Thing::Unknown)
        } else {
            self.thing(id, object)
        }
    }

    fn origin(&self, source: &str) -> Origin {
        if let Some(input) = self.drawn.input(source) {
            return Origin::Of(input.sort);
        }
        match self.drawn.boxes.get(source).map(|one| &one.step) {
            Some(Step::Run(run)) => Origin::GivenBy(run.function.clone()),
            _ => Origin::Unknown,
        }
    }

    fn handed(&self, id: &str, run: &Run) -> Vec<(Option<String>, Origin)> {
        let written = run.with.iter();
        let mut given: BTreeMap<&str, Origin> = written
            .map(|(name, given)| (name.as_str(), origin_of(given)))
            .collect();
        for (to, from) in &self.drawn.values {
            if let Some((_, entry)) = to.split_once('.').filter(|(of, _)| *of == id) {
                given.insert(entry, self.origin(from));
            }
        }
        let given = given.into_iter();
        given
            .map(|(name, origin)| (Some(name.to_string()), origin))
            .collect()
    }

    fn wanted(&self, step: &Step, entry: &str) -> Option<Sort> {
        match (step, entry) {
            (Step::Do { .. } | Step::Ask { .. }, "object") => Some(Sort::Object),
            (
                Step::Ask {
                    object, reading, ..
                },
                _,
            ) => match self.answers(object, reading)? {
                Answers::YesOrNo => Some(Sort::YesOrNo),
                Answers::Number => Some(Sort::Number),
            },
            (Step::Add { .. } | Step::Wait(_), _) => Some(Sort::Number),
            (Step::Say(_), _) => Some(Sort::Text),
            (Step::Give(_), _) => self.drawn.gives,
            _ => None,
        }
    }

    fn check_the_values(&mut self) {
        let drawn = self.drawn;
        for (to, from) in &drawn.values {
            let (id, entry) = to.split_once('.').unwrap_or((to.as_str(), ""));
            let Some(one) = drawn.boxes.get(id) else {
                let reason = format!("value {to:?} leads to {id:?}, which is not there");
                self.tell_of_a_wire(reason);
                continue;
            };
            let entries = one.step.entries();
            let takes_any_name = matches!(one.step, Step::Run(_)) && !entry.is_empty();
            if !takes_any_name && !entries.contains(&entry) {
                let known = listed(&entries, "and");
                let reason =
                    format!("no value can lead into its {entry:?}; one can lead into {known}");
                self.tell(id, reason);
                continue;
            }
            let wanted = self.wanted(&one.step, entry);
            if let Some(name) = name_of_an_input(from) {
                match (drawn.input(from), wanted) {
                    (None, _) => {
                        let reason = format!("needs {name:?}, which this function does not take");
                        self.tell(id, reason);
                    }
                    (Some(input), Some(wanted)) if wanted != input.sort => {
                        let (wanted, found) = (wanted.what(), input.sort.what());
                        let reason = format!("its {entry:?} is {wanted}, and {name:?} is {found}");
                        self.tell(id, reason);
                    }
                    _ => {}
                }
                continue;
            }
            match drawn.boxes.get(from).map(|one| &one.step) {
                Some(Step::Run(run)) => self.uses(
                    id,
                    What::Fed {
                        entry: entry.to_string(),
                        wanted,
                        by: from.clone(),
                        function: run.function.clone(),
                        until_done: run.until_done,
                    },
                ),
                Some(_) => {
                    let reason = format!(
                        "its {entry:?} comes from box {from}, which gives no value; only a box that runs a function does"
                    );
                    self.tell(id, reason);
                }
                None => {
                    let reason = format!("value {to:?} comes from {from:?}, which is not there");
                    self.tell_of_a_wire(reason);
                }
            }
        }
    }

    fn check_a_give(&mut self, id: &str, given: &Given) {
        if self.drawn.next(id, None).is_some() {
            let reason = "ends the function, so nothing can lead on from it".to_string();
            self.tell(id, reason);
        }
        let Some(wanted) = self.drawn.gives else {
            let reason = "gives a value, and this function does not say that it gives one";
            self.tell(id, reason.to_string());
            return;
        };
        if self.drawn.fed(id, "give").is_some() {
            return;
        }
        let found = match (wanted, given) {
            (Sort::Object, Given::Text(object)) => {
                self.thing(id, object);
                return;
            }
            (_, Given::Flag(_)) => Sort::YesOrNo,
            (_, Given::Number(_)) => Sort::Number,
            (_, Given::Text(_)) => Sort::Text,
        };
        if found != wanted {
            let (found, wanted) = (found.what(), wanted.what());
            self.tell(
                id,
                format!("gives {found}, and this function gives {wanted}"),
            );
        }
    }

    fn check_what_it_gives(&mut self) {
        let drawn = self.drawn;
        for (id, one) in &drawn.boxes {
            if let Step::Give(given) = &one.step {
                self.check_a_give(id, given);
            }
        }
        let Some(gives) = drawn.gives else {
            return;
        };
        if drawn.next(START, None).is_none() {
            let reason = format!("gives {}, and no box of it does", gives.what());
            self.tell_of_a_wire(reason);
            return;
        }
        let reached = self.reached();
        let reached = drawn
            .boxes
            .iter()
            .filter(|(id, _)| reached.contains(id.as_str()));
        for (id, one) in reached {
            if matches!(one.step, Step::Give(_) | Step::Unknown) {
                continue;
            }
            if !one.step.has_two_exits() {
                if drawn.next(id, None).is_none() {
                    let reason = "is the last box here, and the function has given no value yet";
                    self.tell(id, reason.to_string());
                }
                continue;
            }
            for exit in EXITS {
                if drawn.next(id, Some(exit)).is_none() {
                    let reason = format!("its exit {exit} leads nowhere, so no value is given");
                    self.tell(id, reason);
                }
            }
        }
    }

    fn look_at(&mut self, id: &str, step: &Step) {
        let is_fed = self.drawn.fed(id, "to").is_some();
        let named = |word: &str, function: &String| What::Named {
            word: word.to_string(),
            function: function.clone(),
        };
        match step {
            Step::Do { object, action } => {
                if let Some(of) = self.told_to(id, object) {
                    let (word, given) = (action.clone(), Some(Vec::new()));
                    self.uses(id, What::Member { of, word, given });
                }
            }
            Step::Ask {
                object,
                reading,
                compared,
            } => {
                let to = compared.as_ref().map(|(_, to)| to);
                if !is_fed {
                    self.check_the_sort(id, object, reading, to);
                }
                if let Some((is, to)) = compared.as_ref().filter(|_| !is_fed) {
                    self.check_the_order(id, *is, to);
                }
                if let Some(of) = self.told_to(id, object) {
                    let (word, given) = (reading.clone(), None);
                    self.uses(id, What::Member { of, word, given });
                }
            }
            Step::Check { is, to, .. } | Step::Compare { is, to, .. } if !is_fed => {
                self.check_the_order(id, *is, to);
            }
            Step::Run(run) => {
                let (function, given) = (run.function.clone(), self.handed(id, run));
                self.uses(id, What::Hands { function, given });
                self.uses(id, named("run", &run.function));
            }
            Step::Cancel(function) => self.uses(id, named("cancel", function)),
            Step::CancelAll(function) => self.uses(id, named("cancel_all", function)),
            Step::Unknown => self.tell(
                id,
                "is of a kind this version does not know; running it is a mistake".to_string(),
            ),
            Step::Check { .. }
            | Step::Compare { .. }
            | Step::Set { .. }
            | Step::Add { .. }
            | Step::Wait(_)
            | Step::Say(_)
            | Step::Give(_) => {}
        }
    }

    fn check_the_wires(&mut self) {
        let drawn = self.drawn;
        for (wire, to) in &drawn.wires {
            let (from, exit) = origin(wire);
            let known = drawn.boxes.get(from);
            let wrong = match (known, exit) {
                _ if from == START => exit.map(|_| format!("has one exit; write {START:?}")),
                (None, _) => {
                    let reason = format!("wire {wire:?} starts at {from:?}, which is not there");
                    self.tell_of_a_wire(reason);
                    None
                }
                (Some(one), Some("yes" | "no")) if one.step.has_two_exits() => None,
                (Some(one), Some(exit)) if one.step.has_two_exits() => {
                    Some(format!("has the exits yes and no, not {exit:?}"))
                }
                (Some(one), None) if one.step.has_two_exits() => Some(format!(
                    "has the exits yes and no; write \"{from}.yes\" or \"{from}.no\""
                )),
                (Some(_), Some(_)) => Some(format!("has one exit; write {from:?}")),
                (Some(_), None) => None,
            };
            if let Some(reason) = wrong {
                self.tell(from, reason);
            }
            if !drawn.boxes.contains_key(to) {
                let reason = format!("wire {wire:?} leads to {to:?}, which is not there");
                self.tell_of_a_wire(reason);
            }
        }
    }

    fn reached(&self) -> BTreeSet<&'a str> {
        let drawn = self.drawn;
        let mut leads: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (wire, to) in &drawn.wires {
            leads.entry(origin(wire).0).or_default().push(to);
        }
        let mut reached = BTreeSet::new();
        let mut next = vec![START];
        while let Some(from) = next.pop() {
            for to in leads.get(from).into_iter().flatten() {
                if reached.insert(*to) {
                    next.push(to);
                }
            }
        }
        reached
    }

    fn check_what_is_reached(&mut self) {
        let drawn = self.drawn;
        let reached = self.reached();
        for id in drawn.boxes.keys() {
            if !reached.contains(id.as_str()) {
                self.tell(id, "nothing leads here".to_string());
            }
        }
    }

    fn check_the_rings(&mut self) {
        let drawn = self.drawn;
        let next = |id: &str| {
            drawn.boxes.get(id).filter(|one| spins(one))?;
            let to = drawn.next(id, None)?;
            drawn.boxes.get(to).filter(|one| spins(one)).map(|_| to)
        };
        let mut rings: BTreeSet<Vec<&str>> = BTreeSet::new();
        for first in drawn.boxes.keys() {
            let mut ring = vec![first.as_str()];
            let mut at = next(first);
            while let Some(now) = at.filter(|_| ring.len() <= drawn.boxes.len()) {
                if now == first {
                    ring.sort_unstable();
                    rings.insert(ring);
                    break;
                }
                ring.push(now);
                at = next(now);
            }
        }
        for ring in rings {
            let reason = match ring.as_slice() {
                [alone] => format!("box {alone} runs itself with no wait and no question"),
                several => format!(
                    "boxes {} run each other with no wait and no question between them",
                    listed(several, "and")
                ),
            };
            self.tell(ring[0], reason);
        }
    }
}

pub(crate) fn functions(
    file: &str,
    text: &str,
    level: Option<(&Level, &Kinds)>,
) -> Result<Read, Box<Found>> {
    let (graph, warnings) = GraphFile::read(text).map_err(|reason| {
        let reason = if reason.contains("is there twice") {
            reason
        } else {
            format!("{reason}. None of its functions run until this is mended")
        };
        Box::new(about_the_file(file, reason))
    })?;
    let mut read = Read {
        functions: Vec::new(),
        found: Vec::new(),
    };
    let warnings = warnings.into_iter();
    let warnings = warnings.map(|reason| about_the_file(file, reason));
    read.found.extend(warnings);
    for (name, drawn) in &graph.functions {
        let mut looked = Looked {
            file,
            name,
            drawn,
            level,
            uses: Vec::new(),
            found: Vec::new(),
        };
        for (id, one) in &drawn.boxes {
            looked.look_at(id, &one.step);
        }
        looked.check_the_wires();
        looked.check_the_values();
        looked.check_what_it_gives();
        looked.check_what_is_reached();
        looked.check_the_rings();
        read.found.extend(looked.found);
        read.functions.push(Function {
            file: file.to_string(),
            line: None,
            name: name.clone(),
            takes: vec!["me".to_string(), "who".to_string()],
            inputs: drawn.takes.clone(),
            gives: drawn.gives,
            waits: drawn.boxes.values().any(waits),
            uses: looked.uses,
        });
    }
    Ok(read)
}
