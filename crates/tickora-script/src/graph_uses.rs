use std::collections::{BTreeMap, BTreeSet};

use tickora_project::graph::{Function as Drawn, Given, GraphBox, GraphFile, Is, START, Step};
use tickora_project::{Answers, Kinds, Level, Object, ObjectId, is_shared, listed};

use crate::check::{BoxOf, Found};
use crate::graph::SHARED;
use crate::machine::{NOT_IN_A_MACHINE, ONLY_IN_A_MACHINE, is_of_a_machine, readings_of_a_machine};
use crate::uses::{Function, Thing, Use, What};
use crate::words::{IS_CREATURE, IS_PLAYER};

pub(crate) struct Read {
    pub functions: Vec<Function>,
    pub found: Vec<Found>,
}

struct Looked<'a> {
    file: &'a str,
    name: &'a str,
    drawn: &'a Drawn,
    is_a_machine: bool,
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
    !one.step.has_two_exits() && !matches!(one.step, Step::Wait(_) | Step::Unknown)
}

impl Looked<'_> {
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
        if let Some(own) = readings_of_a_machine().iter().find(|it| it.name == reading) {
            return Some(own.answers);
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

    fn look_at(&mut self, id: &str, step: &Step) {
        let named = |word: &str, function: &String| What::Named {
            word: word.to_string(),
            function: function.clone(),
        };
        match step {
            Step::Do { object, action } => {
                if let Some(of) = self.thing(id, object) {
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
                self.check_the_sort(id, object, reading, to);
                if let Some((is, to)) = compared {
                    self.check_the_order(id, *is, to);
                }
                if is_of_a_machine(reading) {
                    self.check_a_reading_of_a_machine(id, object, reading);
                    return;
                }
                if let Some(of) = self.thing(id, object) {
                    let (word, given) = (reading.clone(), None);
                    self.uses(id, What::Member { of, word, given });
                }
            }
            Step::Check { is, to, .. } => self.check_the_order(id, *is, to),
            Step::Run(function) => self.uses(id, named("run", function)),
            Step::Cancel(function) => self.uses(id, named("cancel", function)),
            Step::CancelAll(function) => self.uses(id, named("cancel_all", function)),
            Step::Unknown => self.tell(
                id,
                "is of a kind this version does not know; running it is a mistake".to_string(),
            ),
            Step::Set { .. }
            | Step::Add { .. }
            | Step::Wait(_)
            | Step::Say(_)
            | Step::Play { .. }
            | Step::Blend(_) => {}
        }
    }

    fn check_a_reading_of_a_machine(&mut self, id: &str, object: &str, reading: &str) {
        if !self.is_a_machine {
            self.tell(id, format!("{reading:?} {ONLY_IN_A_MACHINE}"));
        } else if object != "me" {
            let reason = format!("{reading:?} is known only of the object itself; write \"me\"");
            self.tell(id, reason);
        }
    }

    fn check_its_place(&mut self, id: &str, step: &Step) {
        let is_known = match step {
            Step::Play { .. } | Step::Blend(_) => {
                if !self.is_a_machine {
                    self.tell(id, format!("this box {ONLY_IN_A_MACHINE}"));
                }
                return;
            }
            Step::Ask { object, .. } => object != "who",
            Step::Check { .. } | Step::Unknown => true,
            _ => false,
        };
        if self.is_a_machine && !is_known {
            let reason = match step {
                Step::Ask { .. } => "nobody runs a state machine, so there is no \"who\"",
                _ => NOT_IN_A_MACHINE,
            };
            self.tell(id, reason.to_string());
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

    fn check_what_is_reached(&mut self) {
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
            is_a_machine: drawn.is_a_state_machine(),
            level,
            uses: Vec::new(),
            found: Vec::new(),
        };
        for (id, one) in &drawn.boxes {
            looked.look_at(id, &one.step);
            looked.check_its_place(id, &one.step);
        }
        looked.check_the_wires();
        looked.check_what_is_reached();
        looked.check_the_rings();
        read.found.extend(looked.found);
        read.functions.push(Function {
            file: file.to_string(),
            line: None,
            name: name.clone(),
            takes: vec!["me".to_string(), "who".to_string()],
            uses: looked.uses,
            is_a_machine: looked.is_a_machine,
        });
    }
    Ok(read)
}
