use std::time::{Duration, Instant};

pub const PATIENCE: Duration = Duration::from_secs(30);
pub const FIRST_WAIT: Duration = Duration::from_millis(250);
pub const LONGEST_WAIT: Duration = Duration::from_secs(4);
pub const LONGEST_STEP: Duration = Duration::from_secs(8);
pub const SHORT_TIME: Duration = Duration::from_secs(60);
pub const MOST_LOSSES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    TryAgain,
    GiveUp,
}

#[derive(Debug, Default)]
pub struct Comeback {
    losses: Vec<Instant>,
    wait: Duration,
    due: Option<Instant>,
    counted: Option<Instant>,
    away: Duration,
}

impl Comeback {
    pub fn lost(&mut self, now: Instant) -> Verdict {
        self.losses
            .retain(|loss| now.saturating_duration_since(*loss) < SHORT_TIME);
        self.losses.push(now);
        self.away = Duration::ZERO;
        self.counted = Some(now);
        self.wait = FIRST_WAIT;
        self.due = Some(now + FIRST_WAIT);
        if self.losses.len() > MOST_LOSSES {
            Verdict::GiveUp
        } else {
            Verdict::TryAgain
        }
    }

    pub fn is_due(&self, now: Instant) -> bool {
        self.due.is_some_and(|due| now >= due)
    }

    pub fn failed(&mut self, now: Instant) -> Verdict {
        self.count(now);
        if self.away >= PATIENCE {
            return Verdict::GiveUp;
        }
        self.wait = (self.wait * 2).min(LONGEST_WAIT);
        self.due = Some(now + self.wait.min(PATIENCE - self.away));
        Verdict::TryAgain
    }

    pub fn returned(&mut self, now: Instant) -> Duration {
        self.count(now);
        self.due = None;
        self.counted = None;
        self.away
    }

    fn count(&mut self, now: Instant) {
        if let Some(counted) = self.counted.replace(now) {
            self.away += now.saturating_duration_since(counted).min(LONGEST_STEP);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOK: Duration = Duration::from_millis(10);

    fn tries_of_a_card_that_stays_away(comeback: &mut Comeback, start: Instant) -> Vec<Duration> {
        assert_eq!(comeback.lost(start), Verdict::TryAgain);
        let mut tries = Vec::new();
        for look in 0..10_000 {
            let now = start + LOOK * look;
            if !comeback.is_due(now) {
                continue;
            }
            tries.push(now - start);
            if comeback.failed(now) == Verdict::GiveUp {
                return tries;
            }
        }
        panic!("it never gave up: {tries:?}");
    }

    #[test]
    fn the_waits_grow_and_end_after_thirty_seconds() {
        let tries = tries_of_a_card_that_stays_away(&mut Comeback::default(), Instant::now());
        assert_eq!(tries[0], FIRST_WAIT);
        assert_eq!(tries.last(), Some(&PATIENCE));
        let waits: Vec<Duration> = tries.windows(2).map(|pair| pair[1] - pair[0]).collect();
        let (_, before_the_last) = waits.split_last().unwrap();
        assert!(before_the_last.is_sorted(), "{waits:?}");
        assert!(waits.iter().all(|wait| *wait <= LONGEST_WAIT), "{waits:?}");
        assert!((8..=15).contains(&tries.len()), "{tries:?}");
    }

    #[test]
    fn nothing_is_tried_before_a_loss_or_after_a_return() {
        let start = Instant::now();
        let mut comeback = Comeback::default();
        assert!(!comeback.is_due(start + PATIENCE));
        comeback.lost(start);
        assert!(!comeback.is_due(start));
        assert!(comeback.is_due(start + FIRST_WAIT));
        assert_eq!(comeback.returned(start + FIRST_WAIT), FIRST_WAIT);
        assert!(!comeback.is_due(start + PATIENCE));
    }

    #[test]
    fn a_card_lost_again_and_again_in_a_short_time_is_given_up() {
        let start = Instant::now();
        let mut comeback = Comeback::default();
        for loss in 0..MOST_LOSSES as u32 {
            let now = start + Duration::from_secs(5) * loss;
            assert_eq!(comeback.lost(now), Verdict::TryAgain);
            comeback.returned(now + FIRST_WAIT);
        }
        let next = start + Duration::from_secs(40);
        assert_eq!(comeback.lost(next), Verdict::GiveUp);
    }

    #[test]
    fn a_card_lost_now_and_then_always_returns() {
        let start = Instant::now();
        let mut comeback = Comeback::default();
        for loss in 0..50 {
            let now = start + Duration::from_secs(25) * loss;
            assert_eq!(comeback.lost(now), Verdict::TryAgain);
            comeback.returned(now + FIRST_WAIT);
        }
    }

    #[test]
    fn a_computer_that_slept_does_not_use_up_the_patience() {
        let start = Instant::now();
        let mut comeback = Comeback::default();
        comeback.lost(start);
        let woken = start + Duration::from_secs(7_200);
        assert!(comeback.is_due(woken));
        assert_eq!(comeback.failed(woken), Verdict::TryAgain);
    }

    #[test]
    fn a_second_loss_has_the_whole_patience_again() {
        let start = Instant::now();
        let mut comeback = Comeback::default();
        comeback.lost(start);
        comeback.failed(start + Duration::from_secs(7));
        comeback.returned(start + Duration::from_secs(14));
        let later = start + Duration::from_secs(100);
        let tries = tries_of_a_card_that_stays_away(&mut comeback, later);
        assert_eq!(tries.last(), Some(&PATIENCE));
    }
}
