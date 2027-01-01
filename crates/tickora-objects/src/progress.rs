use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, Entity, World};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::save::{Parts, SaveError};
use tickora_physics::PhysicsWorld;
use tickora_play::mover::distance;
use tickora_project::Meters;
use tickora_script::Thing;

use crate::breaking::Broken;
use crate::coming::NEAREST_ON_ARRIVAL_CM;
use crate::dropped::Dropped;
use crate::events::Event;
use crate::journal::{Journal, PageRead};
use crate::meter::{MeterProgress, MeterStates};
use crate::pack::{Held, MOST_PLACES, Pack};
use crate::plan::{Body, Plan, Row, Switched};
use crate::shelf::{OpenLevel, Shelf};
use crate::stages::{Ending, Objects};
use crate::table::Table;
use crate::waiting::Call;
use crate::way::Solids;
use crate::{
    animation, cart, crank, creature, door, exit, hung, item, key, lamp, lift, note, oil, rail,
    rope, saving, sound, stick, trigger, water,
};

pub const PROGRESS_VERSION: u32 = 1;
const VERSION: &str = "version";
const HERE: &str = "here";
const HIM: &str = "him";
const LEVELS: &str = "levels";
const WHEREABOUTS: &str = "whereabouts";
const ARRIVED_AT: &str = "arrived_at";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ObjectProgress {
    pub kind: String,
    #[serde(skip_serializing_if = "is_usual")]
    pub on: Option<bool>,
    #[serde(skip_serializing_if = "is_usual")]
    pub locked: Option<bool>,
    #[serde(skip_serializing_if = "is_usual")]
    pub open: Option<bool>,
    #[serde(skip_serializing_if = "is_usual")]
    pub end: Option<bool>,
    #[serde(skip_serializing_if = "is_usual")]
    pub share: Fx,
    #[serde(skip_serializing_if = "is_usual")]
    pub goal: Option<Fx>,
    #[serde(skip_serializing_if = "is_usual")]
    pub by: Option<Thing>,
    #[serde(skip_serializing_if = "is_usual")]
    pub moves: bool,
    #[serde(skip_serializing_if = "is_usual")]
    pub broken: bool,
    #[serde(skip_serializing_if = "is_usual")]
    pub struck: u32,
    #[serde(skip_serializing_if = "is_usual")]
    pub taken: u32,
    #[serde(skip_serializing_if = "is_usual")]
    pub used: u32,
    #[serde(skip_serializing_if = "is_usual")]
    pub used_up: bool,
    #[serde(skip_serializing_if = "is_usual")]
    pub read: bool,
    #[serde(skip_serializing_if = "is_usual")]
    pub gone: bool,
    #[serde(skip_serializing_if = "is_usual")]
    pub reached: bool,
    #[serde(skip_serializing_if = "is_usual")]
    pub waits: bool,
    #[serde(skip_serializing_if = "is_usual")]
    pub inside: bool,
    #[serde(skip_serializing_if = "is_usual")]
    pub looked_at: bool,
    #[serde(skip_serializing_if = "is_usual")]
    pub lit: Option<bool>,
    #[serde(skip_serializing_if = "is_usual")]
    pub playing: Option<bool>,
    #[serde(skip_serializing_if = "is_usual")]
    pub ticks: u32,
    #[serde(skip_serializing_if = "is_usual")]
    pub animation: Option<u8>,
    #[serde(skip_serializing_if = "is_usual")]
    pub asleep: Option<bool>,
    #[serde(skip_serializing_if = "is_usual")]
    pub rails: Vec<String>,
    #[serde(skip_serializing_if = "is_usual")]
    pub holds: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LevelProgress {
    pub(crate) objects: BTreeMap<String, ObjectProgress>,
    pub(crate) table: Table,
    pub(crate) used_once: BTreeSet<(String, String, String)>,
    pub(crate) events: Vec<Event>,
    pub(crate) late: Vec<Call>,
    pub(crate) timers: Vec<String>,
    pub(crate) dropped: Vec<Dropped>,
    pub(crate) broken: Vec<Broken>,
    pub(crate) struck: BTreeMap<String, u32>,
    pub(crate) ending: Option<Ending>,
    pub(crate) open_note: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Him {
    at: Location,
    yaw: i32,
    pitch: i32,
    items: Vec<Held>,
    pages: Vec<PageRead>,
    meters: BTreeMap<String, MeterProgress>,
}

#[derive(Clone, Copy, Debug)]
pub struct Who<'a> {
    pub entity: Entity,
    pub yaw: i32,
    pub pitch: i32,
    pub meters: &'a Meters,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standpoint {
    pub feet: Location,
    pub yaw: i32,
    pub pitch: i32,
}

pub struct Ground<'a> {
    pub level: &'a str,
    pub solids: &'a Solids,
    pub start: Location,
    pub facing: i32,
}

