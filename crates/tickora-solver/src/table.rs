use crate::constants::{CHILD_MASK, SHAPE_MASK, SHAPE_POWER};
use crate::core::round_up_power_of2;

#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
#[repr(C)]
pub struct SetItem {
    pub key: u64,
    pub hash: u32,
}

pub fn shape_pair_key(s1: i32, s2: i32, c: i32) -> u64 {
    if s1 < s2 {
        ((SHAPE_MASK & s1 as u64) << (64 - SHAPE_POWER))
            | ((SHAPE_MASK & s2 as u64) << (64 - 2 * SHAPE_POWER))
            | (CHILD_MASK & c as u64)
    } else {
        ((SHAPE_MASK & s2 as u64) << (64 - SHAPE_POWER))
            | ((SHAPE_MASK & s1 as u64) << (64 - 2 * SHAPE_POWER))
            | (CHILD_MASK & c as u64)
    }
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct HashSet {
    pub(crate) items: Vec<SetItem>,
    pub(crate) count: u32,
}

#[inline]
pub fn key_hash(key: u64) -> u32 {
    let mut h = key;
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51afd7ed558ccd);
    h ^= h >> 33;
    h = h.wrapping_mul(0xc4ceb9fe1a85ec53);
    h ^= h >> 33;
    h as u32
}

impl HashSet {
    pub fn new(capacity: i32) -> HashSet {
        let capacity = if capacity > 16 {
            round_up_power_of2(capacity)
        } else {
            16
        };

        HashSet {
            items: vec![SetItem::default(); capacity as usize],
            count: 0,
        }
    }

    pub fn destroy(&mut self) {
        self.items = Vec::new();
        self.count = 0;
    }

    pub fn clear(&mut self) {
        self.count = 0;
        self.items
            .iter_mut()
            .for_each(|slot| *slot = SetItem::default());
    }

    pub fn count(&self) -> i32 {
        self.count as i32
    }

    pub fn capacity(&self) -> i32 {
        self.items.len() as i32
    }

    pub fn bytes(&self) -> i32 {
        self.items.len() as i32 * core::mem::size_of::<SetItem>() as i32
    }

    fn cap(&self) -> u32 {
        self.items.len() as u32
    }

    fn find_slot(&self, key: u64, hash: u32) -> usize {
        let capacity = self.cap();
        let mut index = hash & (capacity - 1);
        while self.items[index as usize].hash != 0 && self.items[index as usize].key != key {
            index = (index + 1) & (capacity - 1);
        }
        index as usize
    }

    fn add_key_have_capacity(&mut self, key: u64, hash: u32) {
        let index = self.find_slot(key, hash);
        debug_assert!(self.items[index].hash == 0);
        self.items[index].key = key;
        self.items[index].hash = hash;
        self.count += 1;
    }

    fn grow_table(&mut self) {
        let old_count = self.count;
        let old_items = core::mem::take(&mut self.items);

        self.count = 0;
        self.items = vec![SetItem::default(); 2 * old_items.len()];

        for item in &old_items {
            if item.hash == 0 {
                continue;
            }

            self.add_key_have_capacity(item.key, item.hash);
        }

        debug_assert!(self.count == old_count);
    }

    pub fn contains_key(&self, key: u64) -> bool {
        debug_assert!(key != 0);
        let hash = key_hash(key);
        let index = self.find_slot(key, hash);
        self.items[index].key == key
    }

    pub fn contains_hashed_key(&self, key: u64, hash: u32) -> bool {
        debug_assert!(key != 0);
        debug_assert!(hash == key_hash(key));
        let index = self.find_slot(key, hash);
        self.items[index].key == key
    }

    pub fn add_key(&mut self, key: u64) -> bool {
        debug_assert!(key != 0);

        let hash = key_hash(key);
        debug_assert!(hash != 0);

        let index = self.find_slot(key, hash);
        if self.items[index].hash != 0 {
            debug_assert!(self.items[index].hash == hash && self.items[index].key == key);
            return true;
        }

        if 2 * self.count >= self.cap() {
            self.grow_table();
        }

        self.add_key_have_capacity(key, hash);
        false
    }

    pub fn remove_key(&mut self, key: u64) -> bool {
        let hash = key_hash(key);
        let mut i = self.find_slot(key, hash);
        if self.items[i].hash == 0 {
            return false;
        }

        self.items[i].key = 0;
        self.items[i].hash = 0;

        debug_assert!(self.count > 0);
        self.count -= 1;

        let capacity = self.cap() as usize;
        let mut j = i;
        loop {
            j = (j + 1) & (capacity - 1);
            if self.items[j].hash == 0 {
                break;
            }

            let k = (self.items[j].hash as usize) & (capacity - 1);

            if i <= j {
                if i < k && k <= j {
                    continue;
                }
            } else if i < k || k <= j {
                continue;
            }

            self.items[i] = self.items[j];

            self.items[j].key = 0;
            self.items[j].hash = 0;

            i = j;
        }

        true
    }
}
