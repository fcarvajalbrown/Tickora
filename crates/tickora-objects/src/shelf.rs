use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Entity, World};
use tickora_core::hash::StateHasher;
use tickora_core::save::{Parts, SaveError};
use tickora_physics::PhysicsWorld;

use crate::away::{Away, put_in_for_the_first_time};
use crate::events::hash_text;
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
}

#[derive(Clone, Debug, Default)]
pub struct Shelf {
    kept: Kept,
    crossed: VecDeque<Crossed>,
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

    pub fn put_away(
        &mut self,
        tick: u64,
        level: &str,
        player: Entity,
        room: OpenLevel,
    ) -> Result<Parts, SaveError> {
        let (away, carried) =
            Away::put_away(level, player, room.world, room.physics, room.objects)?;
        self.remember(Crossed {
            tick,
            level: level.to_string(),
            is_return: false,
            print: away.print(),
        });
        self.kept.away.insert(level.to_string(), away);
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
        })
    }
}
