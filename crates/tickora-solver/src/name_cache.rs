use crate::constants::NULL_NAME;
use std::collections::HashMap;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct NameEntry {
    pub hash: u32,
    pub length: i32,
    pub name: String,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(from = "Vec<NameEntry>", into = "Vec<NameEntry>")]
pub struct NameCache {
    pub entries: Vec<NameEntry>,
    pub map: HashMap<u32, i32>,
}

impl From<Vec<NameEntry>> for NameCache {
    fn from(entries: Vec<NameEntry>) -> NameCache {
        let map = (0..)
            .zip(&entries)
            .map(|(index, entry)| (entry.hash, index))
            .collect();
        NameCache { entries, map }
    }
}

impl From<NameCache> for Vec<NameEntry> {
    fn from(names: NameCache) -> Vec<NameEntry> {
        names.entries
    }
}

impl NameCache {
    pub fn new() -> NameCache {
        NameCache {
            entries: Vec::new(),
            map: HashMap::new(),
        }
    }

    pub const NULL: u32 = NULL_NAME;

    pub fn hash32(data: &[u8]) -> u32 {
        const FNV32_OFFSET_BASIS: u32 = 0x811c_9dc5;
        const FNV32_PRIME: u32 = 0x0100_0193;

        let mut h = FNV32_OFFSET_BASIS;
        for &b in data {
            h ^= b as u32;
            h = h.wrapping_mul(FNV32_PRIME);
        }

        h ^= h >> 16;
        h = h.wrapping_mul(0x85eb_ca6b);
        h ^= h >> 13;
        h = h.wrapping_mul(0xc2b2_ae35);
        h ^= h >> 16;
        h
    }

    pub fn add_name(&mut self, name: &str) -> u32 {
        if name.is_empty() {
            return NULL_NAME;
        }

        let mut id = Self::hash32(name.as_bytes());
        if id == 0 {
            id = 1;
        }

        if self.map.contains_key(&id) {
            return id;
        }

        let index = self.entries.len() as i32;
        self.entries.push(NameEntry {
            hash: id,
            length: name.len() as i32,
            name: name.to_string(),
        });
        self.map.insert(id, index);
        id
    }

    pub fn find_name(&self, id: u32) -> Option<&str> {
        let index = *self.map.get(&id)?;
        Some(&self.entries[index as usize].name)
    }

    pub fn find_name_with_default<'a>(&'a self, id: u32, def: &'a str) -> &'a str {
        self.find_name(id).unwrap_or(def)
    }
}
