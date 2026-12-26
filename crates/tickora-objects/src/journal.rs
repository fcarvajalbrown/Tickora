use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::hash::StateHasher;

use crate::events::hash_text;

pub const MOST_PAGES: usize = 1_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageRead {
    pub level: String,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    pages: Vec<PageRead>,
}

impl Journal {
    pub fn pages(&self) -> &[PageRead] {
        &self.pages
    }

    pub fn keep(&mut self, level: &str, note: &str) {
        let page = PageRead {
            level: level.to_string(),
            note: note.to_string(),
        };
        if self.pages.len() < MOST_PAGES && !self.pages.contains(&page) {
            self.pages.push(page);
        }
    }
}

impl Component for Journal {
    const NAME: &'static str = "journal";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u64(self.pages.len() as u64);
        for page in &self.pages {
            hash_text(hasher, &page.level);
            hash_text(hasher, &page.note);
        }
    }

    fn fields(&self) -> Fields {
        let shown = self.pages.iter();
        let shown: Vec<String> = shown
            .map(|page| format!("{} {}", page.level, page.note))
            .collect();
        vec![("pages", FieldValue::Text(shown.join(", ")))]
    }
}

pub(crate) fn keep(world: &mut World, level: &str, note: &str) {
    for (_, journal) in world.query_mut::<Journal>() {
        journal.keep(level, note);
    }
}