#[derive(Clone, Debug, Default)]
pub struct Progress {
    here: String,
    him: Him,
    levels: BTreeMap<String, LevelProgress>,
    whereabouts: BTreeMap<String, String>,
    arrived_at: String,
    own: Parts,
    bodies: Vec<(String, String)>,
}

fn is_usual<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

pub(crate) fn changed<T: PartialEq>(now: T, at_start: &T) -> Option<T> {
    (now != *at_start).then_some(now)
}

pub(crate) fn share_of(part: Fx, whole: Fx) -> Fx {
    if whole == Fx::ZERO {
        Fx::ZERO
    } else {
        (part / whole).clamp(Fx::ZERO, Fx::ONE)
    }
}

fn far(from: Location, to: Location) -> Fx {
    distance(from, to) + (to.z - from.z).abs()
}

fn own_part<T: Component>() -> String {
    format!("own {}", T::NAME)
}

fn or_usual<T: Default>(read: Result<Option<T>, SaveError>, told: &mut Vec<String>) -> T {
    let read = read.unwrap_or_else(|error| {
        told.push(error.to_string());
        None
    });
    read.unwrap_or_default()
}

fn done_with(plan: &Plan, world: &World, row: &Row) -> Option<ObjectProgress> {
    let on = world.get::<Switched>(row.entity?)?.on;
    let mut done = ObjectProgress {
        on: changed(on, &row.flag("enabled")),
        ..ObjectProgress::default()
    };
    match &row.body {
        Body::Trigger(_) => trigger::keep(world, row, &mut done),
        Body::Exit(_) => exit::keep(world, row, &mut done),
        Body::Door(plan) => door::keep(world, row, plan, &mut done),
        Body::Key(_) => key::keep(world, row, &mut done),
        Body::Lamp(plan) => lamp::keep(world, row, plan, &mut done),
        Body::Sound(_) => sound::keep(world, row, &mut done),
        Body::Animated(plan) => animation::keep(world, row, plan, &mut done),
        Body::Note(_) => note::keep(world, row, &mut done),
        Body::Oil(_) => oil::keep(world, row, &mut done),
        Body::Item(plan) => item::keep(world, row, plan, &mut done),
        Body::Creature(plan) => creature::keep(world, row, plan, &mut done),
        Body::SavePlace(_) => saving::keep_a_place(world, row, &mut done),
        Body::Checkpoint(_) => saving::keep_a_checkpoint(world, row, &mut done),
        Body::Hung(plan) => hung::keep(world, row, plan, &mut done),
        Body::Crank(plan) => crank::keep(world, row, plan, &mut done),
        Body::Lift(plan) => lift::keep(world, row, plan, &mut done),
        Body::Water(plan) => water::keep(world, row, plan, &mut done),
        Body::Rope(plan) => rope::keep(world, row, plan, &mut done),
        Body::Rail => rail::keep(world, row, &mut done),
        Body::Cart(cart) => cart::keep(plan, world, row, cart, &mut done),
        Body::Stick(_) => stick::keep(world, row, &mut done),
        Body::Loose(_)
        | Body::Climb(_)
        | Body::Spot(_)
        | Body::Zoom(_)
        | Body::NoGo(_)
        | Body::Node(_)
        | Body::Particles
        | Body::Other => {}
    }
    (done != ObjectProgress::default()).then(|| ObjectProgress {
        kind: row.kind.base().to_string(),
        ..done
    })
}

