#![allow(deprecated)]

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use rhai::{AST, Dynamic, Engine, EvalAltResult, NativeCallContextStore, Position};
use tickora_project::graph::{
    EXITS, Function, Given, GraphFile, Input, Is, LONGEST_NAME, Number, Run, START, Sort, Step,
    name_of_an_input, of_an_input,
};
use tickora_project::{Hundredths, is_shared, listed};

use crate::language::{Failed, Owner, Running, call_script, limits};
use crate::words::{Handed, Hands, IS_CREATURE, IS_PLAYER, Kept, NOBODY, Thing};

pub(crate) const LEVELS_OF_A_RUN: usize = 2;
pub(crate) const SHARED: &str =
    "a shared graph cannot name an object of a level; use me, who or level";

const PER_WHOLE: i64 = 100;
const INTO: char = '/';
const RUNS: char = ':';

type Outcome<T> = Result<T, Box<EvalAltResult>>;

pub(crate) enum Ended {
    Done(Option<Kept>),
    Waits,
}

enum Onward {
    To(Option<usize>),
    Gives(Kept),
    Waits,
}

struct Stop {
    id: String,
    step: Step,
    next: [Option<usize>; 2],
    fed: BTreeMap<String, String>,
    is_asked: bool,
}

struct Walk {
    takes: Vec<Input>,
    gives: Option<Sort>,
    start: Option<usize>,
    places: BTreeMap<String, usize>,
    stops: Vec<Stop>,
}

pub(crate) struct Graph {
    pub file: String,
    is_shared: bool,
    functions: BTreeMap<String, Walk>,
}

struct Inside<'a> {
    tour: &'a Tour<'a>,
    trail: String,
}

#[derive(Default)]
pub(crate) struct Begin<'a> {
    from: Option<&'a str>,
    values: Handed,
    inside: Option<Inside<'a>>,
}

struct Tour<'a> {
    running: &'a Running,
    engine: &'a Engine,
    graph: &'a Graph,
    function: &'a str,
    place: &'a NativeCallContextStore,
    gives: Option<Sort>,
    inside: Option<Inside<'a>>,
    values: RefCell<Handed>,
}

impl<'a> Begin<'a> {
    pub fn with(values: Handed) -> Begin<'a> {
        Begin {
            values,
            ..Begin::default()
        }
    }

    pub fn again(from: Option<&'a str>, values: Handed) -> Begin<'a> {
        Begin {
            from,
            values,
            inside: None,
        }
    }
}

impl Ended {
    pub fn to_script(&self) -> Dynamic {
        match self {
            Ended::Done(Some(value)) => value.to_script(),
            Ended::Done(None) | Ended::Waits => Dynamic::UNIT,
        }
    }
}

impl Walk {
    fn of(function: &Function) -> Walk {
        let places: BTreeMap<String, usize> = function.boxes.keys().cloned().zip(0..).collect();
        let to = |from: &str, exit: Option<&str>| {
            let next = function.next(from, exit);
            next.and_then(|id| places.get(id).copied())
        };
        let mut fed: BTreeMap<&str, BTreeMap<String, String>> = BTreeMap::new();
        for (to, from) in &function.values {
            if let Some((id, entry)) = to.split_once('.') {
                let entries = fed.entry(id).or_default();
                entries.insert(entry.to_string(), from.clone());
            }
        }
        let asked: BTreeSet<&str> = function.values.values().map(String::as_str).collect();
        let stops = function.boxes.iter().map(|(id, one)| {
            let next = if one.step.has_two_exits() {
                EXITS.map(|exit| to(id, Some(exit)))
            } else {
                [to(id, None), None]
            };
            Stop {
                id: id.clone(),
                step: one.step.clone(),
                next,
                fed: fed.get(id.as_str()).cloned().unwrap_or_default(),
                is_asked: asked.contains(id.as_str()),
            }
        });
        let stops = stops.collect();
        let start = to(START, None);
        Walk {
            takes: function.takes.clone(),
            gives: function.gives,
            start,
            places,
            stops,
        }
    }
}

