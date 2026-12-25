use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_play::mover::{distance, heading};

use crate::component::{Lamp, Player};
use crate::grid::Grid;

pub const SHUTTER_TICKS: u32 = 14;
pub const GLOW_REACH_CM: i32 = 800;
pub const BEAM_REACH_CM: i32 = 1_500;
pub const BEAM_COSINE_SQUARED: (i64, i64) = (80, 100);
const HELD_AT_CM: i32 = 150;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Glow,
    Beam,
}

#[derive(Clone, Copy, Debug)]
pub struct Lantern {
    pub light: Option<Light>,
    pub at: Location,
    pub yaw: i32,
    pub pitch: i32,
}

impl Lantern {
    pub fn held(lamp: &Lamp, player: &Player, at: Location) -> Lantern {
        let light = if lamp.shut { Light::Beam } else { Light::Glow };
        Lantern {
            light: lamp.shines().then_some(light),
            at,
            yaw: player.yaw,
            pitch: player.pitch,
        }
    }

    pub fn lights_its_bearer(&self) -> bool {
        self.light == Some(Light::Glow)
    }

    pub fn lights(&self, grid: &Grid, at: Location, height_cm: i32) -> bool {
        let reaches = |cm: i32| distance(self.at, at) <= Fx::from_int(cm);
        let reached = match self.light {
            None => false,
            Some(Light::Glow) => reaches(GLOW_REACH_CM),
            Some(Light::Beam) => reaches(BEAM_REACH_CM) && self.points_at(at, height_cm),
        };
        reached && grid.line_clear(&self.at, &at)
    }

    fn points_at(&self, at: Location, height_cm: i32) -> bool {
        let to = [
            at.x - self.at.x,
            at.y - self.at.y,
            at.z - self.at.z + Fx::from_int(height_cm - HELD_AT_CM),
        ];
        let ([ahead, aside], [level, up]) = (heading(self.yaw), heading(self.pitch));
        let along = to[0] * ahead * level + to[1] * aside * level + to[2] * up;
        let square = to[0] * to[0] + to[1] * to[1] + to[2] * to[2];
        let (part, whole) = BEAM_COSINE_SQUARED;
        along > Fx::ZERO && along * along >= square * Fx::from_ratio(part, whole)
    }
}
