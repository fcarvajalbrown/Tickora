use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use super::{Mine, place, put};
use crate::component::{Belt, Breach, CoalPile, FuelCan, Pickaxe, Prop};
use crate::grid::{COAL_PILE, Grid, LOOSE_PROP, PICKAXE, STORE, Tile, WEAK_WALL};
use crate::power::{self, Action, BREACH_TUNING, CAN_FUEL, Item};
use crate::sounds;

pub const STRIKE_LOUDNESS: Fx = Fx::from_raw(11 << 29);
pub const WALL_LOUDNESS: Fx = Fx::from_raw(7 << 30);
const STORE_CANS_CM: [(i32, i32); 2] = [(-60, -55), (-70, 45)];

pub(super) fn lay_out(world: &mut World, grid: &Grid) -> Vec<Entity> {
    for tile in grid.marked(STORE) {
        for (x, y) in STORE_CANS_CM {
            let mut at = grid.centre(tile);
            at.x += Fx::from_int(x);
            at.y += Fx::from_int(y);
            let can = place(world, at);
            put(world, can, FuelCan { ticks: CAN_FUEL });
        }
    }
    for tile in grid.marked(PICKAXE) {
        let pickaxe = place(world, grid.centre(tile));
        put(world, pickaxe, Pickaxe);
    }
    for tile in grid.marked(LOOSE_PROP) {
        let prop = place(world, grid.centre(tile));
        put(world, prop, Prop);
    }
    for tile in grid.marked(COAL_PILE) {
        let pile = place(world, grid.centre(tile));
        put(world, pile, CoalPile);
    }
    grid.marked(WEAK_WALL)
        .into_iter()
        .map(|tile| {
            let wall = place(world, grid.centre(tile));
            put(world, wall, Breach::whole(tile));
            wall
        })
        .collect()
}

impl Mine {
    pub fn belt(&self) -> &Belt {
        self.get(self.player)
    }

    pub fn has_pickaxe(&self) -> bool {
        !self.belt().pickaxe.is_empty()
    }

    pub fn with_belt(mut self, belt: Belt) -> Self {
        *self.edit(self.player) = belt;
        self
    }

    pub fn walls(&self) -> impl Iterator<Item = &Breach> + '_ {
        self.walls.iter().map(|wall| self.get::<Breach>(*wall))
    }

    pub fn swing(&self) -> Option<&Breach> {
        self.walls().find(|wall| wall.swing > 0)
    }

    pub fn at_a_weak_wall(&self) -> Option<Tile> {
        match self.action() {
            Some(Action::Dig(wall)) => Some(wall),
            _ => None,
        }
    }

    pub fn with_broken_wall(mut self, tile: Tile) -> Self {
        for wall in self.walls.clone() {
            if self.get::<Breach>(wall).tile == tile {
                self.edit::<Breach>(wall).broken = true;
                self.grid
                    .set_cell(tile, BREACH_TUNING.broken_cell)
                    .expect("the legend has a broken wall");
            }
        }
        self.refresh_hunting_ground();
        self.lamplight = power::lit_tiles(&self.grid);
        self
    }

    pub(super) fn items(&self) -> Vec<(Entity, Item, Location)> {
        let cans = self.world.query2::<FuelCan, Location>();
        let pickaxes = self.world.query2::<Pickaxe, Location>();
        let props = self.world.query2::<Prop, Location>();
        let piles = self.world.query2::<CoalPile, Location>();
        cans.into_iter()
            .map(|(entity, _, at)| (entity, Item::Can, *at))
            .chain(
                pickaxes
                    .into_iter()
                    .map(|(entity, _, at)| (entity, Item::Pickaxe, *at)),
            )
            .chain(
                props
                    .into_iter()
                    .filter(|_| self.belt().prop.is_empty())
                    .map(|(entity, _, at)| (entity, Item::Prop, *at)),
            )
            .chain(
                piles
                    .into_iter()
                    .filter(|_| self.belt().lumps.has_room(super::LUMP_LIMIT))
                    .map(|(entity, _, at)| (entity, Item::Coal, *at)),
            )
            .collect()
    }

    pub(super) fn take_the_pickaxe(&mut self, pickaxe: Entity) {
        self.world.despawn(pickaxe);
        self.edit::<Belt>(self.player).pickaxe.take(1, 1);
        let here = self.location(self.player);
        self.play(sounds::CAN_PICKUP, here);
        self.make_noise(here, super::PICKUP_LOUDNESS);
    }

    pub(super) fn swing_the_pickaxe(&mut self) {
        let dug = self
            .at_a_weak_wall()
            .filter(|_| self.works_with_both_hands());
        for wall in self.walls.clone() {
            let mut breach: Breach = *self.get(wall);
            let report = breach
                .step(&BREACH_TUNING, dug == Some(breach.tile), &mut self.grid)
                .expect("the legend has a broken wall");
            *self.edit(wall) = breach;
            if !report.struck {
                continue;
            }
            let (sound, loudness) = if report.broke {
                self.refresh_hunting_ground();
                self.lamplight = power::lit_tiles(&self.grid);
                (sounds::WALL_BREAKS, WALL_LOUDNESS)
            } else {
                (sounds::PICK_STRIKE, STRIKE_LOUDNESS)
            };
            self.play(sound, self.location(wall));
            self.make_noise(self.location(self.player), loudness);
        }
    }
}
