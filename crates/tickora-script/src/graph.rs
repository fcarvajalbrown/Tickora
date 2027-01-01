#![allow(deprecated)]

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::rc::Rc;

use rhai::{Dynamic, Engine, EvalAltResult, NativeCallContextStore, Position};
use tickora_project::graph::{EXITS, Function, Given, GraphFile, Is, Number, START, Step};
use tickora_project::{Hundredths, is_shared};

use crate::language::{Failed, Owner, Running, call_script, limits};
use crate::words::{Hands, IS_CREATURE, IS_PLAYER, Kept, NOBODY, Thing};

pub(crate) const LEVELS_OF_A_RUN: usize = 2;
pub(crate) const SHARED: &str =
    "a shared graph cannot name an object of a level; use me, who or level";

const PER_WHOLE: i64 = 100;

type Outcome = Result<(), Box<EvalAltResult>>;

struct Stop {
    id: String,
    step: Step,
    next: [Option<usize>; 2],
}

struct Walk {
    start: Option<usize>,
    places: BTreeMap<String, usize>,
    stops: Vec<Stop>,
}

pub(crate) struct Graph {
    pub file: String,
    is_shared: bool,
    functions: BTreeMap<String, Walk>,
}

struct Tour<'a> {
    running: &'a Running,
    engine: &'a Engine,
    graph: &'a Graph,
    function: &'a str,
    place: &'a NativeCallContextStore,
}

impl Walk {
    fn of(function: &Function) -> Walk {
        let places: BTreeMap<String, usize> = function.boxes.keys().cloned().zip(0..).collect();
        let to = |from: &str, exit: Option<&str>| {
            let next = function.next(from, exit);
            next.and_then(|id| places.get(id).copied())
        };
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
            }
        });
        let stops = stops.collect();
        let start = to(START, None);
        Walk {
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

pub(crate) fn holds(found: &Kept, is: Is, to: &Given) -> bool {
    let order = match to {
        Given::Number(to) => {
            let to = i128::from(to.hundredths().count());
            hundredths(found).map(|found| found.cmp(&to))
        }
        _ => None,
    };
    let is_equal = match (found, to) {
        (Kept::Flag(found), Given::Flag(to)) => found == to,
        (Kept::Text(found), Given::Text(to)) => found == to,
        _ => order == Some(Ordering::Equal),
    };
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

fn told(reason: String) -> Box<EvalAltResult> {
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

    fn ask(&self, object: &str, reading: &str) -> Result<Kept, String> {
        let whom = self.whom(object)?;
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

    fn take(&self, stop: &Stop) -> Result<Option<usize>, String> {
        let exit = |holds: bool| stop.next[usize::from(!holds)];
        Ok(match &stop.step {
            Step::Do { object, action } => {
                let thing = self.whom(object)?.ok_or_else(|| NOBODY.to_string())?;
                self.hands()?.borrow_mut().act(&thing, action)?;
                stop.next[0]
            }
            Step::Ask {
                object,
                reading,
                compared,
            } => match (self.ask(object, reading)?, compared) {
                (answer, Some((is, to))) => exit(holds(&answer, *is, to)),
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
                let found = found.unwrap_or_else(|| kept(missing));
                exit(holds(&found, *is, to))
            }
            Step::Set { name, to } => {
                self.hands()?.borrow_mut().set(name, kept(to))?;
                stop.next[0]
            }
            Step::Add { name, add } => {
                let hands = self.hands()?;
                let before = hands.borrow().get(name).unwrap_or(Kept::Whole(0));
                let sum = sum(name, before, *add)?;
                hands.borrow_mut().set(name, sum)?;
                stop.next[0]
            }
            Step::Wait(seconds) => {
                let seconds = seconds.hundredths();
                let hands = self.hands()?;
                hands.borrow_mut().wait(seconds, self.function, &stop.id)?;
                None
            }
            Step::Say(said) => {
                self.hands()?.borrow_mut().say(said);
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
            Step::Unknown => {
                return Err("this version does not know this kind of box".to_string());
            }
        })
    }

    fn fail(&self, stop: &Stop) {
        self.running.fail(Failed {
            file: self.graph.file.clone(),
            function: self.function.to_string(),
            at: stop.id.clone(),
        });
    }

    #[allow(deprecated)]
    fn run_another(&self, stop: &Stop, name: &str) -> Outcome {
        match self.running.owner(name) {
            None => {
                self.fail(stop);
                Err(told(format!(
                    "runs {name:?}, which is in no script or graph"
                )))
            }
            Some(Owner::Script(owner)) => {
                let place = self.place.clone();
                call_script(self.running, self.engine, &owner, name, place).map(drop)
            }
            Some(Owner::Graph(graph)) => {
                let mut place = self.place.clone();
                place.global.level += LEVELS_OF_A_RUN;
                run(self.running, self.engine, &graph, name, None, &place)
            }
        }
    }

    #[allow(deprecated)]
    fn walk(&self, walk: &Walk, from: Option<&str>) -> Outcome {
        if self.place.global.level > limits::DEPTH {
            return Err(EvalAltResult::ErrorStackOverflow(Position::NONE).into());
        }
        let mut next = match from {
            None => walk.start,
            Some(id) => {
                let waited = walk.places.get(id).map(|at| &walk.stops[*at]);
                match waited {
                    Some(stop) if matches!(stop.step, Step::Wait(_)) => stop.next[0],
                    _ => {
                        return Err(told(format!(
                            "what waited at box {id} ends here: it is no wait any more"
                        )));
                    }
                }
            }
        };
        while let Some(at) = next {
            let stop = &walk.stops[at];
            if self.running.spend(limits::OPERATIONS_OF_A_BOX) > limits::OPERATIONS {
                self.fail(stop);
                return Err(EvalAltResult::ErrorTerminated(Dynamic::UNIT, Position::NONE).into());
            }
            if let Ok(hands) = self.hands() {
                hands.borrow_mut().ran(self.function, &stop.id);
            }
            if self.running.looks_at_lines() {
                let (file, function) = (&self.graph.file, self.function);
                self.running
                    .reach_a_box(file, function, &stop.id, self.place);
            }
            if let Step::Run(name) = &stop.step {
                self.running.tell_of_a_call(name);
                self.run_another(stop, name)?;
            }
            next = self.take(stop).map_err(|reason| {
                self.fail(stop);
                told(reason)
            })?;
        }
        Ok(())
    }
}

pub(crate) fn run(
    running: &Running,
    engine: &Engine,
    graph: &Graph,
    function: &str,
    from: Option<&str>,
    place: &NativeCallContextStore,
) -> Outcome {
    let Some(walk) = graph.functions.get(function) else {
        let gone = EvalAltResult::ErrorFunctionNotFound(function.to_string(), Position::NONE);
        return Err(gone.into());
    };
    let tour = Tour {
        running,
        engine,
        graph,
        function,
        place,
    };
    if !running.looks_at_lines() {
        return tour.walk(walk, from);
    }
    running.enter_graph(&graph.file, function, place);
    let walked = tour.walk(walk, from);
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
        let two = Given::Number(number("2"));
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
        let open = Given::Text("open".to_string());
        assert!(holds(&Kept::Text("open".to_string()), Is::Equal, &open));
        assert!(!holds(&Kept::Text("shut".to_string()), Is::Equal, &open));
        assert!(!holds(&Kept::Text("a".to_string()), Is::Less, &open));
        assert!(holds(&Kept::Flag(false), Is::Equal, &Given::Flag(false)));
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