impl Graph {
    pub fn read(file: &str, text: &str) -> Result<Graph, String> {
        let (read, _) = GraphFile::read(text)?;
        let functions = read.functions.iter();
        Ok(Graph {
            file: file.to_string(),
            is_shared: is_shared(file),
            functions: functions
                .map(|(name, function)| (name.clone(), Walk::of(function)))
                .collect(),
        })
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.functions.keys()
    }

    fn takes(&self, function: &str) -> &[Input] {
        let walk = self.functions.get(function);
        walk.map_or(&[][..], |walk| walk.takes.as_slice())
    }

    pub fn hand(&self, function: &str, given: Vec<Kept>) -> Result<Handed, String> {
        let takes = self.takes(function);
        if takes.len() != given.len() {
            return Err(format!(
                "{function:?} takes {}, and {} values were given",
                all_it_takes(takes),
                given.len()
            ));
        }
        let pairs = takes.iter().zip(given);
        pairs
            .map(|(input, value)| handed(function, input, value))
            .collect()
    }
}

pub(crate) fn sort_of(value: &Kept) -> Sort {
    match value {
        Kept::Flag(_) => Sort::YesOrNo,
        Kept::Whole(_) | Kept::Hundredths(_) => Sort::Number,
        Kept::Text(_) => Sort::Text,
        Kept::Thing(_) => Sort::Object,
    }
}

pub(crate) fn all_it_takes(takes: &[Input]) -> String {
    let names: Vec<&str> = takes.iter().map(|input| input.name.as_str()).collect();
    if names.is_empty() {
        "no value".to_string()
    } else {
        listed(&names, "and")
    }
}

fn short(value: Kept) -> Result<Kept, String> {
    match &value {
        Kept::Text(text) if text.chars().count() > LONGEST_NAME => Err(format!(
            "a text handed from one function to another has up to {LONGEST_NAME} letters"
        )),
        _ => Ok(value),
    }
}

fn handed(function: &str, input: &Input, value: Kept) -> Result<(String, Kept), String> {
    let found = sort_of(&value);
    if found != input.sort {
        return Err(format!(
            "{function:?} takes {} as {}, and {} was given",
            input.name,
            input.sort.what(),
            found.what()
        ));
    }
    Ok((of_an_input(&input.name), short(value)?))
}

pub(crate) fn kept(given: &Given) -> Kept {
    match given {
        Given::Flag(flag) => Kept::Flag(*flag),
        Given::Number(Number::Whole(whole)) => Kept::Whole(*whole),
        Given::Number(Number::Hundredths(count)) => Kept::Hundredths(count.count()),
        Given::Text(text) => Kept::Text(text.clone()),
    }
}

fn hundredths(found: &Kept) -> Option<i128> {
    match found {
        Kept::Whole(whole) => Some(i128::from(*whole) * i128::from(PER_WHOLE)),
        Kept::Hundredths(count) => Some(i128::from(*count)),
        _ => None,
    }
}

fn holds(found: &Kept, is: Is, to: &Kept) -> bool {
    let order = match (hundredths(found), hundredths(to)) {
        (Some(found), Some(to)) => Some(found.cmp(&to)),
        _ => None,
    };
    let is_equal = found == to || order == Some(Ordering::Equal);
    match is {
        Is::Equal => is_equal,
        Is::NotEqual => !is_equal,
        Is::Less => order == Some(Ordering::Less),
        Is::AtMost => matches!(order, Some(Ordering::Less | Ordering::Equal)),
        Is::More => order == Some(Ordering::Greater),
        Is::AtLeast => matches!(order, Some(Ordering::Greater | Ordering::Equal)),
    }
}

