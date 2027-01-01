use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tickora_core::ecs::Entity;
use tickora_core::save::{Parts, SaveError};
use tickora_solver::id::BodyId;
use tickora_solver::world::{SavedWorld, WorldToSave};

use crate::hung::Hung;
use crate::material::PhysicalMaterial;
use crate::tied::Tied;
use crate::world::{Entry, LevelPiece, PhysicsWorld};

const PART: &str = "physics";
const HUNG: &str = "physics_hung";
const TIED: &str = "physics_tied";

#[derive(Serialize)]
struct ToSave<'a> {
    solver: WorldToSave<'a>,
    bodies: &'a BTreeMap<Entity, Entry>,
    materials: &'a [PhysicalMaterial],
    level_print: u64,
    level_bodies: &'a [BodyId],
    level_pieces: &'a BTreeMap<i32, LevelPiece>,
}

#[derive(Deserialize)]
struct Saved {
    solver: SavedWorld,
    bodies: BTreeMap<Entity, Entry>,
    materials: Vec<PhysicalMaterial>,
    level_print: u64,
    level_bodies: Vec<BodyId>,
    level_pieces: BTreeMap<i32, LevelPiece>,
}

impl PhysicsWorld {
    pub fn save(&self, parts: &mut Parts) -> Result<(), SaveError> {
        let solver = self.solver.to_save();
        let whole = ToSave {
            solver: solver.map_err(|reason| SaveError::misfit(PART, reason))?,
            bodies: &self.bodies,
            materials: &self.materials,
            level_print: self.level_print,
            level_bodies: &self.level_bodies,
            level_pieces: &self.level_pieces,
        };
        parts.put_packed(PART, &whole)?;
        if !self.hung.is_empty() {
            let hung: Vec<(&Entity, &Hung)> = self.hung.iter().collect();
            parts.put(HUNG, &hung)?;
        }
        if !self.tied.is_empty() {
            let tied: Vec<(&Entity, &Tied)> = self.tied.iter().collect();
            parts.put(TIED, &tied)?;
        }
        Ok(())
    }

    pub fn load(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
        let saved: Saved = parts.take(PART)?;
        let hung: Option<Vec<(Entity, Hung)>> = parts.take_if_there(HUNG)?;
        let tied: Option<Vec<(Entity, Tied)>> = parts.take_if_there(TIED)?;
        if saved.level_print != self.level_print {
            let changed = "the solid things of the level have changed since";
            return Err(SaveError::misfit(PART, changed));
        }
        self.solver
            .load(saved.solver)
            .map_err(|reason| SaveError::misfit(PART, reason))?;
        self.bodies = saved.bodies;
        self.hung = hung.unwrap_or_default().into_iter().collect();
        self.tied = tied.unwrap_or_default().into_iter().collect();
        self.materials = saved.materials;
        self.level_bodies = saved.level_bodies;
        self.level_pieces = saved.level_pieces;
        Ok(())
    }
}
