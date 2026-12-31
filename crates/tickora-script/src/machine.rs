use std::collections::{BTreeMap, BTreeSet};

use tickora_core::path::AssetPath;
use tickora_project::graph::{GraphFile, Step};
use tickora_project::{Answers, Hundredths, Project, Reading, is_graph};

use crate::check::scripts_of;
use crate::graph::{Walk, holds, kept};
use crate::words::Kept;

pub const SPEED: &str = "speed";
pub const ANIMATION_ENDED: &str = "animation_ended";
pub(crate) const ONLY_IN_A_MACHINE: &str =
    "belongs in a state machine, which an object names in its setting \"state_machine\"";
pub(crate) const NOT_IN_A_MACHINE: &str = "has no place in a state machine: it holds animations, blends and questions, and changes nothing";

pub trait Facts {
    fn read(&self, object: &str, reading: &str) -> Result<Kept, String>;
    fn get(&self, name: &str) -> Option<Kept>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State<'a> {
    pub id: &'a str,
    pub animation: &'a str,
    pub is_loop: bool,
    pub speed: Hundredths,
    pub by_steps: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Turn {
    pub to: Option<String>,
    pub blend: Hundredths,
    pub passed: Vec<String>,
    pub mistake: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Machine {
    name: String,
    walk: Walk,
}

pub fn readings_of_a_machine() -> [Reading; 2] {
    let reading = |name: &str, answers: Answers, help: &str| Reading {
        name: name.to_string(),
        answers,
        help: help.to_string(),
    };
    [
        reading(
            SPEED,
            Answers::Number,
            "How fast it moves, in centimetres a second; only in a state machine",
        ),
        reading(
            ANIMATION_ENDED,
            Answers::YesOrNo,
            "Whether the animation of the state played to its end, never for a loop; only in a state machine",
        ),
    ]
}

pub fn is_of_a_machine(reading: &str) -> bool {
    [SPEED, ANIMATION_ENDED].contains(&reading)
}

fn state<'a>(id: &'a str, step: &'a Step) -> Option<State<'a>> {
    match step {
        Step::Play {
            animation,
            is_loop,
            speed,
            by_steps,
        } => Some(State {
            id,
            animation,
            is_loop: *is_loop,
            speed: speed.hundredths(),
            by_steps: *by_steps,
        }),
        _ => None,
    }
}

fn answered(facts: &dyn Facts, step: &Step) -> Result<bool, String> {
    match step {
        Step::Ask {
            object,
            reading,
            compared,
        } => match (facts.read(object, reading)?, compared) {
            (answer, Some((is, to))) => Ok(holds(&answer, *is, to)),
            (Kept::Flag(answer), None) => Ok(answer),
            _ => Err(format!(
                "{reading:?} answers with a number; say what to compare it with"
            )),
        },
        Step::Check {
            name,
            is,
            to,
            missing,
        } => {
            let found = facts.get(name).unwrap_or_else(|| kept(missing));
            Ok(holds(&found, *is, to))
        }
        _ => Err(NOT_IN_A_MACHINE.to_string()),
    }
}

impl Machine {
    pub fn read(file: &GraphFile, name: &str) -> Option<Machine> {
        let function = file.functions.get(name)?;
        function.is_a_state_machine().then(|| Machine {
            name: name.to_string(),
            walk: Walk::of(function),
        })
    }

    pub fn all(project: &Project, level: &AssetPath) -> BTreeMap<String, Machine> {
        let graphs = scripts_of(project, level).filter(|(file, _)| is_graph(file));
        let mut machines = BTreeMap::new();
        for (file, _) in graphs.filter_map(|(_, text)| GraphFile::read(text).ok()) {
            for name in file.functions.keys() {
                let machine = Machine::read(&file, name);
                machines.extend(machine.map(|machine| (name.clone(), machine)));
            }
        }
        machines
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn states(&self) -> impl Iterator<Item = State<'_>> {
        let stops = self.walk.stops.iter();
        stops.filter_map(|stop| state(&stop.id, &stop.step))
    }

    pub fn state(&self, id: &str) -> Option<State<'_>> {
        let at = *self.walk.places.get(id)?;
        let stop = &self.walk.stops[at];
        state(&stop.id, &stop.step)
    }

    pub fn turn(&self, from: Option<&str>, facts: &dyn Facts) -> Turn {
        let walk = &self.walk;
        let mut next = match from {
            None => walk.start,
            Some(id) => {
                let stop = walk.places.get(id).map(|at| &walk.stops[*at]);
                stop.and_then(|stop| stop.next[0])
            }
        };
        let mut turn = Turn::default();
        let mut seen = BTreeSet::new();
        while let Some(at) = next {
            let stop = &walk.stops[at];
            if !seen.insert(at) {
                turn.mistake = Some(format!(
                    "box {}: these questions lead back to each other and to no state",
                    stop.id
                ));
                break;
            }
            if state(&stop.id, &stop.step).is_some() {
                turn.to = Some(stop.id.clone());
                break;
            }
            turn.passed.push(stop.id.clone());
            if let Step::Blend(seconds) = &stop.step {
                turn.blend = seconds.hundredths();
                next = stop.next[0];
                continue;
            }
            match answered(facts, &stop.step) {
                Ok(holds) => next = stop.next[usize::from(!holds)],
                Err(reason) => {
                    turn.mistake = Some(format!("box {}: {reason}", stop.id));
                    break;
                }
            }
        }
        turn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEGS: &str = r#"{
  "format": "tickora-graph 0",
  "functions": {
    "door": {"boxes": {"say-a": {"say": "Hello."}}, "wires": {"start": "say-a"}},
    "legs": {
      "boxes": {
        "ask-fast": {"ask": "speed", "object": "me", "is": "at_least", "to": 300},
        "ask-slow": {"ask": "speed", "object": "me", "is": "less", "to": 250},
        "blend-up": {"blend": 0.2},
        "check-lame": {"check": "lame", "is": "equal", "to": true, "missing": false},
        "play-run": {"play": "run"},
        "play-walk": {"play": "walk", "speed": 50, "loop": false, "by_steps": true}
      },
      "wires": {
        "start": "play-walk",
        "play-walk": "ask-fast",
        "ask-fast.yes": "check-lame",
        "check-lame.no": "blend-up",
        "blend-up": "play-run",
        "play-run": "ask-slow",
        "ask-slow.yes": "play-walk"
      }
    }
  }
}"#;

    struct Going {
        speed: i64,
        lame: Option<bool>,
    }

    impl Facts for Going {
        fn read(&self, object: &str, reading: &str) -> Result<Kept, String> {
            match (object, reading) {
                ("me", SPEED) => Ok(Kept::Hundredths(self.speed * 100)),
                _ => Err("nobody knows".to_string()),
            }
        }

        fn get(&self, name: &str) -> Option<Kept> {
            self.lame.filter(|_| name == "lame").map(Kept::Flag)
        }
    }

    fn legs(text: &str) -> Machine {
        Machine::read(&GraphFile::read(text).unwrap().0, "legs").unwrap()
    }

    #[test]
    fn a_state_is_left_only_by_the_way_its_questions_open() {
        let machine = legs(LEGS);
        let going = |speed, lame| Going { speed, lame };
        let first = machine.turn(None, &going(0, None));
        assert_eq!(first.to.as_deref(), Some("play-walk"));
        let walk = Some("play-walk");
        assert_eq!(machine.turn(walk, &going(299, None)).to, None);
        let runs = machine.turn(walk, &going(300, None));
        assert_eq!(runs.to.as_deref(), Some("play-run"));
        assert_eq!(runs.blend, Hundredths::new(20).unwrap());
        assert_eq!(runs.passed, ["ask-fast", "check-lame", "blend-up"]);
        assert_eq!(machine.turn(walk, &going(300, Some(true))).to, None);
        let run = Some("play-run");
        assert_eq!(machine.turn(run, &going(250, None)).to, None);
        let walks = machine.turn(run, &going(249, None));
        assert_eq!((walks.to.as_deref(), walks.blend), (walk, Hundredths::ZERO));
    }

    #[test]
    fn a_state_tells_how_its_animation_is_played_and_a_plain_function_is_no_machine() {
        let machine = legs(LEGS);
        assert_eq!(machine.states().count(), 2);
        let walk = machine.state("play-walk").unwrap();
        assert_eq!((walk.animation, walk.is_loop), ("walk", false));
        assert_eq!((walk.speed, walk.by_steps), (Hundredths::whole(50), true));
        let run = machine.state("play-run").unwrap();
        assert_eq!((run.is_loop, run.speed), (true, Hundredths::whole(100)));
        assert_eq!(machine.state("ask-fast"), None);
        let (file, _) = GraphFile::read(LEGS).unwrap();
        assert!(Machine::read(&file, "door").is_none());
        assert!(Machine::read(&file, "nowhere").is_none());
    }

    #[test]
    fn questions_in_a_ring_and_questions_without_an_answer_leave_the_state_as_it_is() {
        let facts = Going {
            speed: 400,
            lame: None,
        };
        let ring = LEGS.replace(
            "\"check-lame.no\": \"blend-up\"",
            "\"check-lame.no\": \"ask-fast\"",
        );
        let turn = legs(&ring).turn(Some("play-walk"), &facts);
        assert_eq!(turn.to, None);
        assert!(turn.mistake.unwrap().contains("lead back to each other"));
        let unknown = LEGS.replace("\"ask\": \"speed\"", "\"ask\": \"is_open\"");
        let turn = legs(&unknown).turn(Some("play-walk"), &facts);
        assert_eq!(turn.to, None);
        assert_eq!(turn.mistake.as_deref(), Some("box ask-fast: nobody knows"));
    }
}
