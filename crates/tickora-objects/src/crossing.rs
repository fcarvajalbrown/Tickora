use serde::{Deserialize, Serialize};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;

use crate::events::hash_text;
use crate::plan::{Plan, Row};

const ARRIVAL: &str = "arrival";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crossing {
    pub exit: String,
    pub into: String,
    pub arrives_at: String,
    pub sound: String,
    pub is_followed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrival {
    pub at: Location,
    pub yaw: Fx,
    pub sound: String,
}

impl Crossing {
    pub(crate) fn hash_into(&self, hasher: &mut StateHasher) {
        for text in [&self.exit, &self.into, &self.arrives_at, &self.sound] {
            hash_text(hasher, text);
        }
        hasher.write_bool(self.is_followed);
    }
}

impl Arrival {
    pub fn yaw_in_hundredths(&self) -> i32 {
        let yaw = (self.yaw * Fx::from_int(100)).floor_to_int() as i32;
        yaw.rem_euclid(36_000)
    }
}

pub(crate) fn arrival(plan: &Plan, wanted: &str) -> Option<Arrival> {
    let is_one = |row: &&Row| row.kind.base() == ARRIVAL;
    let by_id = plan.row(wanted).filter(is_one);
    let found = by_id.or_else(|| {
        let mut rows = plan.rows.iter().filter(is_one);
        rows.find(|row| row.name == wanted)
    });
    found.map(|row| Arrival {
        at: row.at,
        yaw: row.turn[1],
        sound: row.text("sound"),
    })
}
