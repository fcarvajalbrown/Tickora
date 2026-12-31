use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tickora_core::ecs::World;

use crate::plan::{Body, Row};
use crate::stages::Objects;
use crate::waiting::TICKS_PER_SECOND;

pub(crate) const AIRBORNE: &str = "airborne";
pub(crate) const BURST: &str = "burst";
const RUNS_KEPT: usize = 4;
const BURSTS_KEPT: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Given {
    runs: Vec<(Option<u64>, Option<u64>)>,
    bursts: Vec<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Airborne {
    moved: u64,
    given: BTreeMap<String, Given>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Emitting {
    pub id: String,
    pub now: f64,
    pub runs: Vec<[f64; 2]>,
    pub bursts: Vec<f64>,
}

fn keep_the_last<T>(all: &mut Vec<T>, most: usize) {
    let old = all.len().saturating_sub(most);
    all.drain(..old);
}

fn seconds(ticks: u64) -> f64 {
    ticks as f64 / TICKS_PER_SECOND as f64
}

fn runs_without_a_record(is_on: bool) -> Vec<(Option<u64>, Option<u64>)> {
    if is_on {
        vec![(None, None)]
    } else {
        Vec::new()
    }
}

impl Airborne {
    pub fn is_unused(&self) -> bool {
        *self == Airborne::default()
    }

    pub fn go_on(&mut self) {
        self.moved += 1;
    }

    pub fn switched(&mut self, id: &str, on: bool) {
        let now = self.moved;
        let given = self.given.entry(id.to_string()).or_default();
        if on {
            given.runs.push((Some(now), None));
            keep_the_last(&mut given.runs, RUNS_KEPT);
            return;
        }
        match given.runs.last_mut() {
            Some((_, end)) if end.is_none() => *end = Some(now),
            _ => given.runs.push((None, Some(now))),
        }
    }

    pub fn burst(&mut self, id: &str, is_on: bool) {
        let given = self.given.entry(id.to_string());
        let given = given.or_insert_with(|| Given {
            runs: runs_without_a_record(is_on),
            bursts: Vec::new(),
        });
        if given.bursts.last() != Some(&self.moved) {
            given.bursts.push(self.moved);
            keep_the_last(&mut given.bursts, BURSTS_KEPT);
        }
    }

    fn emitting(&self, id: &str, is_on: bool) -> Emitting {
        let given = self.given.get(id).cloned();
        let given = given.unwrap_or_else(|| Given {
            runs: runs_without_a_record(is_on),
            bursts: Vec::new(),
        });
        let runs = given.runs.iter().map(|(from, to)| {
            [
                from.map_or(f64::NEG_INFINITY, seconds),
                to.map_or(f64::INFINITY, seconds),
            ]
        });
        Emitting {
            id: id.to_string(),
            now: seconds(self.moved),
            runs: runs.collect(),
            bursts: given.bursts.iter().copied().map(seconds).collect(),
        }
    }
}

fn gives_off(row: &&Row) -> bool {
    matches!(row.body, Body::Particles)
}

impl Objects {
    pub fn emitting(&self, world: &World) -> Vec<Emitting> {
        let plan = self.plan();
        let rows = plan.rows.iter().filter(gives_off);
        rows.map(|row| self.airborne().emitting(&row.id, row.is_on(world)))
            .collect()
    }

    pub(crate) fn let_the_air_move(&mut self) {
        if self.plan().rows.iter().any(|row| gives_off(&row)) {
            self.airborne_mut().go_on();
        }
    }
}
