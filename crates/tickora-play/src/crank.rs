use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::hash::StateHasher;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrankTuning {
    pub turn_ticks: u32,
    pub clank_ticks: u32,
    pub pull_ticks: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Crank {
    pub turning: bool,
    pub turned: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CrankReport {
    pub clank: bool,
    pub pull: u32,
}

impl Crank {
    pub fn step(&mut self, tuning: &CrankTuning, turning: bool) -> CrankReport {
        self.turning = turning;
        if !turning {
            return CrankReport::default();
        }
        let clank = self.turned.is_multiple_of(tuning.clank_ticks);
        self.turned = self.turned.wrapping_add(1);
        CrankReport {
            clank,
            pull: u32::from(self.turned.is_multiple_of(tuning.pull_ticks)),
        }
    }

    pub fn part_of_a_turn(self, tuning: &CrankTuning) -> (u32, u32) {
        (self.turned % tuning.turn_ticks, tuning.turn_ticks)
    }
}

impl Component for Crank {
    const NAME: &'static str = "crank";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.turning);
        hasher.write_u32(self.turned);
    }

    fn fields(&self) -> Fields {
        vec![
            ("turning", FieldValue::Bool(self.turning)),
            ("turned", FieldValue::Int(i64::from(self.turned))),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TUNING: CrankTuning = CrankTuning {
        turn_ticks: 12,
        clank_ticks: 6,
        pull_ticks: 4,
    };

    #[test]
    fn it_clanks_and_pulls_only_while_turned_and_keeps_its_place_when_let_go() {
        let mut crank = Crank::default();
        assert_eq!(crank.step(&TUNING, false), CrankReport::default());
        let first: Vec<CrankReport> = (0..6).map(|_| crank.step(&TUNING, true)).collect();
        assert_eq!(first.iter().filter(|report| report.clank).count(), 1);
        assert_eq!(first.iter().map(|report| report.pull).sum::<u32>(), 1);
        for _ in 0..100 {
            assert_eq!(crank.step(&TUNING, false), CrankReport::default());
        }
        assert!(!crank.turning);
        assert_eq!(crank.part_of_a_turn(&TUNING), (6, 12));
        let second: Vec<CrankReport> = (0..6).map(|_| crank.step(&TUNING, true)).collect();
        assert!(second[0].clank && crank.turning);
        assert_eq!(second.iter().map(|report| report.pull).sum::<u32>(), 2);
        assert_eq!(crank.part_of_a_turn(&TUNING), (0, 12));
    }
}
