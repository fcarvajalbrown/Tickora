use crate::front::{CHECKPOINT, CHECKPOINT_BEFORE};
use crate::pacing::TICK_RATE;
use crate::saves::Older;

const QUICK_TICKS: u64 = 10 * TICK_RATE as u64;
const ENOUGH_DEATHS: u32 = 2;

#[derive(Clone, Copy, Debug)]
pub struct Further {
    older: Older,
    loaded_at: Option<u64>,
    quick_deaths: u32,
    is_offered: bool,
}

impl Default for Further {
    fn default() -> Self {
        Further {
            older: Older::ReplacedAndAlsoGone(CHECKPOINT_BEFORE),
            loaded_at: None,
            quick_deaths: 0,
            is_offered: false,
        }
    }
}

impl Further {
    pub fn is_offered(&self) -> bool {
        self.is_offered
    }

    pub fn older(&self) -> Older {
        self.older
    }

    pub fn began_anew(&mut self) {
        *self = Further::default();
    }

    pub fn loaded(&mut self, name: &str, tick: u64) {
        let is_the_last = name == CHECKPOINT;
        *self = Further {
            older: match name {
                CHECKPOINT => Older::KeptAs(CHECKPOINT_BEFORE),
                CHECKPOINT_BEFORE => Older::Replaced,
                _ => Older::ReplacedAndAlsoGone(CHECKPOINT_BEFORE),
            },
            loaded_at: is_the_last.then_some(tick),
            quick_deaths: if is_the_last { self.quick_deaths } else { 0 },
            is_offered: false,
        };
    }

    pub fn died(&mut self, tick: u64, can_go_back: impl FnOnce() -> bool) {
        let Some(loaded_at) = self.loaded_at.take() else {
            return;
        };
        if tick.saturating_sub(loaded_at) > QUICK_TICKS {
            self.quick_deaths = 0;
            return;
        }
        self.quick_deaths += 1;
        self.is_offered = self.quick_deaths >= ENOUGH_DEATHS && can_go_back();
    }

    pub fn wrote_a_checkpoint(&mut self) {
        *self = Further {
            older: Older::KeptAs(CHECKPOINT_BEFORE),
            ..Further::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::front::BY_HAND;

    fn dies_after(further: &mut Further, ticks: u64) -> bool {
        further.loaded(CHECKPOINT, 1_000);
        assert!(!further.is_offered());
        further.died(1_000 + ticks, || true);
        further.is_offered()
    }

    #[test]
    fn two_deaths_within_ten_seconds_of_the_same_checkpoint_offer_the_one_before() {
        let mut further = Further::default();
        further.died(5, || true);
        further.died(6, || true);
        assert!(!further.is_offered());
        assert!(!dies_after(&mut further, 600));
        assert!(dies_after(&mut further, 600));
        further.died(1_700, || false);
        assert!(further.is_offered());
        assert!(dies_after(&mut further, 1));
        assert!(!dies_after(&mut further, 601));
        assert!(!dies_after(&mut further, 1));
        further.loaded(CHECKPOINT, 1_000);
        further.died(1_001, || false);
        assert!(!further.is_offered());
    }

    #[test]
    fn another_save_a_new_checkpoint_and_a_new_game_begin_the_count_again() {
        let breaks: [fn(&mut Further); 4] = [
            |further| further.loaded(BY_HAND, 1_000),
            |further| further.loaded(CHECKPOINT_BEFORE, 1_000),
            Further::wrote_a_checkpoint,
            Further::began_anew,
        ];
        for between in breaks {
            let mut further = Further::default();
            assert!(!dies_after(&mut further, 1));
            between(&mut further);
            assert!(!dies_after(&mut further, 1));
            assert!(dies_after(&mut further, 1));
        }
    }

    #[test]
    fn the_checkpoint_he_went_back_to_stays_the_one_before_until_the_next_but_one() {
        let kept = Older::KeptAs(CHECKPOINT_BEFORE);
        let mut further = Further::default();
        let of_another_game = Older::ReplacedAndAlsoGone(CHECKPOINT_BEFORE);
        assert_eq!(further.older(), of_another_game);
        further.wrote_a_checkpoint();
        assert_eq!(further.older(), kept);
        further.loaded(CHECKPOINT_BEFORE, 1_000);
        assert_eq!(further.older(), Older::Replaced);
        further.wrote_a_checkpoint();
        assert_eq!(further.older(), kept);
        further.loaded(CHECKPOINT, 1_000);
        assert_eq!(further.older(), kept);
        further.began_anew();
        assert_eq!(further.older(), of_another_game);
    }

    #[test]
    fn after_a_save_by_hand_or_a_new_start_only_the_checkpoint_he_loaded_is_trusted() {
        let kept = Older::KeptAs(CHECKPOINT_BEFORE);
        let of_another_game = Older::ReplacedAndAlsoGone(CHECKPOINT_BEFORE);
        let mut just_started = Further::default();
        assert_eq!(just_started.older(), of_another_game);
        just_started.loaded(CHECKPOINT, 1_000);
        assert_eq!(just_started.older(), kept);

        let mut in_a_game = Further::default();
        in_a_game.wrote_a_checkpoint();
        for mut further in [Further::default(), in_a_game] {
            further.loaded(BY_HAND, 1_000);
            assert_eq!(further.older(), of_another_game);
            further.wrote_a_checkpoint();
            assert_eq!(further.older(), kept);
        }
    }
}
