use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_play::{Toss, TossTuning};

use super::{Mine, place, put};
use crate::component::{Belt, Player};
use crate::grid::CEILING_CM;
use crate::sounds;

pub const LUMP_LIMIT: u32 = 3;
pub const LUMP_LOUDNESS: Fx = Fx::from_raw(23 << 28);
pub const THROW_TICKS: u32 = 32;
pub const RELEASE_TICKS: u32 = 20;
const HAND_HEIGHT_CM: i32 = 140;
const TUNING: TossTuning = TossTuning {
    speed_cm_per_tick: Fx::from_int(30),
    lift_cm_per_tick: Fx::from_int(3),
    gravity_cm_per_tick: Fx::from_raw(1_168_231_104),
    radius_cm: 7,
    ceiling_cm: CEILING_CM - 30,
    rebound: Fx::from_raw(1 << 30),
    rest_ticks: 600,
};

impl Mine {
    pub fn lumps(&self) -> u32 {
        self.belt().lumps.count
    }

    pub fn thrown(&self) -> Vec<(Toss, Location)> {
        self.world
            .query2::<Toss, Location>()
            .into_iter()
            .map(|(_, toss, at)| (*toss, *at))
            .collect()
    }

    pub(super) fn fill_the_pockets(&mut self) {
        self.edit::<Belt>(self.player)
            .lumps
            .take(LUMP_LIMIT, LUMP_LIMIT);
        let here = self.location(self.player);
        self.play(sounds::COAL_TAKE, here);
        self.make_noise(here, super::PICKUP_LOUDNESS);
    }

    pub(super) fn wind_up(&mut self) {
        let player: &Player = self.get(self.player);
        let busy = player.winding || self.has_prop() || self.swing().is_some();
        let belt = self.edit::<Belt>(self.player);
        if !busy && belt.throwing == 0 && !belt.lumps.is_empty() {
            belt.throwing = THROW_TICKS;
        }
    }

    pub(super) fn throw_the_coal(&mut self) {
        let belt = self.edit::<Belt>(self.player);
        if belt.throwing == 0 {
            return;
        }
        belt.throwing -= 1;
        if belt.throwing != RELEASE_TICKS || !belt.lumps.spend() {
            return;
        }
        let Player { yaw, pitch, .. } = *self.get(self.player);
        let mut from = self.location(self.player);
        self.play(sounds::COAL_THROW, from);
        from.z += Fx::from_int(HAND_HEIGHT_CM);
        let lump = place(&mut self.world, from);
        put(&mut self.world, lump, Toss::thrown(&TUNING, yaw, pitch));
    }

    pub(super) fn fly_the_coal(&mut self) {
        let flying = self.world.query::<Toss>();
        let flying: Vec<(Entity, Toss)> = flying.into_iter().map(|(e, toss)| (e, *toss)).collect();
        for (lump, mut toss) in flying {
            let report = toss.step(&TUNING, &self.grid, self.location(lump));
            if report.gone {
                self.world.despawn(lump);
                continue;
            }
            *self.edit::<Toss>(lump) = toss;
            *self.edit::<Location>(lump) = report.to;
            if report.landed {
                self.play(sounds::COAL_LANDS, report.to);
                self.make_noise(report.to, LUMP_LOUDNESS);
            } else if report.struck {
                self.play(sounds::COAL_KNOCK, report.to);
            }
        }
    }
}