fn lay_one(world: &mut World, physics: &mut PhysicsWorld, row: &Row, done: &ObjectProgress) {
    let switched = row.entity.and_then(|it| world.get_mut::<Switched>(it));
    if let (Some(switched), Some(on)) = (switched, done.on) {
        switched.on = on;
    }
    match &row.body {
        Body::Trigger(plan) => trigger::lay(world, row, plan, done),
        Body::Exit(_) => exit::lay(world, row, done),
        Body::Door(plan) => door::lay(world, physics, row, plan, done),
        Body::Key(_) => key::lay(world, row, done),
        Body::Lamp(plan) => lamp::lay(world, row, plan, done),
        Body::Sound(plan) => sound::lay(world, row, plan, done),
        Body::Animated(plan) => animation::lay(world, row, plan, done),
        Body::Note(_) => note::lay(world, row, done),
        Body::Oil(_) => oil::lay(world, row, done),
        Body::Item(_) => item::lay(world, row, done),
        Body::Creature(_) => creature::lay(world, row, done),
        Body::SavePlace(_) => saving::lay_a_place(world, row, done),
        Body::Checkpoint(_) => saving::lay_a_checkpoint(world, row, done),
        Body::Hung(plan) => hung::lay(world, physics, row, plan, done),
        Body::Crank(plan) => crank::lay(world, row, plan, done),
        Body::Lift(plan) => lift::lay(world, physics, row, plan, done),
        Body::Water(plan) => water::lay(world, row, plan, done),
        Body::Rope(plan) => rope::lay(world, row, plan, done),
        Body::Rail => rail::lay(world, row, done),
        Body::Stick(_) => stick::lay(world, row, done),
        Body::Cart(_) => {}
        Body::Loose(_)
        | Body::Climb(_)
        | Body::Spot(_)
        | Body::Zoom(_)
        | Body::NoGo(_)
        | Body::Node(_)
        | Body::Particles
        | Body::Other => {}
    }
}

impl Objects {
    pub fn progress(&self, world: &World) -> LevelProgress {
        let plan = self.plan();
        let rows = plan.rows.iter();
        let objects = rows.filter_map(|row| Some((row.id.clone(), done_with(&plan, world, row)?)));
        let mut progress = LevelProgress {
            objects: objects.collect(),
            ..LevelProgress::default()
        };
        self.keep_the_story(&mut progress);
        progress
    }

    fn lay(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        done: &LevelProgress,
        told: &mut Vec<String>,
    ) {
        let plan = self.plan();
        let mut laid = BTreeSet::new();
        for row in plan.rows.iter().filter(|row| row.entity.is_some()) {
            let done = done.objects.get(&row.id);
            if let Some(done) = done.filter(|done| done.kind == row.kind.base()) {
                lay_one(world, physics, row, done);
                laid.insert(row.id.as_str());
            }
        }
        for row in &plan.rows {
            match &row.body {
                Body::Door(door) => door::follow_the_wheel(world, &plan, row, door, &laid),
                Body::Lift(lift) => {
                    lift::follow_the_wheel(world, physics, &plan, row, lift, &laid);
                }
                Body::Cart(cart) if laid.contains(row.id.as_str()) => {
                    let done = &done.objects[&row.id];
                    cart::lay(&plan, (&mut *world, &mut *physics), row, cart, done);
                }
                _ => {}
            }
        }
        if let Err(error) = self.place_solids(world, physics) {
            told.push(format!("{}: {error}", self.file()));
        }
    }