fn sum(name: &str, before: Kept, add: Number) -> Result<Kept, String> {
    let sum = match (before, add) {
        (Kept::Whole(before), Number::Whole(add)) => {
            let sum = before.checked_add(add);
            let count = sum.and_then(|sum| sum.checked_mul(PER_WHOLE));
            let fits = count.and_then(Hundredths::new).is_some();
            sum.filter(|_| fits).map(Kept::Whole)
        }
        (Kept::Whole(before), Number::Hundredths(add)) => {
            let before = before.checked_mul(PER_WHOLE);
            let sum = before.and_then(|before| before.checked_add(add.count()));
            sum.and_then(Hundredths::new)
                .map(|sum| Kept::Hundredths(sum.count()))
        }
        (Kept::Hundredths(before), add) => {
            let sum = before.checked_add(add.hundredths().count());
            sum.and_then(Hundredths::new)
                .map(|sum| Kept::Hundredths(sum.count()))
        }
        (other, _) => {
            let what = match other {
                Kept::Flag(_) => "yes or no",
                Kept::Text(_) => "a text",
                _ => "an object",
            };
            return Err(format!("{name:?} holds {what}; only a number can grow"));
        }
    };
    sum.ok_or_else(|| format!("{name:?} would go beyond 10,000,000"))
}

pub(crate) fn told(reason: String) -> Box<EvalAltResult> {
    EvalAltResult::ErrorRuntime(reason.into(), Position::NONE).into()
}

