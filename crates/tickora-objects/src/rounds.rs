use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_play::mover::distance;
use tickora_play::{Mode, Nodes, Place, Tile};
use tickora_project::Warning;

use crate::creature::CreatureState;
use crate::events::hash_text;
use crate::plan::{Body, Plan, Row};
use crate::points::Points;
use crate::waiting::ticks;
use crate::way::{Around, Person};

const WHOLE: u32 = 10_000;
const NEAR_ENOUGH_CM: i32 = 100;
const OUT_OF_REACH: &str = "is a path node that the creature on this path cannot reach";

#[derive(Clone, Debug)]
pub(crate) struct NodePlan {
    next: String,
    waits: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct PathPlan {
    first: String,
    keeps_to_it: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundState {
    pub goes_to: String,
}

#[derive(Clone, Copy)]
pub(crate) struct Before {
    pub mode: Mode,
    pub target: Tile,
    pub timer: u32,
}

impl Component for RoundState {
    const NAME: &'static str = "walks_a_round";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hash_text(hasher, &self.goes_to);
    }

    fn fields(&self) -> Fields {
        vec![("goes_to", FieldValue::Text(self.goes_to.clone()))]
    }
}

impl NodePlan {
    pub fn new(row: &Row) -> NodePlan {
        NodePlan {
            next: row.text("next"),
            waits: ticks(row.number("waits")).max(1),
        }
    }
}

impl PathPlan {
    pub fn new(row: &Row) -> Option<PathPlan> {
        let first = row.text("path");
        let keeps_to_it = u32::try_from(row.number("keeps_to_path").count());
        (!first.is_empty()).then(|| PathPlan {
            first,
            keeps_to_it: keeps_to_it.unwrap_or_default(),
        })
    }

    fn round<'a>(&self, plan: &'a Plan) -> Vec<(&'a Row, &'a NodePlan)> {
        let mut known = BTreeSet::new();
        let mut round = Vec::new();
        let mut id = self.first.as_str();
        while let Some(row) = plan.row(id).filter(|row| known.insert(row.id.as_str())) {
            let Body::Node(node) = &row.body else {
                break;
            };
            round.push((row, node));
            id = &node.next;
        }
        round
    }

    fn after(&self, round: &[(&Row, &NodePlan)], number: usize) -> usize {
        let next = round[number].1.next.as_str();
        let next = round.iter().position(|(row, _)| row.id == next);
        next.unwrap_or(0)
    }

    pub fn walk(
        &self,
        plan: &Plan,
        world: &World,
        around: &Around,
        before: Before,
        (creature, state): (&mut CreatureState, &mut RoundState),
    ) {
        let stalker = &mut creature.stalker;
        let begins_to_wait = stalker.timer > before.timer;
        let has_a_new_goal = stalker.target != before.target || before.mode != Mode::Patrol;
        if !begins_to_wait && !has_a_new_goal {
            return;
        }
        let round = self.round(plan);
        if round.is_empty() {
            return;
        }
        let here = around.tile_of(creature.at);
        let goal = round.iter().position(|(row, _)| row.id == state.goes_to);
        let mut number = goal.unwrap_or(0);
        let tile_at = |number: usize| tile_near(around.nodes, &around.person, round[number].0.at);
        let is_there = goal.is_some_and(|number| tile_at(number) == Some(here));
        if begins_to_wait && is_there {
            stalker.timer = round[number].1.waits;
        }
        if !has_a_new_goal || !keeps_to(self.keeps_to_it, &mut creature.rng) {
            return;
        }
        if is_there {
            number = self.after(&round, number);
        }
        let is_reached = around.reached_from(here);
        for _ in 0..round.len() {
            let row = round[number].0;
            let tile = tile_at(number).filter(|tile| row.is_on(world) && is_reached(*tile));
            if let Some(tile) = tile {
                state.goes_to.clone_from(&row.id);
                stalker.target = tile;
                return;
            }
            number = self.after(&round, number);
        }
    }
}

fn tile_near(nodes: &Nodes, person: &Person, at: Location) -> Option<Tile> {
    let tile = person.nearest(nodes, at)?;
    let away = distance(nodes.point(tile)?, at);
    (away <= Fx::from_int(NEAR_ENOUGH_CM)).then_some(tile)
}

fn keeps_to(share: u32, rng: &mut Rng) -> bool {
    share >= WHOLE || rng.below(WHOLE) < share
}

pub(crate) fn has_nodes(rows: &[Row]) -> bool {
    rows.iter().any(|row| matches!(row.body, Body::Node(_)))
}

pub(crate) fn warnings(plan: &Plan, points: &Points, person: &Person) -> Vec<Warning> {
    let mut told = Vec::new();
    let mut known = BTreeSet::new();
    for creature in &plan.rows {
        let Body::Creature(body) = &creature.body else {
            continue;
        };
        let (Some(path), Some(region)) = (&body.path, points.region(&creature.id)) else {
            continue;
        };
        for (row, _) in path.round(plan) {
            let nodes = region.gates.all();
            let is_far = tile_near(nodes, person, row.at).is_none();
            if is_far && known.insert(row.id.as_str()) {
                told.push(Warning {
                    object: Some(row.id.clone()),
                    reason: OUT_OF_REACH.to_string(),
                });
            }
        }
    }
    told
}
