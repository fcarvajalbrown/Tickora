use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::hash::StateHasher;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Charge {
    pub left: u32,
    pub most: u32,
}

impl Charge {
    pub fn new(left: u32, most: u32) -> Charge {
        Charge {
            left: left.min(most),
            most,
        }
    }

    pub fn full(most: u32) -> Charge {
        Charge { left: most, most }
    }

    pub fn is_empty(self) -> bool {
        self.left == 0
    }

    pub fn is_full(self) -> bool {
        self.left >= self.most
    }

    pub fn has_room_for(self, amount: u32) -> bool {
        amount <= self.most.saturating_sub(self.left)
    }

    pub fn drain(&mut self, amount: u32) -> bool {
        self.left = self.left.saturating_sub(amount);
        self.is_empty()
    }

    pub fn fill(&mut self, amount: u32) {
        self.left = self.left.saturating_add(amount).min(self.most);
    }

    pub fn fraction(self) -> (u32, u32) {
        (self.left, self.most)
    }

    pub fn stage(self, thresholds: &[u32]) -> usize {
        thresholds
            .iter()
            .filter(|threshold| self.left > **threshold)
            .count()
    }
}

impl Component for Charge {
    const NAME: &'static str = "charge";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.left);
        hasher.write_u32(self.most);
    }

    fn fields(&self) -> Fields {
        vec![
            ("left", FieldValue::Int(i64::from(self.left))),
            ("most", FieldValue::Int(i64::from(self.most))),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draining_reports_empty_and_filling_stops_at_the_top() {
        let mut charge = Charge::new(5, 10);
        assert!(!charge.drain(4));
        assert!(charge.drain(4));
        assert!(charge.is_empty());
        assert!(charge.has_room_for(10));
        assert!(!charge.has_room_for(11));
        charge.fill(u32::MAX);
        assert_eq!(charge.fraction(), (10, 10));
        assert!(charge.is_full());
        assert_eq!(Charge::new(12, 10), Charge::full(10));
    }

    #[test]
    fn the_stage_counts_the_thresholds_still_exceeded() {
        let stage = |left| Charge::new(left, 100).stage(&[10, 50]);
        assert_eq!([0, 10, 11, 50, 51, 100].map(stage), [0, 0, 1, 1, 2, 2]);
    }
}
