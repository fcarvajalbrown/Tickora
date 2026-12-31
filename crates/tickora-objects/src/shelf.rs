use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::save::{Parts, SaveError};
use tickora_physics::PhysicsWorld;

use crate::away::{Away, put_in_for_the_first_time};
use crate::coming::Coming;
use crate::crossing::{Arrival, Crossing};
use crate::events::hash_text;
use crate::following::{Beings, Follower};
use crate::progress::{LevelProgress, Progress};
use crate::stages::Objects;

pub const MOST_CROSSINGS_KEPT: usize = 1_000;
const LEVELS: &str = "levels";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crossed {
    pub tick: u64,
    pub level: String,
    pub is_return: bool,
    pub print: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Kept {
    here: String,
    away: BTreeMap<String, Away>,
    arrived_at: String,
    beings: Beings,
}

#[derive(Clone, Debug, Default)]
pub struct Shelf {
    kept: Kept,
    crossed: VecDeque<Crossed>,
    left: BTreeMap<String, LevelProgress>,
}

pub struct OpenLevel<'a> {
    pub world: &'a mut World,
    pub physics: &'a mut PhysicsWorld,
    pub objects: &'a mut Objects,
}

impl Shelf {
    pub fn is_empty(&self) -> bool {
        self.kept.away.is_empty()
    }

    pub fn here(&self) -> Option<&str> {
        (!self.is_empty()).then_some(self.kept.here.as_str())
    }

    pub fn away(&self) -> impl Iterator<Item = &Away> {
        self.kept.away.values()
    }

    pub fn has_been_in(&self, level: &str) -> bool {
        self.kept.away.contains_key(level)
    }

    pub fn crossed(&self) -> impl Iterator<Item = &Crossed> {
        self.crossed.iter()
    }

    fn remember(&mut self, crossed: Crossed) {
        if self.crossed.len() == MOST_CROSSINGS_KEPT {
            self.crossed.pop_front();
        }
        self.crossed.push_back(crossed);
    }

    pub fn left(&self) -> &BTreeMap<String, LevelProgress> {
        &self.left
    }

    pub fn knows_what_was_left(&mut self, level: &str, progress: LevelProgress) {
        self.left.insert(level.to_string(), progress);
    }

    pub fn arrived_at(&self) -> &str {
        &self.kept.arrived_at
    }

    pub fn goes_on(&mut self, progress: &Progress, level: &str, objects: &mut Objects) {
        self.crossed.clear();
        if self.is_empty() {
            return;
        }
        self.kept.here = level.to_string();
        self.kept.arrived_at = progress.arrived_at().to_string();
        self.kept.beings = Beings::at_rest_in(progress.where_each_being_is());
        self.tell_who_is_here(objects);
    }

    pub fn beings(&self) -> &Beings {
        &self.kept.beings
    }

    pub fn who_follows(
        &mut self,
        crossing: &Crossing,
        level: &str,
        feet: Location,
        open: &mut OpenLevel,
        bodies_there: &BTreeSet<String>,
    ) -> BTreeSet<String> {
        let (world, objects) = (&mut *open.world, &mut *open.objects);
        self.kept.beings.enter(level, &objects.bodies());
        let late: Vec<Follower> = self.kept.beings.on_the_way().to_vec();
        let mut met = BTreeSet::new();
        let mut still_to_walk = BTreeMap::new();
        let arrival = objects.arrival(&self.kept.arrived_at);
        for Follower {
            name, ticks_left, ..
        } in late
        {
            if self.kept.beings.whereabouts(&name) == Some(crossing.into.as_str()) {
                self.kept.beings.turns_back(&name);
                met.insert(name);
            } else if let Some(arrival) = &arrival {
                self.kept.beings.comes_in_at_once(&name);
                objects.comes_in(world, &name, arrival);
                still_to_walk.insert(name, ticks_left);
            }
        }
        objects.know_who_is_here(&self.kept.beings, level);
        if crossing.is_followed {
            for Coming {
                name,
                mode,
                mut way,
            } in objects.who_comes_after(world, feet)
            {
                way.ticks_at_doors += still_to_walk.get(&name).copied().unwrap_or(0);
                if bodies_there.contains(&name) {
                    let into = &crossing.into;
                    self.kept.beings.follows(&name, into, mode, &way);
                }
            }
        }
        met
    }

