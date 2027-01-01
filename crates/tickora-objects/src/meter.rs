use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_play::mover::distance;
use tickora_project::{Going, Hundredths, Mark, Meter, Meters, Move, Then, While};

use crate::events::hash_text;
use crate::stages::Objects;
use crate::waiting::TICKS_PER_SECOND;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeterState {
    value: i64,
    used_marks: BTreeSet<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeterStates(BTreeMap<String, MeterState>);

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MeterProgress {
    value: i64,
    used: Vec<UsedMark>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct UsedMark {
    number: u32,
    at: i64,
    goes_up: bool,
}

fn parts(number: Hundredths) -> i64 {
    number.count() * TICKS_PER_SECOND
}

fn passed(mark: &Mark, before: i64, after: i64) -> bool {
    let at = parts(mark.at);
    match mark.going {
        Going::Up => before < at && after >= at,
        Going::Down => before > at && after <= at,
    }
}

impl MeterState {
    pub fn at_start(meter: &Meter) -> MeterState {
        MeterState {
            value: parts(meter.starts_at),
            used_marks: BTreeSet::new(),
        }
    }

    pub fn value(&self) -> Hundredths {
        let half = TICKS_PER_SECOND / 2;
        let size = (self.value.abs() + half) / TICKS_PER_SECOND;
        Hundredths::new(size * self.value.signum()).unwrap_or_default()
    }

    pub fn tick(&mut self, meter: &Meter, by_a_second: Hundredths) -> Vec<Then> {
        self.change(meter, by_a_second.count())
    }

    pub fn give(&mut self, meter: &Meter, by: Hundredths) -> Vec<Then> {
        self.change(meter, parts(by))
    }

    pub fn would_change(&self, meter: &Meter, by: Hundredths) -> bool {
        self.moved(meter, parts(by)) != self.value
    }

    fn moved(&self, meter: &Meter, by: i64) -> i64 {
        (self.value + by).clamp(parts(meter.from), parts(meter.to))
    }

    fn change(&mut self, meter: &Meter, by: i64) -> Vec<Then> {
        let before = self.value;
        self.value = self.moved(meter, by);
        let marks = meter.marks.iter().zip(0u32..);
        let mut reached: Vec<(&Mark, u32)> = marks
            .filter(|(mark, number)| {
                passed(mark, before, self.value) && !self.used_marks.contains(number)
            })
            .collect();
        reached.sort_by_key(|(mark, _)| (parts(mark.at) - before).abs());
        let once = reached.iter().filter(|(mark, _)| mark.once);
        self.used_marks.extend(once.map(|(_, number)| *number));
        let then = reached.into_iter().map(|(mark, _)| mark.then.clone());
        then.collect()
    }

    fn progress(&self, meter: &Meter) -> MeterProgress {
        let used = self.used_marks.iter().filter_map(|number| {
            let mark = meter.marks.get(*number as usize)?;
            Some(UsedMark {
                number: *number,
                at: mark.at.count(),
                goes_up: mark.going == Going::Up,
            })
        });
        MeterProgress {
            value: self.value,
            used: used.collect(),
        }
    }

    fn lay(&mut self, meter: &Meter, done: &MeterProgress) {
        self.value = done.value.clamp(parts(meter.from), parts(meter.to));
        let marks = meter.marks.iter().zip(0u32..);
        let used = marks.filter(|(mark, number)| {
            let is_it = |used: &UsedMark| used.at == mark.at.count() || used.number == *number;
            let goes_up = mark.going == Going::Up;
            let mut used = done.used.iter().filter(|used| used.goes_up == goes_up);
            mark.once && used.any(is_it)
        });
        self.used_marks = used.map(|(_, number)| number).collect();
    }

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_i64(self.value);
        hasher.write_u64(self.used_marks.len() as u64);
        for mark in &self.used_marks {
            hasher.write_u32(*mark);
        }
    }
}

impl MeterStates {
    pub fn at_start(meters: &Meters) -> MeterStates {
        let states = meters.iter();
        MeterStates(
            states
                .map(|(name, meter)| (name.clone(), MeterState::at_start(meter)))
                .collect(),
        )
    }

    pub fn fits(&self, meters: &Meters) -> bool {
        let known = meters.iter().map(|(name, _)| name);
        self.0.keys().eq(known)
    }

    pub(crate) fn progress(&self, meters: &Meters) -> BTreeMap<String, MeterProgress> {
        let known = meters.iter().filter_map(|(name, meter)| {
            let state = self.0.get(name)?;
            Some((name.clone(), state.progress(meter)))
        });
        known.collect()
    }

    pub(crate) fn lay(
        &mut self,
        meters: &Meters,
        done: &BTreeMap<String, MeterProgress>,
        told: &mut Vec<String>,
    ) {
        for (name, meter) in meters.iter() {
            if let (Some(state), Some(done)) = (self.0.get_mut(name), done.get(name)) {
                state.lay(meter, done);
            }
        }
        let gone = done.keys().filter(|name| !self.0.contains_key(*name));
        told.extend(gone.map(|name| format!("the meter {name} is gone")));
    }

    pub fn get(&self, name: &str) -> Option<&MeterState> {
        self.0.get(name)
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut MeterState> {
        self.0.get_mut(name)
    }
}

impl Component for MeterStates {
    const NAME: &'static str = "meters";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u64(self.0.len() as u64);
        for (name, state) in &self.0 {
            hash_text(hasher, name);
            state.hash_into(hasher);
        }
    }

    fn fields(&self) -> Fields {
        let shown = self.0.iter();
        let shown: Vec<String> = shown
            .map(|(name, state)| format!("{name} {}", state.value()))
            .collect();
        vec![("values", FieldValue::Text(shown.join(", ")))]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Doing {
    pub feet: Location,
    pub is_lit: bool,
    pub is_running: bool,
    pub lamp_is_on: bool,
    pub eye: Location,
}

impl Objects {
    fn holds(&self, world: &World, it: &Move, doing: &Doing) -> bool {
        match it.when {
            While::Always => true,
            While::InTheDark => !doing.is_lit,
            While::InTheLight => doing.is_lit,
            While::Running => doing.is_running,
            While::LampIsOn => doing.lamp_is_on,
            While::CreatureNear => {
                let within = it.within.to_fx();
                let mut creatures = self.creatures(world);
                creatures.any(|creature| distance(creature.at, doing.feet) <= within)
            }
            While::Hunted => self.is_hunted(world),
            While::InWater => self.is_in_water(world, doing.feet),
            While::UnderWater => self.is_in_water(world, doing.eye),
        }
    }

    pub fn move_meters(&mut self, world: &mut World, meters: &Meters, doing: &Doing) {
        if meters.is_empty() || self.stands_still() || self.has_ended() {
            return;
        }
        let mut reached = Vec::new();
        for (name, meter) in meters.iter() {
            let moves = meter.moves.iter();
            let by = moves
                .filter(|it| self.holds(world, it, doing))
                .map(|it| it.by.count())
                .sum();
            for (_, states) in world.query_mut::<MeterStates>() {
                if let Some(state) = states.get_mut(name) {
                    reached.extend(state.change(meter, by));
                }
            }
        }
        for then in reached {
            match then {
                Then::Ends(text) => self.end(false, &text),
                Then::Run(function) => self.run_next_tick(&function),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hundredths(count: i64) -> Hundredths {
        Hundredths::new(count).unwrap()
    }

    fn meter(marks: &[(i16, Going, bool)]) -> Meter {
        let mut meter = Meter::new("Air");
        meter.starts_at = Hundredths::whole(100);
        let marks = marks.iter().map(|(at, going, once)| Mark {
            at: Hundredths::whole(*at),
            going: *going,
            then: Then::Run(format!("at_{at}")),
            once: *once,
        });
        meter.marks = marks.collect();
        meter
    }

    fn ran(then: Vec<Then>) -> Vec<String> {
        let names = then.into_iter().map(|it| match it {
            Then::Run(name) | Then::Ends(name) => name,
        });
        names.collect()
    }

    #[test]
    fn a_hundredth_a_second_for_a_hundred_minutes_is_exactly_sixty() {
        let meter = meter(&[]);
        let mut state = MeterState::at_start(&meter);
        for _ in 0..100 * 60 * 60 {
            state.tick(&meter, hundredths(-1));
        }
        assert_eq!(state.value(), Hundredths::whole(40));
        assert_eq!(state.value, parts(Hundredths::whole(40)));
    }

    #[test]
    fn a_meter_stays_in_its_range_and_says_when_nothing_would_change() {
        let meter = meter(&[]);
        let mut state = MeterState::at_start(&meter);
        assert!(!state.would_change(&meter, Hundredths::whole(5)));
        assert!(state.would_change(&meter, Hundredths::whole(-5)));
        state.give(&meter, Hundredths::whole(-500));
        assert_eq!(state.value(), Hundredths::ZERO);
        state.give(&meter, Hundredths::whole(500));
        assert_eq!(state.value(), Hundredths::whole(100));
    }

    #[test]
    fn marks_are_told_once_for_each_passing_and_in_the_order_passed() {
        let down = Going::Down;
        let meter = meter(&[(20, down, false), (60, down, true), (60, Going::Up, false)]);
        let mut state = MeterState::at_start(&meter);
        let mut give = |by: i16| ran(state.give(&meter, Hundredths::whole(by)));
        assert_eq!(give(-90), ["at_60", "at_20"]);
        assert_eq!(give(-5), [""; 0]);
        assert_eq!(give(50), [""; 0]);
        assert_eq!(give(5), ["at_60"]);
        assert_eq!(give(5), [""; 0]);
        assert_eq!(give(-60), ["at_20"]);
    }

    #[test]
    fn a_value_that_starts_on_a_mark_has_not_reached_it() {
        let meter = meter(&[(100, Going::Up, false), (100, Going::Down, false)]);
        let mut state = MeterState::at_start(&meter);
        assert_eq!(state.tick(&meter, hundredths(-100)), []);
        assert_eq!(ran(state.tick(&meter, hundredths(100))), ["at_100"]);
    }
}
