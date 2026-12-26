use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Entity, Seats, World};
use tickora_core::hash::StateHasher;
use tickora_core::save::{Parts, SaveError};
use tickora_physics::PhysicsWorld;

use crate::stages::Objects;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Away {
    level: String,
    print: u64,
    parts: Parts,
    seats: Seats,
}

fn print_of(world: &World, physics: &PhysicsWorld, objects: &Objects, seats: &Seats) -> u64 {
    let mut hasher = StateHasher::new();
    world.hash_into(&mut hasher);
    physics.hash_into(&mut hasher);
    objects.hash_into(&mut hasher);
    seats.hash_into(&mut hasher);
    hasher.finish()
}

impl Away {
    pub fn put_away(
        level: &str,
        player: Entity,
        world: &mut World,
        physics: &PhysicsWorld,
        objects: &Objects,
    ) -> Result<(Away, Parts), SaveError> {
        if objects.has_ended() {
            return Err(SaveError::misfit(level, "the game has ended here"));
        }
        if objects.is_reading() {
            return Err(SaveError::misfit(level, "a note is still open"));
        }
        let (carried, seats) = world.lift(player)?;
        let mut parts = Parts::default();
        world.save(&mut parts)?;
        physics.save(&mut parts)?;
        objects.save(&mut parts)?;
        let away = Away {
            level: level.to_string(),
            print: print_of(world, physics, objects, &seats),
            parts,
            seats,
        };
        Ok((away, carried))
    }

    pub fn take_out(
        &self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        objects: &mut Objects,
    ) -> Result<(), SaveError> {
        let mut parts = self.parts.clone();
        world.load(&mut parts)?;
        physics.load(&mut parts)?;
        objects.load(&mut parts, world)?;
        parts.finish()?;
        let print = print_of(world, physics, objects, &self.seats);
        if print == self.print {
            Ok(())
        } else {
            Err(SaveError::misfit(
                &self.level,
                format!(
                    "it was put away with the print {:016x} and came back with {print:016x}",
                    self.print
                ),
            ))
        }
    }

    pub fn level(&self) -> &str {
        &self.level
    }

    pub fn print(&self) -> u64 {
        self.print
    }

    pub fn seats(&self) -> &Seats {
        &self.seats
    }

    pub fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_len_prefixed(self.level.as_bytes());
        hasher.write_u64(self.print);
    }
}

pub fn put_in_for_the_first_time(
    player: Entity,
    carried: Parts,
    world: &mut World,
) -> Result<(), SaveError> {
    let (_, seats) = world.lift(player)?;
    world.put_in(player, carried, &seats)
}
