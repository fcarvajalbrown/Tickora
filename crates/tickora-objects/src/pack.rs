use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::hash::StateHasher;
use tickora_project::Items;

use crate::events::hash_text;

pub const MOST_PLACES: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    pub item: String,
    pub count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pack {
    rows: Vec<Held>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotMade {
    NoSuchPair,
    Lacks(String),
    NoRoom,
}

impl NotMade {
    pub fn text(&self) -> &'static str {
        match self {
            NotMade::NoSuchPair => "These do not go together.",
            NotMade::Lacks(_) => "Something is missing.",
            NotMade::NoRoom => "You cannot carry more.",
        }
    }
}

impl Pack {
    pub fn rows(&self) -> &[Held] {
        &self.rows
    }

    pub fn count_of(&self, item: &str) -> u32 {
        let rows = self.rows.iter().filter(|row| row.item == item);
        rows.map(|row| row.count).sum()
    }

    pub fn take(&mut self, items: &Items, item: &str, count: u32, places: usize) -> u32 {
        let Some(at_most) = items.get(item).map(|it| it.at_most.max(1)) else {
            return 0;
        };
        let mut left = count;
        for row in self.rows.iter_mut().filter(|row| row.item == item) {
            let fits = at_most.saturating_sub(row.count).min(left);
            row.count += fits;
            left -= fits;
        }
        while left > 0 && self.rows.len() < places.min(MOST_PLACES) {
            let fits = at_most.min(left);
            self.rows.push(Held {
                item: item.to_string(),
                count: fits,
            });
            left -= fits;
        }
        count - left
    }

    pub fn take_away(&mut self, item: &str, count: u32) -> u32 {
        let mut left = count;
        for row in self.rows.iter_mut().rev().filter(|row| row.item == item) {
            let gone = row.count.min(left);
            row.count -= gone;
            left -= gone;
        }
        self.rows.retain(|row| row.count > 0);
        count - left
    }

    pub fn combine(
        &mut self,
        items: &Items,
        one: &str,
        other: &str,
        places: usize,
    ) -> Result<String, NotMade> {
        let (result, pair) = items.made_of(one, other).ok_or(NotMade::NoSuchPair)?;
        for part in &pair.of {
            let wanted = pair.of.iter().filter(|it| *it == part).count() as u32;
            if self.count_of(part) < wanted {
                return Err(NotMade::Lacks(part.clone()));
            }
        }
        let mut after = self.clone();
        for part in pair.taken() {
            after.take_away(part, 1);
        }
        if after.take(items, result, 1, places) == 0 {
            return Err(NotMade::NoRoom);
        }
        *self = after;
        Ok(result.to_string())
    }
}

impl Component for Pack {
    const NAME: &'static str = "pack";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u64(self.rows.len() as u64);
        for row in &self.rows {
            hash_text(hasher, &row.item);
            hasher.write_u32(row.count);
        }
    }

    fn fields(&self) -> Fields {
        let shown = self.rows.iter();
        let shown: Vec<String> = shown
            .map(|row| format!("{} {}", row.count, row.item))
            .collect();
        vec![("rows", FieldValue::Text(shown.join(", ")))]
    }
}