    fn tell_what_is_left_out(&self, done: &LevelProgress, told: &mut Vec<String>) {
        let (plan, file) = (self.plan(), self.file());
        for (id, done) in &done.objects {
            match plan.row(id).filter(|row| row.entity.is_some()) {
                None => told.push(format!("{file}: {id} is gone, so it is left out")),
                Some(row) if row.kind.base() != done.kind => {
                    let (was, is) = (&done.kind, row.kind.base());
                    told.push(format!("{file}: {id} was a {was} and is a {is} now"));
                }
                Some(_) => {}
            }
        }
        for broken in done.broken.iter().filter(|it| !it.fits(&plan)) {
            let id = broken.id();
            told.push(format!(
                "{file}: {id} was broken and does not break any more"
            ));
        }
        if !done.timers.is_empty() {
            let timers = done.timers.join(", ");
            told.push(format!("{file}: these waiting calls are gone: {timers}"));
        }
    }

    fn places_he_knows(&self, world: &World, from: Location) -> Vec<Location> {
        let plan = self.plan();
        let known = plan.rows.iter();
        let known = known.filter(|row| saving::was_reached(world, row));
        let mut known: Vec<Location> = known.map(|row| row.at).collect();
        known.sort_by_key(|at| far(*at, from));
        known
    }

    fn is_away_from_creatures(&self, world: &World, feet: Location) -> bool {
        let near = Fx::from_int(NEAREST_ON_ARRIVAL_CM);
        let mut creatures = self.creatures(world);
        !creatures.any(|it| it.is_awake && far(it.at, feet) < near)
    }
}

impl Progress {
    pub fn of(
        shelf: &Shelf,
        level: &str,
        (world, objects): (&World, &Objects),
        who: &Who,
    ) -> Progress {
        let mut levels = shelf.left().clone();
        levels.insert(level.to_string(), objects.progress(world));
        let entity = who.entity;
        let pack = world.get::<Pack>(entity);
        let journal = world.get::<Journal>(entity);
        let meters = world.get::<MeterStates>(entity);
        Progress {
            here: level.to_string(),
            him: Him {
                at: world.get(entity).copied().unwrap_or_default(),
                yaw: who.yaw,
                pitch: who.pitch,
                items: pack.map_or(Vec::new(), |pack| pack.rows().to_vec()),
                pages: journal.map_or(Vec::new(), |journal| journal.pages().to_vec()),
                meters: meters.map_or(BTreeMap::new(), |it| it.progress(who.meters)),
            },
            levels,
            whereabouts: shelf.beings().all_whereabouts().clone(),
            arrived_at: shelf.arrived_at().to_string(),
            own: Parts::default(),
            bodies: Vec::new(),
        }
    }

    pub fn keep<T: Component>(mut self, world: &World, entity: Entity) -> Result<Self, SaveError> {
        if let Some(value) = world.get::<T>(entity) {
            self.own.put(&own_part::<T>(), value)?;
        }
        Ok(self)
    }

    pub fn into_parts(self) -> Result<Parts, SaveError> {
        let mut parts = self.own;
        parts.put(VERSION, &PROGRESS_VERSION)?;
        parts.put(HERE, &self.here)?;
        parts.put(HIM, &self.him)?;
        parts.put(LEVELS, &self.levels)?;
        parts.put(WHEREABOUTS, &self.whereabouts)?;
        parts.put(ARRIVED_AT, &self.arrived_at)?;
        Ok(parts)
    }

    pub fn read(mut parts: Parts, told: &mut Vec<String>) -> Result<Progress, SaveError> {
        let version: u32 = parts.take(VERSION)?;
        if version > PROGRESS_VERSION {
            return Err(SaveError::Other(format!(
                "its progress was kept by a newer version (progress {version}, this one reads {PROGRESS_VERSION})"
            )));
        }
        Ok(Progress {
            here: parts.take(HERE)?,
            him: parts.take(HIM)?,
            levels: parts.take(LEVELS)?,
            whereabouts: or_usual(parts.take_if_there(WHEREABOUTS), told),
            arrived_at: or_usual(parts.take_if_there(ARRIVED_AT), told),
            own: parts,
            bodies: Vec::new(),
        })
    }

    pub fn here(&self) -> &str {
        &self.here
    }

    pub fn levels(&self) -> Vec<String> {
        self.levels.keys().cloned().collect()
    }