impl Tour<'_> {
    fn hands(&self) -> Result<Rc<RefCell<dyn Hands>>, String> {
        let doer = self.running.doer();
        doer.ok_or_else(|| "nothing here can act for a graph".to_string())
    }

    fn whom(&self, object: &str) -> Result<Option<Thing>, String> {
        let (me, who) = self.running.hands.borrow().clone();
        let thing = |value: &Dynamic| value.read_lock::<Thing>().map(|thing| thing.clone());
        match object {
            "me" => match thing(&me) {
                Some(me) => Ok(Some(me)),
                None => Err("me is no object here".to_string()),
            },
            "who" => Ok(thing(&who)),
            "level" => Ok(Some(Thing::Level)),
            _ if self.graph.is_shared => Err(SHARED.to_string()),
            id => self.hands()?.borrow_mut().object_by_id(id).map(Some),
        }
    }

    fn value_of(&self, source: &str) -> Result<Kept, String> {
        let known = self.values.borrow().get(source).cloned();
        known.ok_or_else(|| match name_of_an_input(source) {
            Some(input) => format!("this function takes no {input:?}"),
            None => format!("needs what box {source} gives, and it has given nothing yet"),
        })
    }

    fn value(&self, stop: &Stop, entry: &str, written: &Given) -> Result<Kept, String> {
        match stop.fed.get(entry) {
            Some(source) => self.value_of(source),
            None => Ok(kept(written)),
        }
    }

    fn value_as(
        &self,
        stop: &Stop,
        entry: &str,
        sort: Option<Sort>,
        written: &Given,
    ) -> Result<Kept, String> {
        match (sort, written) {
            (Some(Sort::Object), Given::Text(object)) if !stop.fed.contains_key(entry) => {
                let thing = self.whom(object)?;
                thing.map(Kept::Thing).ok_or_else(|| NOBODY.to_string())
            }
            _ => self.value(stop, entry, written),
        }
    }

    fn number(&self, stop: &Stop, entry: &str, written: Number) -> Result<Number, String> {
        let value = self.value(stop, entry, &Given::Number(written))?;
        let number = match &value {
            Kept::Whole(whole) => Some(Number::Whole(*whole)),
            Kept::Hundredths(count) => Hundredths::new(*count).map(Number::Hundredths),
            _ => None,
        };
        number.ok_or_else(|| {
            let found = sort_of(&value).what();
            format!("needs a number, and {found} was given")
        })
    }

    fn object(&self, stop: &Stop, written: &str) -> Result<Option<Thing>, String> {
        let Some(source) = stop.fed.get("object") else {
            return self.whom(written);
        };
        match self.value_of(source)? {
            Kept::Thing(thing) => Ok(Some(thing)),
            other => {
                let found = sort_of(&other).what();
                Err(format!("needs an object, and {found} was given"))
            }
        }
    }

    fn hand(&self, stop: &Stop, run: &Run, graph: &Graph) -> Result<Handed, String> {
        let function = &run.function;
        let mut values = Handed::new();
        for input in graph.takes(function) {
            let name = &input.name;
            let value = match (stop.fed.get(name), run.with.get(name)) {
                (Some(source), _) => self.value_of(source)?,
                (None, Some(written)) => self.value_as(stop, name, Some(input.sort), written)?,
                (None, None) => {
                    return Err(format!(
                        "{function:?} takes {name:?}, and this box does not give it"
                    ));
                }
            };
            values.extend([handed(function, input, value)?]);
        }
        Ok(values)
    }

    fn what_waits(&self, id: &str) -> (&str, String, Handed) {
        let mut values = Handed::new();
        let mut tour = self;
        let trail = self.trail();
        loop {
            let before = tour.trail();
            let own = tour.values.borrow();
            for (name, value) in own.iter() {
                values.insert(format!("{before}{name}"), value.clone());
            }
            match &tour.inside {
                Some(inside) => tour = inside.tour,
                None => return (tour.function, format!("{trail}{id}"), values),
            }
        }
    }

    fn trail(&self) -> &str {
        self.inside.as_ref().map_or("", |it| it.trail.as_str())
    }

    fn named_values(&self) -> Vec<(String, String)> {
        let values = self.values.borrow();
        let named = values.iter().map(|(source, value)| {
            let input = name_of_an_input(source);
            let name = input.map_or_else(|| format!("{source} gives"), str::to_string);
            (name, value.shown())
        });
        named.collect()
    }

    fn ask(&self, whom: Option<Thing>, reading: &str) -> Result<Kept, String> {
        let hands = self.hands()?;
        let hands = hands.borrow();
        match (reading, whom) {
            (IS_PLAYER, thing) => Ok(Kept::Flag(thing == Some(Thing::Player))),
            (IS_CREATURE, None) => Ok(Kept::Flag(false)),
            (IS_CREATURE, Some(thing)) => Ok(Kept::Flag(hands.is_creature(&thing))),
            (_, None) => Err(NOBODY.to_string()),
            (_, Some(thing)) => hands.read(&thing, reading),
        }
    }

    fn take(&self, stop: &Stop) -> Result<Onward, String> {
        let exit = |holds: bool| stop.next[usize::from(!holds)];
        Ok(Onward::To(match &stop.step {
            Step::Do { object, action } => {
                let thing = self.object(stop, object)?;
                let thing = thing.ok_or_else(|| NOBODY.to_string())?;
                self.hands()?.borrow_mut().act(&thing, action)?;
                stop.next[0]
            }
            Step::Ask {
                object,
                reading,
                compared,
            } => match (self.ask(self.object(stop, object)?, reading)?, compared) {
                (answer, Some((is, to))) => {
                    exit(holds(&answer, *is, &self.value(stop, "to", to)?))
                }
                (Kept::Flag(answer), None) => exit(answer),
                _ => {
                    return Err(format!(
                        "{reading:?} answers with a number; say what to compare it with"
                    ));
                }
            },
            Step::Check {
                name,
                is,
                to,
                missing,
            } => {
                let found = self.hands()?.borrow().get(name);
                let found = match found {
                    Some(found) => found,
                    None => self.value(stop, "missing", missing)?,
                };
                exit(holds(&found, *is, &self.value(stop, "to", to)?))
            }
            Step::Set { name, to } => {
                let value = self.value(stop, "to", to)?;
                self.hands()?.borrow_mut().set(name, value)?;
                stop.next[0]
            }
            Step::Add { name, add } => {
                let hands = self.hands()?;
                let before = hands.borrow().get(name).unwrap_or(Kept::Whole(0));
                let sum = sum(name, before, self.number(stop, "add", *add)?)?;
                hands.borrow_mut().set(name, sum)?;
                stop.next[0]
            }
            Step::Wait(seconds) => {
                let seconds = self.number(stop, "wait", *seconds)?;
                if seconds.hundredths() < Hundredths::ZERO {
                    return Err(format!("{seconds} is no length of time in seconds"));
                }
                let (function, at, values) = self.what_waits(&stop.id);
                let hands = self.hands()?;
                let seconds = seconds.hundredths();
                hands.borrow_mut().wait(seconds, function, &at, values)?;
                return Ok(Onward::Waits);
            }
            Step::Say(said) => {
                let said = match stop.fed.get("say") {
                    Some(source) => self.value_of(source)?,
                    None => Kept::Text(said.clone()),
                };
                let Kept::Text(said) = said else {
                    let found = sort_of(&said).what();
                    return Err(format!("needs a text, and {found} was given"));
                };
                self.hands()?.borrow_mut().say(&said);
                stop.next[0]
            }
            Step::Cancel(function) => {
                self.hands()?.borrow_mut().cancel(function);
                stop.next[0]
            }
            Step::CancelAll(function) => {
                self.hands()?.borrow_mut().cancel_all(function);
                stop.next[0]
            }
            Step::Run(_) => stop.next[0],
            Step::Compare { value, is, to } => {
                let found = self.value(stop, "compare", value)?;
                exit(holds(&found, *is, &self.value(stop, "to", to)?))
            }
            Step::Give(given) => {
                let value = short(self.value_as(stop, "give", self.gives, given)?)?;
                let found = sort_of(&value);
                return match self.gives {
                    Some(wanted) if wanted == found => Ok(Onward::Gives(value)),
                    Some(wanted) => Err(format!(
                        "this function gives {}, and {} was given",
                        wanted.what(),
                        found.what()
                    )),
                    None => Err("this function says of itself that it gives no value".to_string()),
                };
            }
            Step::Unknown => {
                return Err("this version does not know this kind of box".to_string());
            }
        }))
    }

    fn fail(&self, stop: &Stop) {
        self.running.fail(Failed {
            file: self.graph.file.clone(),
            function: self.function.to_string(),
            at: stop.id.clone(),
        });
    }

    fn keep(&self, stop: &Stop, value: Option<Kept>) {
        if stop.is_asked {
            let mut values = self.values.borrow_mut();
            match value {
                Some(value) => values.insert(stop.id.clone(), value),
                None => values.remove(&stop.id),
            };
        }
    }

    fn wrong(&self, stop: &Stop, reason: String) -> Box<EvalAltResult> {
        self.fail(stop);
        told(reason)
    }

    fn run_script(&self, stop: &Stop, run: &Run, owner: &AST) -> Outcome<()> {
        let name = run.function.as_str();
        let place = self.place.clone();
        let answer = call_script(self.running, self.engine, owner, name, place)?;
        if stop.is_asked {
            let value = if answer.is_unit() {
                Ok(None)
            } else {
                Kept::from_script(&answer).and_then(short).map(Some)
            };
            self.keep(stop, value.map_err(|reason| self.wrong(stop, reason))?);
        }
        Ok(())
    }

    fn run_graph(
        &self,
        stop: &Stop,
        (function, graph): (&str, &Graph),
        begin: Begin,
    ) -> Outcome<Onward> {
        let mut place = self.place.clone();
        place.global.level += LEVELS_OF_A_RUN;
        let goes_on_when_done = begin.inside.is_some();
        let ended = run(self.running, self.engine, graph, function, begin, &place)?;
        match ended {
            Ended::Waits if goes_on_when_done => return Ok(Onward::Waits),
            Ended::Waits => self.keep(stop, None),
            Ended::Done(value) => self.keep(stop, value),
        }
        Ok(Onward::To(stop.next[0]))
    }

    fn inside(&self, stop: &Stop, function: &str) -> Inside<'_> {
        Inside {
            tour: self,
            trail: format!("{}{}{RUNS}{function}{INTO}", self.trail(), stop.id),
        }
    }

    fn run_another(&self, stop: &Stop, run: &Run) -> Outcome<Onward> {
        let name = run.function.as_str();
        match self.running.owner(name) {
            None => {
                let reason = format!("runs {name:?}, which is in no script or graph");
                Err(self.wrong(stop, reason))
            }
            Some(Owner::Script(owner)) => {
                self.run_script(stop, run, &owner)?;
                Ok(Onward::To(stop.next[0]))
            }
            Some(Owner::Graph(graph)) => {
                let graph: &Graph = &graph;
                let values = self.hand(stop, run, graph);
                let begin = Begin {
                    from: None,
                    values: values.map_err(|reason| self.wrong(stop, reason))?,
                    inside: run.until_done.then(|| self.inside(stop, name)),
                };
                self.run_graph(stop, (name, graph), begin)
            }
        }
    }

    fn go_on(&self, walk: &Walk, path: &str, values: &Handed) -> Outcome<Onward> {
        let stop_at = |id: &str| walk.places.get(id).map(|at| &walk.stops[*at]);
        let Some((head, rest)) = path.split_once(INTO) else {
            return match stop_at(path) {
                Some(stop) if matches!(stop.step, Step::Wait(_)) => Ok(Onward::To(stop.next[0])),
                _ => Err(told(format!(
                    "what waited at box {path} ends here: it is no wait any more"
                ))),
            };
        };
        let (id, function) = head.split_once(RUNS).unwrap_or((head, ""));
        let stop = stop_at(id).filter(|stop| matches!(stop.step, Step::Run(_)));
        let (Some(stop), Some(Owner::Graph(graph))) = (stop, self.running.owner(function)) else {
            return Err(told(format!(
                "what waited inside box {id} ends here: the box or {function:?} is gone"
            )));
        };
        let graph: &Graph = &graph;
        if self.running.looks_at_lines() {
            self.running.stands_at_a_box(self.function, id);
        }
        let begin = Begin {
            from: Some(rest),
            values: values.clone(),
            inside: Some(self.inside(stop, function)),
        };
        self.run_graph(stop, (function, graph), begin)
    }

    fn walk(&self, walk: &Walk, from: Option<&str>, values: &Handed) -> Outcome<Ended> {
        if self.place.global.level > limits::DEPTH {
            return Err(EvalAltResult::ErrorStackOverflow(Position::NONE).into());
        }
        let mut onward = match from {
            None => Onward::To(walk.start),
            Some(path) => self.go_on(walk, path, values)?,
        };
        loop {
            let stop = match onward {
                Onward::To(Some(at)) => &walk.stops[at],
                Onward::To(None) => return Ok(Ended::Done(None)),
                Onward::Gives(value) => return Ok(Ended::Done(Some(value))),
                Onward::Waits => return Ok(Ended::Waits),
            };
            if self.running.spend(limits::OPERATIONS_OF_A_BOX) > limits::OPERATIONS {
                self.fail(stop);
                return Err(EvalAltResult::ErrorTerminated(Dynamic::UNIT, Position::NONE).into());
            }
            if let Ok(hands) = self.hands() {
                hands.borrow_mut().ran(self.function, &stop.id);
            }
            if self.running.looks_at_lines() {
                let spot = (self.graph.file.as_str(), self.function, stop.id.as_str());
                self.running
                    .reach_a_box(spot, || self.named_values(), self.place);
            }
            onward = if let Step::Run(run) = &stop.step {
                self.running.tell_of_a_call(&run.function);
                self.run_another(stop, run)?
            } else {
                self.take(stop).map_err(|reason| self.wrong(stop, reason))?
            };
        }
    }
}

