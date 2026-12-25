use std::fmt;

use tickora_core::rng::Rng;

const RANDOM_CHARACTERS: &[u8] = b"23456789abcdefghjkmnpqrstuvwxyz";
const RANDOM_LENGTH: usize = 4;
const TRIES_BEFORE_LONGER: usize = 16;
const LONGEST: usize = 80;
pub const LEVEL: &str = "level";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectId(String);

impl ObjectId {
    pub fn new(text: &str) -> Result<ObjectId, String> {
        if text == LEVEL {
            return Err(format!(
                "{text:?} is not an id for an object: it means the level"
            ));
        }
        let known = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-".contains(c);
        let starts_well = text.starts_with(|c: char| c.is_ascii_lowercase());
        if starts_well && text.len() <= LONGEST && text.chars().all(known) {
            Ok(ObjectId(text.to_string()))
        } else {
            Err(format!(
                "{text:?} is not an id; an id starts with a small letter and holds up to {LONGEST} small letters, digits, _ and -"
            ))
        }
    }

    pub fn fresh(kind: &str, rng: &mut Rng, taken: impl Fn(&ObjectId) -> bool) -> ObjectId {
        let mut tries = 0;
        loop {
            let length = RANDOM_LENGTH + tries / TRIES_BEFORE_LONGER;
            let mut text = format!("{kind}-");
            for _ in 0..length {
                let pick = rng.below(RANDOM_CHARACTERS.len() as u32) as usize;
                text.push(char::from(RANDOM_CHARACTERS[pick]));
            }
            let id = ObjectId(text);
            if !taken(&id) {
                return id;
            }
            tries += 1;
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_id_is_the_kind_and_four_characters_that_nobody_has() {
        let mut rng = Rng::from_seed(3);
        let first = ObjectId::fresh("point_light", &mut rng, |_| false);
        assert_eq!(first.as_str().len(), "point_light-".len() + RANDOM_LENGTH);
        assert_eq!(ObjectId::new(first.as_str()), Ok(first.clone()));
        let again = ObjectId::fresh("point_light", &mut Rng::from_seed(3), |id| *id == first);
        assert_ne!(again, first);
    }

    #[test]
    fn a_full_shelf_of_short_ids_gives_a_longer_one() {
        let short = "mesh-".len() + RANDOM_LENGTH;
        let id = ObjectId::fresh("mesh", &mut Rng::from_seed(1), |id| {
            id.as_str().len() == short
        });
        assert_eq!(id.as_str().len(), short + 1);
    }

    #[test]
    fn ids_that_would_sort_or_read_badly_are_refused() {
        let long = "a".repeat(LONGEST + 1);
        for bad in [
            "",
            "Lamp-k3f9",
            "lamp k3f9",
            "-lamp",
            "9lamp",
            "lámpara",
            LEVEL,
            &long,
        ] {
            assert!(ObjectId::new(bad).is_err(), "{bad:?}");
        }
    }
}
