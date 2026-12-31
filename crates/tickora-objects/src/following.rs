use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::Axes;
use tickora_play::stalker::Mode;

use crate::events::hash_text;
use crate::waiting::TICKS_PER_SECOND;

pub const LONGEST_TICKS: u32 = 60 * TICKS_PER_SECOND as u32;
pub const DOOR_SOUND_TICKS: u32 = TICKS_PER_SECOND as u32;
pub const MOST_ON_THE_WAY: usize = 8;
pub const HEAD_START_COMES_BACK_TICKS: u32 = 30 * TICKS_PER_SECOND as u32;
const LEAST_WITHOUT_A_HEAD_START: u32 = DOOR_SOUND_TICKS + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WayOut {
    pub length_cm: Fx,
    pub cm_a_tick: Fx,
    pub ticks_at_doors: u32,
    pub least_ticks: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Follower {
    pub name: String,
    pub into: String,
    pub mode: Mode,
    pub ticks_left: u32,
    pub cm_a_tick: Fx,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beings {
    whereabouts: BTreeMap<String, String>,
    on_the_way: Vec<Follower>,
    head_starts_spent: BTreeMap<String, u32>,
}

impl WayOut {
    pub fn ticks(&self) -> Option<u32> {
        if self.cm_a_tick <= Fx::ZERO || self.length_cm < Fx::ZERO {
            return None;
        }
        let whole = self.length_cm.saturating_div(self.cm_a_tick);
        let walked = whole.saturating_add(Fx::ONE.saturating_sub(Fx::EPSILON));
        let walked = u32::try_from(walked.floor_to_int()).ok()?;
        let ticks = walked.saturating_add(self.ticks_at_doors);
        let ticks = ticks.max(self.least_ticks);
        (ticks <= LONGEST_TICKS).then_some(ticks)
    }

    fn sets_out(&self, name: &str, into: &str, mode: Mode) -> Option<Follower> {
        let ticks_left = self.ticks()?;
        let ticks = Fx::from_int(ticks_left.max(1) as i32);
        Some(Follower {
            name: name.to_string(),
            into: into.to_string(),
            mode,
            ticks_left: ticks_left.max(1),
            cm_a_tick: self.length_cm.saturating_div(ticks),
        })
    }
}

impl Follower {
    pub fn cm_left(&self) -> Fx {
        let ticks = Fx::from_int(self.ticks_left.min(LONGEST_TICKS) as i32);
        ticks.saturating_mul(self.cm_a_tick)
    }

    pub fn heard_at(&self, arrival: Location, yaw_degrees: Fx) -> Location {
        let into_the_room = Axes::from_degrees(Fx::ZERO, yaw_degrees, Fx::ZERO).forward;
        let back = self.cm_left();
        Location::new(
            arrival.x - into_the_room.x * back,
            arrival.y - into_the_room.y * back,
            arrival.z,
        )
    }

    pub fn opens_the_door(&self) -> bool {
        self.ticks_left == DOOR_SOUND_TICKS
    }
}

impl Beings {
    pub fn is_empty(&self) -> bool {
        self.whereabouts.is_empty() && self.on_the_way.is_empty()
    }

    pub fn all_whereabouts(&self) -> &BTreeMap<String, String> {
        &self.whereabouts
    }

    pub(crate) fn at_rest_in(whereabouts: BTreeMap<String, String>) -> Beings {
        Beings {
            whereabouts,
            ..Beings::default()
        }
    }

    pub fn whereabouts(&self, name: &str) -> Option<&str> {
        self.whereabouts.get(name).map(String::as_str)
    }

    pub fn on_the_way(&self) -> &[Follower] {
        &self.on_the_way
    }

    pub fn is_hunted(&self) -> bool {
        !self.on_the_way.is_empty()
    }

    pub fn enter(&mut self, level: &str, bodies: &BTreeSet<String>) {
        for name in bodies {
            let known = self.whereabouts.entry(name.clone());
            known.or_insert_with(|| level.to_string());
        }
    }

    pub fn is_absent(&self, name: &str, level: &str) -> bool {
        let elsewhere = self.whereabouts(name).is_some_and(|it| it != level);
        elsewhere || self.on_the_way.iter().any(|it| it.name == name)
    }

    pub fn follows(&mut self, name: &str, into: &str, mode: Mode, way: &WayOut) -> bool {
        let least_ticks = if self.head_starts_spent.contains_key(name) {
            way.least_ticks.min(LEAST_WITHOUT_A_HEAD_START)
        } else {
            way.least_ticks
        };
        let way = WayOut {
            least_ticks,
            ..*way
        };
        let follower = way.sets_out(name, into, mode);
        let has_set_out = follower.is_some_and(|it| self.sets_out(it));
        if has_set_out {
            self.head_starts_spent
                .insert(name.to_string(), HEAD_START_COMES_BACK_TICKS);
        }
        has_set_out
    }

    fn sets_out(&mut self, follower: Follower) -> bool {
        let is_known = self.whereabouts(&follower.name).is_some();
        let is_going = self.on_the_way.iter().any(|it| it.name == follower.name);
        if !is_known || is_going || !self.has_room_for(&follower) {
            return false;
        }
        let others = self.on_the_way.iter();
        let before = others.filter(|it| it.name < follower.name).count();
        self.on_the_way.insert(before, follower);
        true
    }

    fn has_room_for(&mut self, follower: &Follower) -> bool {
        if self.on_the_way.len() < MOST_ON_THE_WAY {
            return true;
        }
        let numbered = self.on_the_way.iter().enumerate();
        let last = numbered.max_by_key(|(_, it)| it.ticks_left);
        let last = last.filter(|(_, it)| it.ticks_left > follower.ticks_left);
        let Some(at) = last.map(|(at, _)| at) else {
            return false;
        };
        self.on_the_way.remove(at);
        true
    }

    pub(crate) fn comes_in_at_once(&mut self, name: &str) -> Option<Follower> {
        let follower = self.turns_back(name)?;
        self.whereabouts
            .insert(follower.name.clone(), follower.into.clone());
        Some(follower)
    }

    pub fn turns_back(&mut self, name: &str) -> Option<Follower> {
        let at = self.on_the_way.iter().position(|it| it.name == name)?;
        Some(self.on_the_way.remove(at))
    }

    pub fn tick(&mut self) -> Vec<Follower> {
        self.head_starts_spent.retain(|_, ticks_left| {
            *ticks_left = ticks_left.saturating_sub(1);
            *ticks_left > 0
        });
        for follower in &mut self.on_the_way {
            follower.ticks_left = follower.ticks_left.saturating_sub(1);
        }
        let (there, on_the_way): (Vec<Follower>, Vec<Follower>) =
            std::mem::take(&mut self.on_the_way)
                .into_iter()
                .partition(|follower| follower.ticks_left == 0);
        self.on_the_way = on_the_way;
        for follower in &there {
            self.whereabouts
                .insert(follower.name.clone(), follower.into.clone());
        }
        there
    }

    pub fn hash_into(&self, hasher: &mut StateHasher) {
        if self.is_empty() {
            return;
        }
        hasher.write_u64(self.whereabouts.len() as u64);
        for (name, level) in &self.whereabouts {
            hash_text(hasher, name);
            hash_text(hasher, level);
        }
        hasher.write_u64(self.on_the_way.len() as u64);
        for follower in &self.on_the_way {
            hash_text(hasher, &follower.name);
            hash_text(hasher, &follower.into);
            hash_text(hasher, follower.mode.name());
            hasher.write_u32(follower.ticks_left);
            follower.cm_a_tick.hash_into(hasher);
        }
        hasher.write_u64(self.head_starts_spent.len() as u64);
        for (name, ticks_left) in &self.head_starts_spent {
            hash_text(hasher, name);
            hasher.write_u32(*ticks_left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELLAR: &str = "levels/cellar.level.json";
    const ATTIC: &str = "levels/attic.level.json";

    fn way(length_cm: i32, a_second: i64) -> WayOut {
        WayOut {
            length_cm: Fx::from_int(length_cm),
            cm_a_tick: Fx::from_ratio(a_second, TICKS_PER_SECOND),
            ticks_at_doors: 0,
            least_ticks: 180,
        }
    }

    fn mare(ticks_left: u32) -> Follower {
        Follower {
            name: "mare".to_string(),
            into: ATTIC.to_string(),
            mode: Mode::Hunt,
            ticks_left,
            cm_a_tick: Fx::from_ratio(390, TICKS_PER_SECOND),
        }
    }

    fn beings() -> Beings {
        let mut beings = Beings::default();
        beings.enter(CELLAR, &BTreeSet::from(["mare".to_string()]));
        beings
    }

    #[test]
    fn it_takes_as_long_as_its_way_and_never_less_than_the_head_start() {
        assert_eq!(way(2_000, 390).ticks(), Some(308));
        assert_eq!(way(500, 390).ticks(), Some(180));
        assert_eq!(way(0, 390).ticks(), Some(180));
        let with_a_door = WayOut {
            ticks_at_doors: 480,
            ..way(2_000, 390)
        };
        assert_eq!(with_a_door.ticks(), Some(788));
        assert_eq!(way(100_000, 390).ticks(), None);
        assert_eq!(way(2_000, 0).ticks(), None);
    }

    #[test]
    fn its_steps_come_nearer_from_behind_the_arrival() {
        let near = way(500, 390).sets_out("mare", ATTIC, Mode::Hunt).unwrap();
        assert_eq!(near.ticks_left, 180);
        let off = Fx::from_int(500) - near.cm_left();
        assert!(off.abs() < Fx::from_ratio(1, 100));

        let mut follower = mare(308);
        let arrival = Location::new(Fx::from_int(50), Fx::from_int(-20), Fx::from_int(300));
        let mut last = Fx::MAX;
        while follower.ticks_left > 0 {
            let at = follower.heard_at(arrival, Fx::ZERO);
            let away = arrival.x - at.x;
            assert!(away > Fx::ZERO && away < last);
            assert_eq!(at.z, arrival.z);
            last = away;
            follower.ticks_left -= 1;
        }
        assert_eq!(follower.heard_at(arrival, Fx::ZERO), arrival);
    }

    #[test]
    fn one_that_only_searches_on_its_way_still_hunts_him() {
        let mut beings = beings();
        assert!(!beings.is_hunted());
        beings.sets_out(Follower {
            mode: Mode::Search,
            ..mare(2)
        });
        assert!(beings.is_hunted());
    }

    #[test]
    fn it_is_in_one_level_at_a_time() {
        let mut beings = beings();
        let both = BTreeSet::from(["mare".to_string()]);
        beings.enter(ATTIC, &both);
        assert!(!beings.is_absent("mare", CELLAR));
        assert!(beings.is_absent("mare", ATTIC));

        assert!(beings.sets_out(mare(2)));
        assert!(!beings.sets_out(mare(2)));
        assert!(beings.is_hunted());
        assert!(beings.is_absent("mare", CELLAR) && beings.is_absent("mare", ATTIC));
        assert_eq!(beings.tick(), []);
        assert_eq!(beings.tick().len(), 1);
        assert_eq!(beings.whereabouts("mare"), Some(ATTIC));
        assert!(beings.is_absent("mare", CELLAR) && !beings.is_absent("mare", ATTIC));
        assert!(!beings.is_hunted());
    }

    #[test]
    fn one_that_turns_back_is_where_it_set_out() {
        let mut beings = beings();
        beings.sets_out(mare(100));
        beings.tick();
        assert_eq!(beings.turns_back("mare"), Some(mare(99)));
        assert_eq!(beings.turns_back("mare"), None);
        assert!(!beings.is_absent("mare", CELLAR));
    }

    #[test]
    fn when_too_many_come_the_one_with_the_longest_way_stays_behind() {
        let named = |number: u32, ticks_left: u32| Follower {
            name: format!("mare_{number}"),
            ..mare(ticks_left)
        };
        let names = (0..10).map(|number| named(number, 1).name);
        let mut beings = Beings::default();
        beings.enter(CELLAR, &names.collect());
        for number in 0..8 {
            assert!(beings.sets_out(named(number, 200 + number)));
        }
        assert!(!beings.sets_out(named(8, 207)));
        assert!(beings.sets_out(named(9, 100)));
        assert_eq!(beings.on_the_way().len(), MOST_ON_THE_WAY);
        assert!(!beings.is_absent("mare_7", CELLAR));
        assert!(beings.is_absent("mare_9", CELLAR));
    }

    #[test]
    fn stepping_to_and_fro_through_a_door_gains_one_head_start_and_no_more() {
        let mut beings = beings();
        let near = way(400, 390);
        let sets_out = |beings: &mut Beings| {
            assert!(beings.follows("mare", ATTIC, Mode::Hunt, &near));
            beings.on_the_way()[0].ticks_left
        };
        assert_eq!(sets_out(&mut beings), 180);
        for _ in 0..5 {
            beings.tick();
            beings.turns_back("mare").unwrap();
            assert_eq!(sets_out(&mut beings), 62);
        }
        beings.turns_back("mare").unwrap();
        for _ in 1..HEAD_START_COMES_BACK_TICKS {
            beings.tick();
        }
        assert_eq!(sets_out(&mut beings), 62);
        beings.turns_back("mare").unwrap();
        for _ in 0..HEAD_START_COMES_BACK_TICKS {
            beings.tick();
        }
        assert_eq!(sets_out(&mut beings), 180);
    }

    #[test]
    fn without_a_head_start_the_door_is_still_heard_before_it_comes() {
        let mut beings = beings();
        let beside = way(0, 390);
        assert!(beings.follows("mare", ATTIC, Mode::Hunt, &beside));
        beings.turns_back("mare").unwrap();
        assert!(beings.follows("mare", ATTIC, Mode::Hunt, &beside));
        beings.tick();
        assert!(beings.on_the_way()[0].opens_the_door());
    }

    #[test]
    fn nobody_unknown_sets_out_and_nobody_changes_no_hash() {
        assert!(!Beings::default().sets_out(mare(5)));
        let mut hasher = StateHasher::new();
        let before = hasher.finish();
        Beings::default().hash_into(&mut hasher);
        assert_eq!(hasher.finish(), before);
        beings().hash_into(&mut hasher);
        assert_ne!(hasher.finish(), before);
    }
}
