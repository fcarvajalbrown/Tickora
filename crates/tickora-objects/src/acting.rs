use std::collections::{BTreeMap, BTreeSet, VecDeque};

use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_play::mover::distance;
use tickora_script::machine::{ANIMATION_ENDED, SPEED, State};
use tickora_script::words::{IS_CREATURE, IS_PLAYER};
use tickora_script::{Facts, Kept, Machine, Thing};

use crate::creature::{self, CreatureState};
use crate::drawn::{Drawn, Posed};
use crate::plan::{Body, Row};
use crate::stages::Objects;
use crate::waiting::{TICKS_PER_SECOND, ticks};

const TICKS_OF_A_MISSING_ANIMATION: u32 = TICKS_PER_SECOND as u32;
const MOST_LAYERS: usize = 4;
const TICKS_OF_A_SPEED: usize = 8;
const FARTHEST_STEP_CM: i32 = 100;
const PARTS_OF_A_CENTIMETRE: i32 = 100;
const PERCENT: i32 = 100;
const ME: &str = "me";
const LEVEL: &str = "level";

#[derive(Clone, Debug)]
pub(crate) struct MachinePlan {
    machine: Machine,
    lengths: BTreeMap<String, Fx>,
    missing: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Layer {
    state: String,
    at: Fx,
    share: Fx,
    has_ended: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Acting {
    layers: Vec<Layer>,
    blend: Fx,
    is_settled: bool,
    was_at: Option<Location>,
    walked: VecDeque<Fx>,
    passed: Vec<String>,
    mistakes: BTreeSet<String>,
    told: BTreeSet<String>,
}

struct Known<'a> {
    objects: &'a Objects,
    world: &'a World,
    row: &'a Row,
    speed: Fx,
    has_ended: bool,
}

impl Facts for Known<'_> {
    fn read(&self, object: &str, reading: &str) -> Result<Kept, String> {
        match reading {
            SPEED => {
                let parts = self.speed * Fx::from_int(PARTS_OF_A_CENTIMETRE);
                return Ok(Kept::Hundredths(parts.floor_to_int()));
            }
            ANIMATION_ENDED => return Ok(Kept::Flag(self.has_ended)),
            IS_PLAYER => return Ok(Kept::Flag(false)),
            _ => {}
        }
        let thing = match object {
            ME => Thing::Object(self.row.id.clone()),
            LEVEL => Thing::Level,
            id => Thing::Object(id.to_string()),
        };
        if reading == IS_CREATURE {
            return Ok(Kept::Flag(self.objects.is_a_creature(&thing)));
        }
        self.objects.read(self.world, &thing, reading)
    }

    fn get(&self, name: &str) -> Option<Kept> {
        self.objects.remembered(name)
    }
}

impl MachinePlan {
    pub fn new(machine: Machine, length: impl Fn(&str) -> Option<u32>) -> MachinePlan {
        let mut lengths = BTreeMap::new();
        let mut missing = BTreeSet::new();
        for state in machine.states() {
            let known = length(state.animation);
            if known.is_none() {
                missing.insert(state.animation.to_string());
            }
            let ticks = known.unwrap_or(TICKS_OF_A_MISSING_ANIMATION).max(1);
            let ticks = Fx::from_int(i32::try_from(ticks).unwrap_or(i32::MAX));
            lengths.insert(state.animation.to_string(), ticks);
        }
        MachinePlan {
            machine,
            lengths,
            missing,
        }
    }

    fn length(&self, state: &State) -> Fx {
        let known = self.lengths.get(state.animation).copied();
        known.unwrap_or(Fx::from_int(TICKS_PER_SECOND as i32))
    }

    fn layer(&self, id: &str, share: Fx, walk: Option<Fx>) -> Layer {
        let state = self.machine.state(id);
        let in_step = state.and_then(|state| self.in_step(&state, walk));
        Layer {
            state: id.to_string(),
            at: in_step.unwrap_or(Fx::ZERO),
            share,
            has_ended: false,
        }
    }

    fn in_step(&self, state: &State, walk: Option<Fx>) -> Option<Fx> {
        let walk = walk.filter(|_| state.by_steps)?;
        let length = self.length(state);
        Some((walk * length).min(length))
    }

    fn advance(&self, layer: &mut Layer, walk: Option<Fx>) {
        let Some(state) = self.machine.state(&layer.state) else {
            return;
        };
        if let Some(at) = self.in_step(&state, walk) {
            layer.at = at;
            return;
        }
        let length = self.length(&state);
        let after = layer.at + state.speed.to_fx() / Fx::from_int(PERCENT);
        layer.at = if after < length {
            after
        } else if state.is_loop {
            Fx::from_raw(after.raw().rem_euclid(length.raw()))
        } else {
            layer.has_ended = true;
            length
        };
    }
}

impl Acting {
    fn state(&self) -> Option<&str> {
        self.layers.last().map(|layer| layer.state.as_str())
    }

    fn goes(&mut self, now: Location) {
        if let Some(before) = self.was_at.replace(now) {
            let step = distance(before, now);
            if step > Fx::from_int(FARTHEST_STEP_CM) {
                self.walked.clear();
            } else {
                self.walked.push_back(step);
            }
            if self.walked.len() > TICKS_OF_A_SPEED {
                self.walked.pop_front();
            }
        }
    }

    fn speed(&self) -> Fx {
        let count = self.walked.len().max(1) as i32;
        let walked = self.walked.iter().fold(Fx::ZERO, |all, step| all + *step);
        walked * Fx::from_int(TICKS_PER_SECOND as i32) / Fx::from_int(count)
    }

