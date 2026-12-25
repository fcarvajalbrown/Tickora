#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Load {
    pub count: u32,
}

impl Load {
    pub fn is_empty(self) -> bool {
        self.count == 0
    }

    pub fn has_room(self, limit: u32) -> bool {
        self.count < limit
    }

    pub fn take(&mut self, wanted: u32, limit: u32) -> u32 {
        let taken = wanted.min(limit.saturating_sub(self.count));
        self.count += taken;
        taken
    }

    pub fn spend(&mut self) -> bool {
        let had = self.count > 0;
        self.count = self.count.saturating_sub(1);
        had
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_load_never_passes_its_limit_nor_goes_below_nothing() {
        let mut load = Load::default();
        assert!(load.is_empty() && !load.spend());
        assert_eq!(load.take(2, 3), 2);
        assert_eq!(load.take(2, 3), 1);
        assert!(!load.has_room(3));
        assert_eq!(load.take(1, 3), 0);
        assert!(load.spend() && load.has_room(3));
        assert_eq!(load.count, 2);
    }
}
