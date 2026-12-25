use tickora_core::hash::StateHasher;

use crate::game::{Game, Place};
use crate::options::Options;

pub(crate) fn check<G: Game>(place: Place) -> Result<(), String> {
    let Some(name) = place.start else {
        return Ok(());
    };
    let starts = G::starts(place.project);
    if starts.is_empty() {
        return Err(format!("{} has no starts to choose from", G::NAME));
    }
    if !starts.iter().any(|start| start == name) {
        return Err(format!(
            "{} has no start named {name:?}; it has {}",
            G::NAME,
            starts.join(", ")
        ));
    }
    if name.trim() != name || name.contains(char::is_control) {
        return Err(format!(
            "a start's name is one line with no space around it, got {name:?}"
        ));
    }
    Ok(())
}

pub(crate) fn fingerprint<G: Game>(place: Place) -> Option<u64> {
    let mut hasher = StateHasher::new();
    hasher.write_bytes(&G::level(place)?);
    Some(hasher.finish())
}

pub(crate) fn open<G: Game>(seed: u64, options: &Options) -> Result<G, String> {
    let place = options.place();
    let start = place.start;
    check::<G>(place)?;
    if place != Place::default() {
        G::sim_at(seed, place)?;
    }
    let mut game = G::new(seed, options);
    if start.is_some() && game.stage().start() != start {
        return Err(format!("{} did not start at {:?}", G::NAME, options.start));
    }
    game.stage_mut().built_from(fingerprint::<G>(place));
    Ok(game)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toy::{CELLAR, Toy};

    fn at(start: &str) -> Result<Toy, String> {
        let options = Options {
            start: Some(start.to_string()),
            ..Options::default()
        };
        open::<Toy>(1, &options)
    }

    #[test]
    fn a_named_start_builds_its_level_and_marks_the_session_with_it() {
        let mark = |text: &str| {
            CELLAR.set(text.to_string());
            let toy = at("cellar").unwrap();
            assert_eq!(toy.stage.sim().0, text.len());
            toy.stage.summary()
        };
        let (old, new) = (mark("####"), mark("#..#"));
        assert_eq!(old.start.as_deref(), Some("cellar"));
        assert_eq!(old.state_hash, new.state_hash);
        assert_ne!(old.level.unwrap(), new.level.unwrap());
        let plain = open::<Toy>(1, &Options::default()).ok().unwrap();
        let plain = plain.stage.summary();
        assert_eq!((plain.start, plain.level), (None, None));
    }

    #[test]
    fn a_start_that_cannot_be_used_is_an_error_in_words() {
        for (start, words) in [
            ("attic", "it has cellar, deaf"),
            ("torn", "torn is broken"),
            ("deaf", "did not start at"),
            (" odd", "one line"),
        ] {
            let error = at(start).err().unwrap();
            assert!(error.contains(words), "{start}: {error}");
        }
    }
}
