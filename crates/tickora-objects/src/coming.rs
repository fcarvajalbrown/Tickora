use std::collections::BTreeSet;

use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_play::mover::distance;
use tickora_play::stalker::Mode;
use tickora_play::{Stalker, Tile};

use crate::creature::{CreaturePlan, CreatureState, Headway, STRIDE_CM};
use crate::crossing::Arrival;
use crate::door::Passage;
use crate::following::{Beings, WayOut};
use crate::plan::{Body, Plan, Row};
use crate::points::{Region, door_at};
use crate::stages::Objects;
use crate::way::Person;

pub const NEAREST_ON_ARRIVAL_CM: i32 = 400;
const BESIDE_THE_ARRIVAL_CM: i32 = 100;
const DOOR_IS_HEARD: Fx = Fx::ONE;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coming {
    pub name: String,
    pub mode: Mode,
    pub way: WayOut,
}

fn named(plan: &Plan) -> impl Iterator<Item = (&Row, &CreaturePlan)> {
    let creatures = plan.rows.iter().filter_map(|row| match &row.body {
        Body::Creature(creature) => Some((row, creature)),
        _ => None,
    });
    creatures.filter(|(_, creature)| !creature.comes_along.is_empty())
}

fn state<'a>(world: &'a mut World, row: &Row) -> Option<&'a mut CreatureState> {
    world.get_mut(row.entity?)
}

fn length(from: Location, route: &[(Tile, Location)]) -> Fx {
    let mut here = from;
    let mut length = Fx::ZERO;
    for (_, next) in route {
        length = length.saturating_add(distance(here, *next));
        here = *next;
    }
    length
}

fn far_enough(region: &Region, person: &Person, from: Location, away_from: Location) -> Location {
    let nodes = region.gates.left();
    let Some(here) = person.nearest(nodes, from) else {
        return from;
    };
    let gap = |tile: Tile| {
        let point = nodes.point(tile);
        point.map_or(Fx::ZERO, |point| nodes.away(point, away_from))
    };
    let nearest = Fx::from_int(NEAREST_ON_ARRIVAL_CM);
    let found = nodes.nearest_where(here, |tile| gap(tile) >= nearest);
    let farthest = || {
        let tiles = nodes.tiles_joined(here).into_iter();
        tiles.max_by_key(|tile| (gap(*tile), *tile))
    };
    let found = found.or_else(farthest);
    found.and_then(|tile| nodes.point(tile)).unwrap_or(from)
}

impl Objects {
    pub fn bodies(&self) -> BTreeSet<String> {
        let plan = self.plan();
        let names = named(&plan).map(|(_, creature)| creature.comes_along.clone());
        names.collect()
    }

    pub(crate) fn know_who_is_here(&mut self, beings: &Beings, level: &str) {
        let plan = self.plan();
        let absent = named(&plan)
            .filter(|(_, creature)| beings.is_absent(&creature.comes_along, level))
            .map(|(row, _)| row.id.clone());
        self.absent = absent.collect();
        self.is_followed = beings.is_hunted();
    }

    pub(crate) fn who_comes_after(&mut self, world: &World, feet: Location) -> Vec<Coming> {
        let plan = self.plan();
        let Some(person) = self.points_mut().person else {
            return Vec::new();
        };
        let mut coming = Vec::new();
        for (row, creature) in named(&plan) {
            let state = row
                .entity
                .and_then(|it| world.get::<CreatureState>(it))
                .filter(|state| !state.asleep && self.is_here(world, row));
            let Some(state) = state else {
                continue;
            };
            let speed = match state.stalker.mode {
                Mode::Hunt => creature.tuning.hunt_cm_per_tick,
                Mode::Search | Mode::Investigate
                    if distance(state.at, feet) <= creature.hears_to =>
                {
                    creature.tuning.investigate_cm_per_tick
                }
                _ => continue,
            };
            let points = self.points_mut();
            points.look_at_the_doors(&plan, world, &row.id);
            let Some(region) = points.region(&row.id) else {
                continue;
            };
            let nodes = region.gates.left();
            let ends = person
                .nearest(nodes, state.at)
                .zip(person.nearest(nodes, feet));
            let Some((from, to)) = ends else {
                continue;
            };
            if nodes.steps_between(from, to).is_none() {
                continue;
            }
            let route = nodes.steps(from, to, usize::MAX);
            let passages = points.passages.iter().enumerate();
            let broken = passages.filter(|(door, passage)| {
                let closes = region.gates.closes(*door);
                **passage == Passage::Breaks && route.iter().any(|(tile, _)| closes.contains(tile))
            });
            let ticks_at_doors = broken
                .filter_map(|(door, _)| door_at(&plan, door))
                .map(|(_, door)| door.holds_for())
                .sum();
            coming.push(Coming {
                name: creature.comes_along.clone(),
                mode: state.stalker.mode,
                way: WayOut {
                    length_cm: length(state.at, &route),
                    cm_a_tick: speed,
                    ticks_at_doors,
                    least_ticks: creature.comes_after,
                },
            });
        }
        coming
    }