fn own_values(begin: &Begin) -> Handed {
    let Some(inside) = begin.inside.as_ref().filter(|_| begin.from.is_some()) else {
        let values = begin.values.iter().filter(|(name, _)| !name.contains(INTO));
        return values
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
    };
    let values = begin.values.iter().filter_map(|(name, value)| {
        let own = name.strip_prefix(inside.trail.as_str())?;
        (!own.contains(INTO)).then(|| (own.to_string(), value.clone()))
    });
    values.collect()
}

pub(crate) fn run(
    running: &Running,
    engine: &Engine,
    graph: &Graph,
    function: &str,
    begin: Begin,
    place: &NativeCallContextStore,
) -> Outcome<Ended> {
    let Some(walk) = graph.functions.get(function) else {
        let gone = EvalAltResult::ErrorFunctionNotFound(function.to_string(), Position::NONE);
        return Err(gone.into());
    };
    let values = own_values(&begin);
    let is_given = |input: &Input| values.contains_key(&of_an_input(&input.name));
    if begin.from.is_none() && !walk.takes.iter().all(is_given) {
        let takes = all_it_takes(&walk.takes);
        return Err(told(format!("takes {takes}, and nothing was given to it")));
    }
    let tour = Tour {
        running,
        engine,
        graph,
        function,
        place,
        gives: walk.gives,
        inside: begin.inside,
        values: RefCell::new(values),
    };
    if !running.looks_at_lines() {
        return tour.walk(walk, begin.from, &begin.values);
    }
    running.enter_graph(&graph.file, function, place);
    let walked = tour.walk(walk, begin.from, &begin.values);
    running.leave_graph();
    walked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(text: &str) -> Number {
        Number::read(text).unwrap()
    }

    #[test]
    fn whole_numbers_and_hundredths_are_compared_by_value_and_other_sorts_never_match() {
        let two = kept(&Given::Number(number("2")));
        for (found, is, wanted) in [
            (Kept::Whole(2), Is::Equal, true),
            (Kept::Hundredths(200), Is::Equal, true),
            (Kept::Hundredths(201), Is::More, true),
            (Kept::Hundredths(199), Is::AtLeast, false),
            (Kept::Whole(1), Is::Less, true),
            (Kept::Whole(2), Is::AtMost, true),
            (Kept::Whole(3), Is::NotEqual, true),
            (Kept::Text("2".to_string()), Is::Equal, false),
            (Kept::Text("2".to_string()), Is::NotEqual, true),
            (Kept::Flag(true), Is::Less, false),
            (Kept::Flag(true), Is::AtLeast, false),
            (Kept::Thing(Thing::Player), Is::NotEqual, true),
        ] {
            assert_eq!(holds(&found, is, &two), wanted, "{found:?} {is:?}");
        }
        let open = Kept::Text("open".to_string());
        assert!(holds(&Kept::Text("open".to_string()), Is::Equal, &open));
        assert!(!holds(&Kept::Text("shut".to_string()), Is::Equal, &open));
        assert!(!holds(&Kept::Text("a".to_string()), Is::Less, &open));
        assert!(holds(&Kept::Flag(false), Is::Equal, &Kept::Flag(false)));
    }

    #[test]
    fn a_sum_keeps_the_sort_of_its_numbers_as_a_script_does() {
        let add = |before, add: &str| sum("levers", before, number(add));
        assert_eq!(add(Kept::Whole(1), "1"), Ok(Kept::Whole(2)));
        assert_eq!(add(Kept::Hundredths(150), "0.5"), Ok(Kept::Hundredths(200)));
        assert_eq!(add(Kept::Whole(1), "0.5"), Ok(Kept::Hundredths(150)));
        assert_eq!(add(Kept::Hundredths(150), "2"), Ok(Kept::Hundredths(350)));
        assert_eq!(
            add(Kept::Whole(10_000_000), "-1"),
            Ok(Kept::Whole(9_999_999))
        );
        for (before, more) in [
            (Kept::Whole(10_000_000), "1"),
            (Kept::Hundredths(1_000_000_000), "0.01"),
            (Kept::Whole(i64::MAX), "1"),
            (Kept::Text("a".to_string()), "1"),
            (Kept::Flag(true), "1"),
        ] {
            assert!(add(before.clone(), more).is_err(), "{before:?}");
        }
    }
}