    fn turn(
        &mut self,
        plan: &MachinePlan,
        from: Option<&str>,
        known: &Known,
    ) -> Option<(String, Fx)> {
        let turn = plan.machine.turn(from, known);
        self.mistakes.extend(turn.mistake);
        let to = turn.to.filter(|to| Some(to.as_str()) != from)?;
        self.passed.extend(turn.passed);
        let blend = match ticks(turn.blend) {
            0 => Fx::ONE,
            ticks => Fx::from_ratio(1, ticks.into()),
        };
        Some((to, blend))
    }

    fn settle(&mut self, plan: &MachinePlan, known: &Known, walk: Option<Fx>) {
        self.layers.clear();
        let mut from: Option<String> = None;
        for _ in 0..=plan.machine.states().count() {
            let Some((to, _)) = self.turn(plan, from.as_deref(), known) else {
                break;
            };
            self.layers = vec![plan.layer(&to, Fx::ONE, walk)];
            from = Some(to);
        }
    }

    fn begin(&mut self, layer: Layer, blend: Fx) {
        self.blend = blend;
        if blend == Fx::ONE {
            self.layers.clear();
        }
        self.layers.push(layer);
        let too_many = self.layers.len().saturating_sub(MOST_LAYERS);
        self.layers.drain(..too_many);
    }

    fn fade(&mut self) {
        let Some((newest, older)) = self.layers.split_last_mut() else {
            return;
        };
        let left = Fx::ONE - newest.share;
        newest.share += self.blend;
        if newest.share + self.blend / Fx::from_int(2) >= Fx::ONE {
            newest.share = Fx::ONE;
            let gone = older.len();
            self.layers.drain(..gone);
            return;
        }
        let kept = (Fx::ONE - newest.share) / left;
        for layer in older {
            layer.share *= kept;
        }
    }

    fn poses(&self, plan: &MachinePlan) -> Vec<Posed> {
        let poses = self.layers.iter().filter_map(|layer| {
            Some(Posed {
                animation: plan.machine.state(&layer.state)?.animation.to_string(),
                ticks: layer.at,
                share: layer.share,
            })
        });
        poses.collect()
    }

    fn step(&mut self, plan: &MachinePlan, objects: &Objects, world: &World, row: &Row) {
        let had_a_place = self.was_at.is_some();
        self.goes(place(world, row));
        let walk = share_of_a_walk(world, row);
        let is_there = self
            .state()
            .is_some_and(|id| plan.machine.state(id).is_some());
        self.is_settled &= is_there;
        if self.is_settled {
            for layer in &mut self.layers {
                plan.advance(layer, walk);
            }
            self.fade();
        }
        let known = Known {
            objects,
            world,
            row,
            speed: self.speed(),
            has_ended: self.layers.last().is_some_and(|layer| layer.has_ended),
        };
        if !self.is_settled {
            self.settle(plan, &known, walk);
            self.is_settled = had_a_place && !self.layers.is_empty();
            return;
        }
        let from = self.state().map(str::to_string);
        if let Some((to, blend)) = self.turn(plan, from.as_deref(), &known) {
            let share = if blend == Fx::ONE { Fx::ONE } else { Fx::ZERO };
            self.begin(plan.layer(&to, share, walk), blend);
        }
    }
}

fn place(world: &World, row: &Row) -> Location {
    let creature = row.entity.and_then(|it| world.get::<CreatureState>(it));
    creature.map_or(row.at, |creature| creature.at)
}

fn share_of_a_walk(world: &World, row: &Row) -> Option<Fx> {
    let creature = row.entity.and_then(|it| world.get::<CreatureState>(it));
    creature.map(creature::share_of_a_walk)
}

pub(crate) fn file_of_its_model(row: &Row) -> String {
    match row.body {
        Body::Creature(_) => row.text("model"),
        Body::Animated(_) => row.text("mesh"),
        _ => String::new(),
    }
}

pub(crate) fn step(objects: &mut Objects, world: &World) {
    let plan = objects.plan();
    let mut all = std::mem::take(objects.acting_mut());
    for row in &plan.rows {
        let Some(machine) = row.machine.as_deref() else {
            continue;
        };
        if !objects.is_here(world, row) {
            continue;
        }
        let acting = all.entry(row.id.clone()).or_default();
        acting.step(machine, objects, world, row);
        let name = machine.machine.name();
        for id in std::mem::take(&mut acting.passed) {
            objects.box_ran(name, &id);
        }
        if let Some(id) = acting.state() {
            objects.box_ran(name, id);
        }
        let missing = machine.missing.iter();
        let missing = missing.map(|animation| format!("its model has no animation {animation:?}"));
        let mistakes = std::mem::take(&mut acting.mistakes).into_iter();
        for mistake in mistakes.chain(missing) {
            if !acting.told.contains(&mistake) {
                objects.mistake(row, &format!("state machine {name:?}, {mistake}"));
                acting.told.insert(mistake);
            }
        }
    }
    *objects.acting_mut() = all;
}

pub(crate) fn in_its_state(objects: &Objects, world: &World, thing: Drawn) -> Drawn {
    let plan = objects.plan();
    let row = plan.row(&thing.id);
    let Some((row, machine)) = row.and_then(|row| Some((row, row.machine.as_deref()?))) else {
        return thing;
    };
    let now = objects.acting(&row.id).filter(|it| it.state().is_some());
    let poses = match now {
        Some(acting) => acting.poses(machine),
        None => {
            let known = Known {
                objects,
                world,
                row,
                speed: Fx::ZERO,
                has_ended: false,
            };
            let mut first = Acting::default();
            first.settle(machine, &known, share_of_a_walk(world, row));
            first.poses(machine)
        }
    };
    if poses.is_empty() {
        return thing;
    }
    Drawn { poses, ..thing }
}
