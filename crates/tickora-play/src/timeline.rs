use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::hash::StateHasher;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Timeline {
    pub clock: u32,
}

impl Timeline {
    pub fn step<T: Copy>(&mut self, script: &[(u32, T)]) -> Option<T> {
        let now = self.clock;
        self.clock = self.clock.saturating_add(1);
        script
            .iter()
            .find(|(at, _)| *at == now)
            .map(|(_, cue)| *cue)
    }

    pub fn since(&self, at: u32) -> Option<u32> {
        self.clock.checked_sub(at.checked_add(1)?)
    }

    pub fn is_over<T>(&self, script: &[(u32, T)]) -> bool {
        script.iter().all(|(at, _)| self.clock > *at)
    }
}

impl Component for Timeline {
    const NAME: &'static str = "timeline";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.clock);
    }

    fn fields(&self) -> Fields {
        vec![("clock", FieldValue::Int(i64::from(self.clock)))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_cue_comes_once_at_its_tick() {
        let script = [(0, 'a'), (2, 'b'), (3, 'c')];
        let mut line = Timeline::default();
        assert_eq!(line.since(0), None);
        let heard: Vec<Option<char>> = (0..5).map(|_| line.step(&script)).collect();
        assert_eq!(heard, [Some('a'), None, Some('b'), Some('c'), None]);
        assert!(line.is_over(&script));
        assert_eq!(
            (line.since(3), line.since(4), line.since(5)),
            (Some(1), Some(0), None)
        );
        assert_eq!(line.since(u32::MAX), None);
    }
}
