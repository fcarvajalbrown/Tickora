use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;

use crate::grid::Tile;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Playing,
    Escaped,
    Caught,
}

impl Outcome {
    pub fn name(self) -> &'static str {
        match self {
            Outcome::Playing => "playing",
            Outcome::Escaped => "escaped",
            Outcome::Caught => "caught",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Player {
    pub yaw: i32,
    pub pitch: i32,
    pub forward: i8,
    pub right: i8,
    pub run: bool,
    pub stride: Fx,
    pub cans: u32,
    pub outcome: Outcome,
    pub gait: u32,
    pub hurry: u32,
    pub reach: u32,
    pub ended: u64,
    pub winding: bool,
}

impl Player {
    pub fn sprinting(&self) -> bool {
        self.run && !self.winding
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lamp {
    pub on: bool,
    pub ticks_on: u32,
    pub easing: u32,
    pub charge: u32,
    pub wound: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Patrol,
    Investigate,
    Hunt,
    Search,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Patrol => "patrol",
            Mode::Investigate => "investigate",
            Mode::Hunt => "hunt",
            Mode::Search => "search",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Monster {
    pub mode: Mode,
    pub target: Tile,
    pub facing: Tile,
    pub timer: u32,
    pub stride: Fx,
    pub sees_player: bool,
    pub drawn: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Generator {
    pub running: bool,
    pub fuel: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Winch {
    pub running: bool,
    pub progress: u32,
    pub refused: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FuelCan {
    pub ticks: u32,
}

impl Component for Player {
    const NAME: &'static str = "player";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_i32(self.yaw);
        hasher.write_i32(self.pitch);
        hasher.write_i32(i32::from(self.forward));
        hasher.write_i32(i32::from(self.right));
        hasher.write_bool(self.run);
        self.stride.hash_into(hasher);
        hasher.write_u32(self.cans);
        hasher.write_len_prefixed(self.outcome.name().as_bytes());
        hasher.write_u32(self.gait);
        hasher.write_u32(self.hurry);
        hasher.write_u32(self.reach);
        hasher.write_u64(self.ended);
        hasher.write_bool(self.winding);
    }

    fn fields(&self) -> Fields {
        vec![
            ("yaw", FieldValue::Int(i64::from(self.yaw))),
            ("pitch", FieldValue::Int(i64::from(self.pitch))),
            ("forward", FieldValue::Int(i64::from(self.forward))),
            ("right", FieldValue::Int(i64::from(self.right))),
            ("run", FieldValue::Bool(self.run)),
            ("stride", FieldValue::Fx(self.stride)),
            ("cans", FieldValue::Int(i64::from(self.cans))),
            ("outcome", FieldValue::Text(self.outcome.name().to_string())),
            ("gait", FieldValue::Int(i64::from(self.gait))),
            ("hurry", FieldValue::Int(i64::from(self.hurry))),
            ("reach", FieldValue::Int(i64::from(self.reach))),
            ("ended", FieldValue::Int(self.ended as i64)),
            ("winding", FieldValue::Bool(self.winding)),
        ]
    }
}

impl Component for Lamp {
    const NAME: &'static str = "lamp";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.on);
        hasher.write_u32(self.ticks_on);
        hasher.write_u32(self.easing);
        hasher.write_u32(self.charge);
        hasher.write_u32(self.wound);
    }

    fn fields(&self) -> Fields {
        vec![
            ("on", FieldValue::Bool(self.on)),
            ("ticks_on", FieldValue::Int(i64::from(self.ticks_on))),
            ("easing", FieldValue::Int(i64::from(self.easing))),
            ("charge", FieldValue::Int(i64::from(self.charge))),
            ("wound", FieldValue::Int(i64::from(self.wound))),
        ]
    }
}

impl Component for Monster {
    const NAME: &'static str = "monster";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_len_prefixed(self.mode.name().as_bytes());
        for tile in [self.target, self.facing] {
            hasher.write_i32(tile.row);
            hasher.write_i32(tile.column);
        }
        hasher.write_u32(self.timer);
        self.stride.hash_into(hasher);
        hasher.write_bool(self.sees_player);
        hasher.write_bool(self.drawn);
    }

    fn fields(&self) -> Fields {
        vec![
            ("mode", FieldValue::Text(self.mode.name().to_string())),
            ("target_row", FieldValue::Int(i64::from(self.target.row))),
            (
                "target_column",
                FieldValue::Int(i64::from(self.target.column)),
            ),
            ("facing_row", FieldValue::Int(i64::from(self.facing.row))),
            (
                "facing_column",
                FieldValue::Int(i64::from(self.facing.column)),
            ),
            ("timer", FieldValue::Int(i64::from(self.timer))),
            ("stride", FieldValue::Fx(self.stride)),
            ("sees_player", FieldValue::Bool(self.sees_player)),
            ("drawn", FieldValue::Bool(self.drawn)),
        ]
    }
}

impl Component for Generator {
    const NAME: &'static str = "generator";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.running);
        hasher.write_u32(self.fuel);
    }

    fn fields(&self) -> Fields {
        vec![
            ("running", FieldValue::Bool(self.running)),
            ("fuel", FieldValue::Int(i64::from(self.fuel))),
        ]
    }
}

impl Component for Winch {
    const NAME: &'static str = "winch";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.running);
        hasher.write_u32(self.progress);
        hasher.write_u32(self.refused);
    }

    fn fields(&self) -> Fields {
        vec![
            ("running", FieldValue::Bool(self.running)),
            ("progress", FieldValue::Int(i64::from(self.progress))),
            ("refused", FieldValue::Int(i64::from(self.refused))),
        ]
    }
}

impl Component for FuelCan {
    const NAME: &'static str = "fuel_can";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.ticks);
    }

    fn fields(&self) -> Fields {
        vec![("ticks", FieldValue::Int(i64::from(self.ticks)))]
    }
}
