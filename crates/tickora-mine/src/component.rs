use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
pub use tickora_play::{Act, Brace, Collapse, Crank, Director, Hoist, Mode, Timeline};

use tickora_play::{Hunter, Load};

use crate::grid::Tile;
use crate::hands::{GAIT_TICKS, LAMP_EASE_TICKS};
use crate::hide::Stage;
use crate::lantern::SHUTTER_TICKS;
use crate::power::{LAMP_CHARGE_TICKS, LAMP_WIND_PER_TICK};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Outcome {
    #[default]
    Playing,
    Escaped,
    Caught,
    Crushed,
    ShutOut,
    Fallen,
}

impl Outcome {
    pub fn name(self) -> &'static str {
        match self {
            Outcome::Playing => "playing",
            Outcome::Escaped => "escaped",
            Outcome::Caught => "caught",
            Outcome::Crushed => "crushed",
            Outcome::ShutOut => "shut_out",
            Outcome::Fallen => "fallen",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
    pub descended: bool,
    pub holding: bool,
}

impl Player {
    pub fn sprinting(&self) -> bool {
        self.run && !self.winding
    }

    pub fn standing(&self) -> bool {
        self.forward == 0 && self.right == 0
    }

    pub fn settle_the_body(&mut self, coming: bool) {
        self.reach = self.reach.saturating_sub(1);
        let moving = coming || !self.standing();
        let sprinting = self.sprinting();
        let ramp = |value: u32, up: bool| {
            if up {
                (value + 1).min(GAIT_TICKS)
            } else {
                value.saturating_sub(1)
            }
        };
        self.gait = ramp(self.gait, moving);
        self.hurry = ramp(self.hurry, moving && sprinting);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Lamp {
    pub on: bool,
    pub ticks_on: u32,
    pub easing: u32,
    pub charge: u32,
    pub wound: u32,
    pub held: bool,
    pub shut: bool,
    pub shutter: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Burnt {
    pub hisses: bool,
    pub goes_out: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wound {
    pub clicks: bool,
    pub relights: bool,
}

impl Lamp {
    pub fn shines(&self) -> bool {
        self.on && self.charge > 0
    }

    pub fn toggle(&mut self) {
        self.on = !self.on;
        self.ticks_on = 0;
        self.easing = LAMP_EASE_TICKS - self.easing;
    }

    pub fn move_the_shutter(&mut self) {
        self.shutter = if self.shut {
            (self.shutter + 1).min(SHUTTER_TICKS)
        } else {
            self.shutter.saturating_sub(1)
        };
    }

    pub fn shut_part(&self) -> f64 {
        f64::from(self.shutter) / f64::from(SHUTTER_TICKS)
    }

    pub fn burn(&mut self, hiss_every: u32) -> Burnt {
        if !self.shines() {
            return Burnt::default();
        }
        self.charge -= 1;
        self.ticks_on = self.ticks_on.wrapping_add(1);
        Burnt {
            hisses: self.ticks_on.is_multiple_of(hiss_every),
            goes_out: self.charge == 0,
        }
    }

    pub fn wind(&mut self, winding: bool, click_every: u32) -> Wound {
        if !winding || self.charge >= LAMP_CHARGE_TICKS {
            self.wound = 0;
            return Wound::default();
        }
        let dead = self.charge == 0;
        self.charge = (self.charge + LAMP_WIND_PER_TICK).min(LAMP_CHARGE_TICKS);
        self.wound += 1;
        Wound {
            clicks: self.wound % click_every == 1,
            relights: dead && self.on,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Monster {
    pub mode: Mode,
    pub target: Tile,
    pub facing: Tile,
    pub timer: u32,
    pub stride: Fx,
    pub sees_player: bool,
    pub drawn: bool,
    pub hunter: Hunter,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Hide {
    pub stage: Stage,
    pub timer: u32,
    pub comings: u32,
    pub lit: u32,
    pub since_can: u32,
    pub warned: u32,
    pub startled: bool,
    pub calm: u32,
    pub tile: Tile,
    pub next: Tile,
    pub he_is_at: Tile,
    pub he_was_at: Tile,
    pub places: Vec<Tile>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Generator {
    pub running: bool,
    pub fuel: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FuelCan {
    pub ticks: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Prop;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Belt {
    pub prop: Load,
}

impl Component for Prop {
    const NAME: &'static str = "prop";

    fn hash_into(&self, _: &mut StateHasher) {}

    fn fields(&self) -> Fields {
        Vec::new()
    }
}

impl Component for Belt {
    const NAME: &'static str = "belt";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.prop.count);
    }

    fn fields(&self) -> Fields {
        vec![("prop", FieldValue::Int(i64::from(self.prop.count)))]
    }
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
        hasher.write_bool(self.descended);
        hasher.write_bool(self.holding);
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
            ("descended", FieldValue::Bool(self.descended)),
            ("holding", FieldValue::Bool(self.holding)),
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
        hasher.write_bool(self.held);
        hasher.write_bool(self.shut);
        hasher.write_u32(self.shutter);
    }

    fn fields(&self) -> Fields {
        vec![
            ("on", FieldValue::Bool(self.on)),
            ("ticks_on", FieldValue::Int(i64::from(self.ticks_on))),
            ("easing", FieldValue::Int(i64::from(self.easing))),
            ("charge", FieldValue::Int(i64::from(self.charge))),
            ("wound", FieldValue::Int(i64::from(self.wound))),
            ("held", FieldValue::Bool(self.held)),
            ("shut", FieldValue::Bool(self.shut)),
            ("shutter", FieldValue::Int(i64::from(self.shutter))),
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
        self.hunter.hash_into(hasher);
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
            ("act", FieldValue::Text(self.hunter.act.name().to_string())),
            ("notice", FieldValue::Int(i64::from(self.hunter.notice))),
        ]
    }
}

impl Component for Hide {
    const NAME: &'static str = "hide";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_len_prefixed(self.stage.name().as_bytes());
        for count in [
            self.timer,
            self.comings,
            self.lit,
            self.since_can,
            self.warned,
            self.calm,
            self.places.len() as u32,
        ] {
            hasher.write_u32(count);
        }
        hasher.write_bool(self.startled);
        let tiles = [self.tile, self.next, self.he_is_at, self.he_was_at];
        for tile in tiles.iter().chain(&self.places) {
            hasher.write_i32(tile.row);
            hasher.write_i32(tile.column);
        }
    }

    fn fields(&self) -> Fields {
        vec![
            ("stage", FieldValue::Text(self.stage.name().to_string())),
            ("timer", FieldValue::Int(i64::from(self.timer))),
            ("comings", FieldValue::Int(i64::from(self.comings))),
            ("lit", FieldValue::Int(i64::from(self.lit))),
            ("since_can", FieldValue::Int(i64::from(self.since_can))),
            ("warned", FieldValue::Int(i64::from(self.warned))),
            ("startled", FieldValue::Bool(self.startled)),
            ("calm", FieldValue::Int(i64::from(self.calm))),
            ("row", FieldValue::Int(i64::from(self.tile.row))),
            ("column", FieldValue::Int(i64::from(self.tile.column))),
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

impl Component for FuelCan {
    const NAME: &'static str = "fuel_can";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.ticks);
    }

    fn fields(&self) -> Fields {
        vec![("ticks", FieldValue::Int(i64::from(self.ticks)))]
    }
}
