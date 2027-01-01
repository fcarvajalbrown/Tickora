use serde::{Deserialize, Serialize};
use tickora_core::hash::StateHasher;
use tickora_project::Hundredths;
use tickora_script::{Handed, Thing};

use crate::events::{hash_text, hash_thing};
use crate::table;

pub const MOST_WAITING: usize = 256;
pub const MOST_PUT_OFF: usize = 4_096;
pub const TICKS_PER_SECOND: i64 = 60;

const OF_NEITHER: u8 = 0;
const OF_A_LINE: u8 = 1;
const OF_A_BOX: u8 = 2;
const OF_A_BOX_WITH_VALUES: u8 = 3;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Call {
    pub ticks_left: u32,
    pub function: String,
    pub me: Thing,
    pub who: Option<Thing>,
    pub line: Option<CalledBy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    #[serde(default, skip_serializing_if = "Handed::is_empty")]
    pub values: Handed,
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
    pub fn box_that_waits(&self) -> Option<(&str, &str)> {
        let at = self.at.as_deref()?;
        let Some((trail, id)) = at.rsplit_once('/') else {
            return Some((&self.function, at));
        };
        let (_, function) = trail.rsplit_once(':')?;
        Some((function, id))
    }

    pub(crate) fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.ticks_left);
        hash_text(hasher, &self.function);
        hash_thing(hasher, Some(&self.me));
        hash_thing(hasher, self.who.as_ref());
        match (&self.line, &self.at) {
            (Some(line), _) => {
                hasher.write_u8(OF_A_LINE);
                hash_text(hasher, &line.event);
                hasher.write_bool(line.once);
                hasher.write_bool(line.is_of_the_kind);
            }
            (None, Some(at)) if self.values.is_empty() => {
                hasher.write_u8(OF_A_BOX);
                hash_text(hasher, at);
            }
            (None, Some(at)) => {
                hasher.write_u8(OF_A_BOX_WITH_VALUES);
                hash_text(hasher, at);
                table::hash_into(&self.values, hasher);
            }
            (None, None) => hasher.write_u8(OF_NEITHER),
        }
    }
}

#[cfg(test)]
mod tests {
    use tickora_core::save::Parts;
    use tickora_script::Kept;

    use super::*;

    #[test]
    fn a_call_saved_before_boxes_were_known_loads_and_is_saved_with_the_same_bytes() {
        #[derive(Serialize)]
        struct Before {
            ticks_left: u32,
            function: String,
            me: Thing,
            who: Option<Thing>,
            line: Option<CalledBy>,
        }
        let before = Before {
            ticks_left: 3,
            function: "f".to_string(),
            me: Thing::Level,
            who: None,
            line: None,
        };
        let mut old = Parts::default();
        old.put("waiting", &vec![before]).unwrap();
        let mut calls: Vec<Call> = old.clone().take("waiting").unwrap();
        assert_eq!(calls[0].at, None);
        let mut new = Parts::default();
        new.put("waiting", &calls).unwrap();
        assert_eq!(new, old);
        calls[0].at = Some("wait-a2b3".to_string());
        let mut with_a_box = Parts::default();
        with_a_box.put("waiting", &calls).unwrap();
        assert_ne!(with_a_box, old);
        let back: Vec<Call> = with_a_box.take("waiting").unwrap();
        assert_eq!(back, calls);
    }

    #[test]
    fn a_call_without_a_box_is_hashed_and_saved_as_before_boxes_were_known() {
        let call = |line: Option<CalledBy>, at: Option<&str>| Call {
            ticks_left: 3,
            function: "f".to_string(),
            me: Thing::Level,
            who: None,
            line,
            at: at.map(str::to_string),
            values: Handed::new(),
        };
        let hash = |call: &Call| {
            let mut hasher = StateHasher::new();
            call.hash_into(&mut hasher);
            hasher.finish()
        };
        let old = |has_a_line: bool| {
            let mut hasher = StateHasher::new();
            hasher.write_u32(3);
            hash_text(&mut hasher, "f");
            hash_thing(&mut hasher, Some(&Thing::Level));
            hash_thing(&mut hasher, None);
            hasher.write_bool(has_a_line);
            if has_a_line {
                hash_text(&mut hasher, "entered");
                hasher.write_bool(true);
                hasher.write_bool(false);
            }
            hasher.finish()
        };
        let line = CalledBy {
            event: "entered".to_string(),
            once: true,
            is_of_the_kind: false,
        };
        assert_eq!(hash(&call(None, None)), old(false));
        assert_eq!(hash(&call(Some(line), None)), old(true));
        assert_ne!(hash(&call(None, Some("wait-a2b3"))), old(false));
        assert_ne!(
            hash(&call(None, Some("wait-a2b3"))),
            hash(&call(None, Some("wait-k3f9")))
        );
    }

    #[test]
    fn a_call_with_values_is_hashed_with_them_and_comes_back_from_a_save() {
        let call = |times: i64| Call {
            ticks_left: 3,
            function: "scare".to_string(),
            me: Thing::Level,
            who: None,
            line: None,
            at: Some("run-a2b3:flicker/wait-k3f9".to_string()),
            values: Handed::from([
                ("start.lamp".to_string(), Kept::Thing(Thing::Player)),
                ("start.times".to_string(), Kept::Whole(times)),
            ]),
        };
        let hash = |call: &Call| {
            let mut hasher = StateHasher::new();
            call.hash_into(&mut hasher);
            hasher.finish()
        };
        assert_ne!(hash(&call(1)), hash(&call(2)));
        assert_eq!(call(1).box_that_waits(), Some(("flicker", "wait-k3f9")));
        let mut parts = Parts::default();
        parts.put("waiting", &vec![call(1)]).unwrap();
        let back: Vec<Call> = parts.take("waiting").unwrap();
        assert_eq!(back, [call(1)]);
    }

    #[test]
    fn seconds_become_the_nearest_whole_ticks_and_never_none() {
        for (hundredths, wanted) in [(0, 0), (1, 1), (2, 1), (3, 2), (150, 90), (67, 40)] {
            assert_eq!(ticks(Hundredths::new(hundredths).unwrap()), wanted);
        }
    }
}
