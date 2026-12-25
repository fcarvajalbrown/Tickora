use super::{HullData, clone_hull, compare_hull_data, destroy_hull, hash_hull_data};
use std::sync::Arc;

#[derive(Debug, Default)]
pub struct HullDatabase {
    entries: Vec<Arc<HullData>>,
}

impl HullDatabase {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    fn find(&self, src: &HullData) -> Option<Arc<HullData>> {
        let h = hash_hull_data(src);
        for entry in &self.entries {
            if hash_hull_data(entry) == h && compare_hull_data(entry, src) {
                return Some(Arc::clone(entry));
            }
        }
        None
    }

    pub fn add(&mut self, src: &HullData) -> Arc<HullData> {
        if let Some(existing) = self.find(src) {
            return existing;
        }

        let owned = clone_hull(src).expect("valid hull");
        let rc = Arc::new(owned);
        self.entries.push(Arc::clone(&rc));
        rc
    }

    pub fn add_owned(&mut self, owned: HullData) -> Arc<HullData> {
        if let Some(existing) = self.find(&owned) {
            destroy_hull(owned);
            return existing;
        }

        let rc = Arc::new(owned);
        self.entries.push(Arc::clone(&rc));
        rc
    }

    pub fn release(&mut self, hull: &Arc<HullData>) {
        if Arc::strong_count(hull) == 2 {
            self.entries.retain(|e| !Arc::ptr_eq(e, hull));
        }
    }

    pub fn hulls(&self) -> &[Arc<HullData>] {
        &self.entries
    }

    pub fn of(hulls: Vec<HullData>) -> Self {
        Self {
            entries: hulls.into_iter().map(Arc::new).collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
}