    pub(crate) fn comes_in(&mut self, world: &mut World, name: &str, arrival: &Arrival) {
        let plan = self.plan();
        let Some((row, creature)) = named(&plan).find(|(_, it)| it.comes_along == name) else {
            return;
        };
        let points = self.points_mut();
        points.look_at_the_doors(&plan, world, &row.id);
        let Some((person, region)) = points.person.zip(points.region(&row.id)) else {
            return;
        };
        let nodes = region.gates.left();
        let tile = nodes.nearest(arrival.at, BESIDE_THE_ARRIVAL_CM, person.arms_cm);
        let tile = tile.or_else(|| person.nearest(nodes, arrival.at));
        let stands = tile.and_then(|tile| Some((tile, nodes.point(tile)?)));
        let Some((tile, at)) = stands else {
            self.note(row, None, "cannot come in: it cannot stand at the arrival");
            return;
        };
        if let Some(state) = state(world, row) {
            state.at = at;
            state.yaw = arrival.yaw_in_hundredths();
            state.asleep = false;
            state.ticks_held_up = 0;
            state.gave_up_on = None;
            state.headway = Headway::default();
            state.stalker = Stalker {
                mode: Mode::Search,
                timer: creature.tuning.bold.search_ticks.max(1),
                ..Stalker::at(tile)
            };
        }
        self.absent.remove(&row.id);
        self.note(row, None, "came through the door after the player");
    }

    pub(crate) fn hear_it_come(&mut self, name: &str, before: Fx, left: Fx, at: Location) {
        let plan = self.plan();
        let Some((row, creature)) = named(&plan).find(|(_, it)| it.comes_along == name) else {
            return;
        };
        let stride = Fx::from_int(STRIDE_CM);
        let steps = |far: Fx| (far / stride).floor_to_int();
        if steps(before) != steps(left) {
            let file = creature.step_sound(row, steps(left) as u32).to_string();
            self.sound(&file, at);
        }
    }

    pub(crate) fn door_opens_for_it(&mut self, arrival: &Arrival) {
        self.sound(&arrival.sound, arrival.at);
        self.noise(arrival.at, DOOR_IS_HEARD);
    }

    pub(crate) fn nobody_behind_the_door(
        &mut self,
        world: &mut World,
        feet: Location,
        still_hunts: &BTreeSet<String>,
    ) {
        let plan = self.plan();
        let Some(person) = self.points_mut().person else {
            return;
        };
        for row in &plan.rows {
            let Body::Creature(creature) = &row.body else {
                continue;
            };
            if !self.is_here(world, row) {
                continue;
            }
            let goes_on = still_hunts.contains(&creature.comes_along);
            let mut points = std::mem::take(self.points_mut());
            points.look_at_the_doors(&plan, world, &row.id);
            let region = points.region(&row.id);
            let near = state(world, row)
                .filter(|state| !state.asleep)
                .zip(region)
                .filter(|(state, _)| {
                    distance(state.at, feet) < Fx::from_int(NEAREST_ON_ARRIVAL_CM)
                });
            let was_near = near.is_some();
            if let Some((state, region)) = near {
                state.at = far_enough(region, &person, state.at, feet);
                state.headway = Headway::default();
                if state.stalker.mode == Mode::Hunt && !goes_on {
                    let nodes = region.gates.left();
                    let own = person.nearest(nodes, state.at);
                    state.stalker.mode = Mode::Search;
                    state.stalker.target = own.unwrap_or(state.stalker.target);
                    state.stalker.timer = creature.tuning.bold.search_ticks.max(1);
                    state.stalker.sees_quarry = false;
                }
            }
            *self.points_mut() = points;
            if was_near {
                self.note(row, None, "was too near the door, so it stands farther off");
            }
        }
    }
}