    pub fn arrive(
        &mut self,
        crossing: &Crossing,
        feet: Location,
        open: &mut OpenLevel,
        met: &BTreeSet<String>,
    ) {
        self.kept.arrived_at.clone_from(&crossing.arrives_at);
        let bodies = open.objects.bodies();
        self.kept.beings.enter(&crossing.into, &bodies);
        self.tell_who_is_here(open.objects);
        open.objects.nobody_behind_the_door(open.world, feet, met);
    }

    pub fn tell_who_is_here(&self, objects: &mut Objects) {
        objects.know_who_is_here(&self.kept.beings, &self.kept.here);
    }

    pub fn tick(&mut self, world: &mut World, objects: &mut Objects, start: &Arrival) {
        if self.is_empty() || objects.stands_still() {
            return;
        }
        let arrival = objects.arrival(&self.kept.arrived_at);
        let arrival = arrival.as_ref().unwrap_or(start);
        let on_the_way = self.kept.beings.on_the_way().iter();
        let before: Vec<Fx> = on_the_way.map(Follower::cm_left).collect();
        let there = self.kept.beings.tick();
        for (follower, before) in self.kept.beings.on_the_way().iter().zip(before) {
            let at = follower.heard_at(arrival.at, arrival.yaw);
            objects.hear_it_come(&follower.name, before, follower.cm_left(), at);
            if follower.opens_the_door() {
                objects.door_opens_for_it(arrival);
            }
        }
        for follower in there {
            objects.comes_in(world, &follower.name, arrival);
        }
        self.tell_who_is_here(objects);
    }

    pub fn put_away(
        &mut self,
        tick: u64,
        level: &str,
        player: Entity,
        room: OpenLevel,
    ) -> Result<Parts, SaveError> {
        let left = room.objects.progress(room.world);
        let (away, carried) =
            Away::put_away(level, player, room.world, room.physics, room.objects)?;
        self.remember(Crossed {
            tick,
            level: level.to_string(),
            is_return: false,
            print: away.print(),
        });
        self.kept.away.insert(level.to_string(), away);
        self.knows_what_was_left(level, left);
        Ok(carried)
    }

    pub fn take_out(
        &mut self,
        tick: u64,
        level: &str,
        player: Entity,
        carried: Parts,
        room: OpenLevel,
    ) -> Result<bool, SaveError> {
        self.kept.here = level.to_string();
        let Some(away) = self.kept.away.remove(level) else {
            put_in_for_the_first_time(player, carried, room.world)?;
            return Ok(false);
        };
        self.left.remove(level);
        away.take_out(room.world, room.physics, room.objects)?;
        room.world.put_in(player, carried, away.seats())?;
        self.remember(Crossed {
            tick,
            level: level.to_string(),
            is_return: true,
            print: away.print(),
        });
        Ok(true)
    }

    pub fn hash_into(&self, hasher: &mut StateHasher) {
        if self.is_empty() {
            return;
        }
        hash_text(hasher, LEVELS);
        hash_text(hasher, &self.kept.here);
        hasher.write_u64(self.kept.away.len() as u64);
        for away in self.away() {
            away.hash_into(hasher);
        }
        if !self.kept.beings.is_empty() {
            hash_text(hasher, &self.kept.arrived_at);
            self.kept.beings.hash_into(hasher);
        }
    }

    pub fn save(&self, parts: &mut Parts) -> Result<(), SaveError> {
        if self.is_empty() {
            return Ok(());
        }
        parts.put_packed(LEVELS, &self.kept)
    }

    pub fn load(parts: &mut Parts) -> Result<Shelf, SaveError> {
        let kept = parts.take_if_there::<Kept>(LEVELS)?.unwrap_or_default();
        let is_named = |(level, away): (&String, &Away)| level == away.level();
        if !kept.away.iter().all(is_named) || kept.away.contains_key(&kept.here) {
            return Err(SaveError::misfit(LEVELS, "its levels do not agree"));
        }
        Ok(Shelf {
            kept,
            crossed: VecDeque::new(),
            left: BTreeMap::new(),
        })
    }
}
