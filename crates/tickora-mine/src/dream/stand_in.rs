use tickora_core::fx::Fx;
use tickora_play::Tile;
use tickora_play::mover::{approach, distance};

use super::Dream;
use super::component::{Errand, StandIn};
use crate::component::{Outcome, Player};
use crate::sim::{place, put};
use crate::sounds;

pub const STAND_IN_CM_PER_TICK: Fx = Fx::from_raw(11 << 31);
pub const LISTENING_TICKS: u32 = 300;
pub const CATCH_CM: i32 = 110;

impl Dream {
    pub fn with_a_stand_in(mut self) -> Self {
        self.bring_the_stand_in();
        self
    }

    pub(super) fn bring_the_stand_in(&mut self) {
        let at = self.place.grid.centre(self.place.lair());
        let entity = place(&mut self.world, at);
        put(&mut self.world, entity, StandIn::default());
        self.stand_in = Some(entity);
    }

    pub fn stand_in(&self) -> Option<(&StandIn, Tile)> {
        let entity = self.stand_in?;
        let at = self.location(entity);
        Some((self.get(entity), self.place.grid.tile_at(at.x, at.y)))
    }

    pub(super) fn call_the_stand_in(&mut self, to: Tile, errand: Errand) {
        let Some(entity) = self.stand_in else {
            return;
        };
        let state: &mut StandIn = self.edit(entity);
        let deaf = state.errand == Errand::Fallen;
        let busy = matches!(state.errand, Errand::Bell | Errand::Listening);
        if !deaf && (errand == Errand::Bell || !busy) {
            state.errand = errand;
            state.to = to;
        }
    }

    pub(super) fn walk_the_stand_in(&mut self) {
        let Some(entity) = self.stand_in else {
            return;
        };
        let woken = self.sleep().woken;
        let mut state: StandIn = *self.get(entity);
        let mut at = self.location(entity);
        match state.errand {
            Errand::Fallen => return,
            Errand::Away if woken => state.errand = Errand::Idle,
            Errand::Away | Errand::Idle => {}
            Errand::Listening => {
                state.timer = state.timer.saturating_sub(1);
                if state.timer == 0 {
                    state.errand = Errand::Idle;
                }
            }
            Errand::Bell | Errand::Crank => {
                let grid = &self.place.grid;
                let here = grid.tile_at(at.x, at.y);
                let next = grid.next_step(here, state.to).unwrap_or(state.to);
                let target = grid.centre(next);
                at = approach(at, target, STAND_IN_CM_PER_TICK);
                at.z = grid.floor_height(at.x, at.y);
                if here == state.to && distance(at, target) == Fx::ZERO {
                    state.errand = Errand::Listening;
                    state.timer = LISTENING_TICKS;
                }
            }
        }
        *self.edit(entity) = at;
        *self.edit(entity) = state;
        let quarry = self.location(self.player);
        let touches = distance(at, quarry) <= Fx::from_int(CATCH_CM);
        if state.errand != Errand::Away && touches {
            self.edit::<Player>(self.player).outcome = Outcome::Caught;
            self.play(sounds::CAUGHT, quarry);
        }
    }

    pub(super) fn drop_the_stand_in(&mut self) {
        let Some(entity) = self.stand_in else {
            return;
        };
        let at = self.location(entity);
        if self.is_void(self.place.grid.tile_at(at.x, at.y)) {
            self.edit::<StandIn>(entity).errand = Errand::Fallen;
            self.edit::<super::component::Sleep>(self.sleep).beast_fell = true;
        }
    }
}
