use serde::{Deserialize, Serialize};
use tickora_core::hash::StateHasher;
use tickora_script::Thing;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub object: Thing,
    pub event: String,
    pub who: Option<Thing>,
}

pub(crate) fn name_of(thing: &Thing) -> String {
    match thing {
        Thing::Level => "level".to_string(),
        Thing::Player => "the player".to_string(),
        Thing::Object(id) => id.clone(),
    }
}

pub(crate) fn hash_text(hasher: &mut StateHasher, text: &str) {
    hasher.write_len_prefixed(text.as_bytes());
}

pub(crate) fn hash_thing(hasher: &mut StateHasher, thing: Option<&Thing>) {
    match thing {
        None => hasher.write_u8(0),
        Some(Thing::Level) => hasher.write_u8(1),
        Some(Thing::Player) => hasher.write_u8(2),
        Some(Thing::Object(id)) => {
            hasher.write_u8(3);
            hash_text(hasher, id);
        }
    }
}

impl Event {
    pub(crate) fn hash_into(&self, hasher: &mut StateHasher) {
        hash_thing(hasher, Some(&self.object));
        hash_text(hasher, &self.event);
        hash_thing(hasher, self.who.as_ref());
    }
}