    pub fn lay_over(&mut self, open: &mut OpenLevel, ground: &Ground, told: &mut Vec<String>) {
        let level = ground.level;
        for name in open.objects.bodies() {
            self.bodies.push((name, level.to_string()));
        }
        let Some(done) = self.levels.get(level) else {
            return;
        };
        open.objects.tell_what_is_left_out(done, told);
        open.objects.lay(open.world, open.physics, done, told);
        open.objects.tell_the_story_on(done, level == self.here);
        open.objects.take_away_the_broken(open.world, open.physics);
        for one in &done.dropped {
            if open.objects.known_item(&one.item).is_err() {
                told.push(format!("{level}: the item {} is gone", one.item));
                continue;
            }
            let at = ground.solids.floor_at(open.physics, one.at);
            open.objects.dropped_mut().push(Dropped {
                at: at.unwrap_or(ground.start),
                ..one.clone()
            });
        }
    }

    pub(crate) fn where_each_being_is(&self) -> BTreeMap<String, String> {
        let is_there = |(name, level): &&(String, String)| {
            let known = self.whereabouts.get(name);
            known.is_some_and(|known| known == level)
        };
        let known = self.bodies.iter().filter(is_there).cloned();
        let mut all: BTreeMap<String, String> = known.collect();
        for (name, level) in &self.bodies {
            all.entry(name.clone()).or_insert_with(|| level.clone());
        }
        all
    }

    pub(crate) fn arrived_at(&self) -> &str {
        &self.arrived_at
    }

    pub fn give_back<T: Component>(
        &mut self,
        world: &mut World,
        entity: Entity,
        told: &mut Vec<String>,
    ) {
        match self.own.take_if_there::<T>(&own_part::<T>()) {
            Ok(None) => {}
            Ok(Some(value)) => {
                if let Err(error) = world.insert(entity, value) {
                    told.push(error.to_string());
                }
            }
            Err(error) => told.push(error.to_string()),
        }
    }

    pub fn give_back_what_he_has(
        &self,
        (world, objects): (&mut World, &Objects),
        who: &Who,
        is_a_page: impl Fn(&PageRead) -> bool,
        told: &mut Vec<String>,
    ) {
        let items = objects.items();
        for Held { item, count } in &self.him.items {
            let pack = world.get_mut::<Pack>(who.entity);
            let given = pack.map_or(0, |pack| pack.take(&items, item, *count, MOST_PLACES));
            if given < *count {
                let lost = count - given;
                told.push(format!("{lost} {item} cannot be carried any more"));
            }
        }
        if let Some(journal) = world.get_mut::<Journal>(who.entity) {
            for page in &self.him.pages {
                if is_a_page(page) {
                    journal.keep(&page.level, &page.note);
                } else {
                    told.push(format!("{}: the page {} is gone", page.level, page.note));
                }
            }
        }
        if let Some(states) = world.get_mut::<MeterStates>(who.entity) {
            states.lay(who.meters, &self.him.meters, told);
        }
    }

    pub fn goes_on_at(&self, open: &OpenLevel, ground: &Ground) -> Standpoint {
        let start = Standpoint {
            feet: ground.start,
            yaw: ground.facing,
            pitch: 0,
        };
        if ground.level != self.here {
            return start;
        }
        let Him { at, yaw, pitch, .. } = self.him;
        let mut wanted = vec![at];
        wanted.extend(open.objects.places_he_knows(open.world, at));
        let arrival = open.objects.arrival(&self.arrived_at);
        wanted.extend(arrival.map(|arrival| arrival.at));
        wanted.push(ground.start);
        let places = wanted.into_iter();
        let places = places.filter_map(|at| ground.solids.safe_to_stand(open.physics, at));
        let places: Vec<Location> = places.collect();
        let is_safe = |at: &&Location| open.objects.is_away_from_creatures(open.world, **at);
        let feet = places.iter().find(is_safe).or(places.first());
        feet.map_or(start, |feet| Standpoint {
            feet: *feet,
            yaw,
            pitch,
        })
    }
}
