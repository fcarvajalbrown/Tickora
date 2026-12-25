use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::hash::StateHasher;

use crate::timeline::Timeline;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoistTuning {
    pub strokes: &'static [(u32, ())],
    pub travel_ticks: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Hoist {
    pub called: bool,
    pub signal: Timeline,
    pub travelled: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HoistReport {
    pub stroke: bool,
    pub arrived: bool,
}

impl Hoist {
    pub fn call(&mut self) -> bool {
        !std::mem::replace(&mut self.called, true)
    }

    pub fn has_arrived(&self, tuning: &HoistTuning) -> bool {
        self.travelled >= tuning.travel_ticks
    }

    pub fn is_travelling(&self, tuning: &HoistTuning) -> bool {
        self.called && self.signal.is_over(tuning.strokes) && !self.has_arrived(tuning)
    }

    pub fn has_moved(&self) -> bool {
        self.travelled > 0
    }

    pub fn haul(&mut self, tuning: &HoistTuning, ticks: u32) -> HoistReport {
        let waiting = !self.has_arrived(tuning);
        self.travelled = self
            .travelled
            .saturating_add(ticks)
            .min(tuning.travel_ticks);
        HoistReport {
            stroke: false,
            arrived: waiting && self.has_arrived(tuning),
        }
    }

    pub fn step(&mut self, tuning: &HoistTuning, powered: bool) -> HoistReport {
        if !self.called || self.has_arrived(tuning) {
            return HoistReport::default();
        }
        if !self.signal.is_over(tuning.strokes) {
            return HoistReport {
                stroke: self.signal.step(tuning.strokes).is_some(),
                arrived: false,
            };
        }
        self.travelled += u32::from(powered);
        HoistReport {
            stroke: false,
            arrived: self.has_arrived(tuning),
        }
    }
}

impl Component for Hoist {
    const NAME: &'static str = "hoist";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.called);
        self.signal.hash_into(hasher);
        hasher.write_u32(self.travelled);
    }

    fn fields(&self) -> Fields {
        vec![
            ("called", FieldValue::Bool(self.called)),
            ("signal", FieldValue::Int(i64::from(self.signal.clock))),
            ("travelled", FieldValue::Int(i64::from(self.travelled))),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TUNING: HoistTuning = HoistTuning {
        strokes: &[(0, ()), (4, ()), (6, ()), (8, ())],
        travel_ticks: 5,
    };

    #[test]
    fn it_signals_then_travels_only_with_power_and_stays_once_arrived() {
        let mut hoist = Hoist::default();
        assert_eq!(hoist.step(&TUNING, true), HoistReport::default());
        assert!(hoist.call());
        assert!(!hoist.call());
        let strokes: Vec<usize> = (0..9)
            .filter(|_| hoist.step(&TUNING, true).stroke)
            .collect();
        assert_eq!(strokes, [0, 4, 6, 8]);
        assert!(hoist.is_travelling(&TUNING));
        for powered in [true, false, false, true, true, true] {
            assert!(!hoist.step(&TUNING, powered).arrived);
        }
        assert_eq!(hoist.travelled, 4);
        assert!(hoist.step(&TUNING, true).arrived);
        assert!(hoist.has_arrived(&TUNING) && !hoist.is_travelling(&TUNING));
        assert_eq!(hoist.step(&TUNING, false), HoistReport::default());
        assert!(hoist.has_arrived(&TUNING));
    }

    #[test]
    fn it_can_be_hauled_without_a_call_or_power_and_the_motor_goes_on_from_there() {
        let mut hoist = Hoist::default();
        assert!(!hoist.has_moved());
        assert!(!hoist.haul(&TUNING, 3).arrived);
        assert!(hoist.has_moved() && !hoist.called);
        assert_eq!(hoist.step(&TUNING, true), HoistReport::default());
        let mut hauled = hoist;
        assert!(hauled.haul(&TUNING, 9).arrived);
        assert_eq!(hauled.travelled, TUNING.travel_ticks);
        assert!(!hauled.haul(&TUNING, 1).arrived);
        hoist.call();
        let arrived = (0..20).find(|_| hoist.step(&TUNING, true).arrived).unwrap();
        assert_eq!(arrived, 10);
    }
}
