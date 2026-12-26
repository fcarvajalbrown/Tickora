use serde::{Deserialize, Serialize};
use tickora_core::hash::StateHasher;
use tickora_project::Hundredths;
use tickora_script::Thing;

use crate::events::{hash_text, hash_thing};

pub const MOST_WAITING: usize = 256;
pub const MOST_PUT_OFF: usize = 4_096;
pub const TICKS_PER_SECOND: i64 = 60;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Call {
    pub ticks_left: u32,
    pub function: String,
    pub me: Thing,
    pub who: Option<Thing>,
    pub line: Option<CalledBy>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalledBy {
    pub event: String,
    pub once: bool,
    pub is_of_the_kind: bool,
}

pub fn ticks(seconds: Hundredths) -> u32 {
    let per_second = Hundredths::whole(1).count();
    let ticks = (seconds.count().max(0) * TICKS_PER_SECOND + per_second / 2) / per_second;
    let least = u32::from(seconds > Hundredths::ZERO);
    u32::try_from(ticks).unwrap_or(u32::MAX).max(least)
}

impl Call {
    pub(crate) fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.ticks_left);
        hash_text(hasher, &self.function);
        hash_thing(hasher, Some(&self.me));
        hash_thing(hasher, self.who.as_ref());
        hasher.write_bool(self.line.is_some());
        if let Some(line) = &self.line {
            hash_text(hasher, &line.event);
            hasher.write_bool(line.once);
            hasher.write_bool(line.is_of_the_kind);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_become_the_nearest_whole_ticks_and_never_none() {
        for (hundredths, wanted) in [(0, 0), (1, 1), (2, 1), (3, 2), (150, 90), (67, 40)] {
            assert_eq!(ticks(Hundredths::new(hundredths).unwrap()), wanted);
        }
    }
}
