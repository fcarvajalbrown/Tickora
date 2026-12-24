use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use super::{Mine, place, put};
use crate::component::{Belt, Collapse, Player, Prop};
use crate::grid::{Tile, WEAK_ROOF};
use crate::power::Action;
use crate::sounds;

pub const KNOCK_WARNING_TICKS: u32 = 60;
pub const PROP_LOUDNESS: Fx = Fx::from_raw(19 << 28);
const PROP_LIMIT: u32 = 1;

impl Mine {
    pub fn has_prop(&self) -> bool {
        !self.belt().prop.is_empty()
    }

    pub fn propped_roof_in_reach(&self) -> Option<Tile> {
        match self.action() {
            Some(Action::KnockOut(roof)) => Some(roof),
            _ => None,
        }
    }

    pub fn with_propped_roof(mut self, tile: Tile) -> Self {
        if let Some(roof) = self.weak_roof_at(tile) {
            self.edit::<Collapse>(roof).prop();
        }
        self
    }

    pub(super) fn weak_roofs(&self) -> Vec<Collapse> {
        self.roofs()
            .filter(|roof| self.grid.has_mark(roof.tile, WEAK_ROOF))
            .copied()
            .collect()
    }

    fn weak_roof_at(&self, tile: Tile) -> Option<Entity> {
        self.roofs
            .iter()
            .copied()
            .find(|roof| self.get::<Collapse>(*roof).tile == tile)
    }

    pub(super) fn saving_the_roof(&self) -> Option<&'static str> {
        self.action()
            .filter(|action| matches!(action, Action::SetProp(_)))
            .map(Action::prompt)
    }

    pub(super) fn take_the_prop(&mut self, prop: Entity) {
        self.world.despawn(prop);
        self.edit::<Belt>(self.player).prop.take(1, PROP_LIMIT);
        let here = self.location(self.player);
        self.play(sounds::PROP_TAKE, here);
        self.make_noise(here, super::PICKUP_LOUDNESS);
    }

    pub(super) fn set_the_prop(&mut self, tile: Tile) {
        let Some(roof) = self.weak_roof_at(tile) else {
            return;
        };
        if self.has_prop() && self.edit::<Collapse>(roof).prop() {
            self.edit::<Belt>(self.player).prop.spend();
            self.knock(sounds::PROP_SET, self.location(roof));
        }
    }

    pub(super) fn knock_the_prop_out(&mut self, tile: Tile) {
        let Some(roof) = self.weak_roof_at(tile) else {
            return;
        };
        if self.edit::<Collapse>(roof).knock_out(KNOCK_WARNING_TICKS) {
            let at = self.location(roof);
            self.play(sounds::ROOF_CRACK, at);
            self.knock(sounds::PROP_KNOCK, at);
        }
    }

    pub(super) fn free_the_hands(&mut self) {
        let works = matches!(self.action(), Some(Action::Dig(_) | Action::Crank));
        if self.get::<Player>(self.player).holding && works {
            self.drop_the_prop();
        }
    }

    pub(super) fn drop_the_prop_to_run(&mut self) {
        let player: &Player = self.get(self.player);
        if player.sprinting() && !player.standing() {
            self.drop_the_prop();
        }
    }

    fn drop_the_prop(&mut self) {
        if self.edit::<Belt>(self.player).prop.spend() {
            let here = self.location(self.player);
            let prop = place(&mut self.world, here);
            put(&mut self.world, prop, Prop);
            self.knock(sounds::PROP_DROP, here);
        }
    }

    fn knock(&mut self, sound: &str, at: Location) {
        self.play(sound, at);
        self.make_noise(at, PROP_LOUDNESS);
    }
}
