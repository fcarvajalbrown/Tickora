use std::collections::VecDeque;

pub const MOST_KEPT: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub tick: u64,
    pub object: String,
    pub event: Option<String>,
    pub function: Option<String>,
    pub what: String,
    pub is_mistake: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Trace(VecDeque<Entry>);

impl Trace {
    pub fn add(&mut self, entry: Entry) {
        if self.0.len() == MOST_KEPT {
            self.0.pop_front();
        }
        self.0.push_back(entry);
    }

    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.0.iter()
    }
}
