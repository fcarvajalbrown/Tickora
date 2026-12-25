use tickora_core::ecs::{Entity, World};
use tickora_core::noise::Location;

use super::{Mine, place, put};
use crate::component::{Belt, FuelCan, Prop};
use crate::grid::{Grid, LOOSE_PROP};
use crate::power::Item;

pub(super) fn lay_out(world: &mut World, grid: &Grid) {
    for tile in grid.marked(LOOSE_PROP) {
        let prop = place(world, grid.centre(tile));
        put(world, prop, Prop);
    }
}

impl Mine {
    pub fn belt(&self) -> &Belt {
        self.get(self.player)
    }

    pub fn with_belt(mut self, belt: Belt) -> Self {
        *self.edit(self.player) = belt;
        self
    }

    pub(super) fn items(&self) -> Vec<(Entity, Item, Location)> {
        let cans = self.world.query2::<FuelCan, Location>();
        let props = self.world.query2::<Prop, Location>();
        cans.into_iter()
            .map(|(entity, _, at)| (entity, Item::Can, *at))
            .chain(
                props
                    .into_iter()
                    .filter(|_| self.belt().prop.is_empty())
                    .map(|(entity, _, at)| (entity, Item::Prop, *at)),
            )
            .collect()
    }
}
