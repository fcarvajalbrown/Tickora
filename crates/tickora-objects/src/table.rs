use std::collections::BTreeMap;

use tickora_core::hash::StateHasher;
use tickora_script::Kept;

use crate::events::{hash_text, hash_thing};

pub const MOST_ENTRIES: usize = 256;
pub const LONGEST_TEXT: usize = 200;

pub(crate) type Table = BTreeMap<String, Kept>;

pub(crate) fn set(table: &mut Table, name: &str, value: Kept) -> Result<(), String> {
    let is_long = |text: &str| text.chars().count() > LONGEST_TEXT;
    if is_long(name) || matches!(&value, Kept::Text(text) if is_long(text)) {
        return Err(format!(
            "the table keeps texts of up to {LONGEST_TEXT} letters"
        ));
    }
    if table.len() >= MOST_ENTRIES && !table.contains_key(name) {
        return Err(format!(
            "the table is full: it holds {MOST_ENTRIES} entries"
        ));
    }
    table.insert(name.to_string(), value);
    Ok(())
}

pub(crate) fn hash_into(table: &Table, hasher: &mut StateHasher) {
    hasher.write_u64(table.len() as u64);
    for (name, value) in table {
        hash_text(hasher, name);
        match value {
            Kept::Flag(flag) => {
                hasher.write_u8(0);
                hasher.write_bool(*flag);
            }
            Kept::Whole(whole) => {
                hasher.write_u8(1);
                hasher.write_i64(*whole);
            }
            Kept::Hundredths(count) => {
                hasher.write_u8(2);
                hasher.write_i64(*count);
            }
            Kept::Text(text) => {
                hasher.write_u8(3);
                hash_text(hasher, text);
            }
            Kept::Thing(thing) => {
                hasher.write_u8(4);
                hash_thing(hasher, Some(thing));
            }
        }
    }
}
