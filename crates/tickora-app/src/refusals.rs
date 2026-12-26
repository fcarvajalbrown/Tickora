use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(1);
const LONGEST_STEP: Duration = Duration::from_millis(100);
const NOTED_EVERY: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Tell,
    Note,
    Wait,
    GiveUp,
}

#[derive(Debug, Default)]
pub struct Refusals {
    lasted: Duration,
    last: Option<Instant>,
    noted: Option<Instant>,
}

impl Refusals {
    pub fn accepted(&mut self) {
        self.last = None;
        self.lasted = Duration::ZERO;
    }

    pub fn refused(&mut self, now: Instant) -> Answer {
        if let Some(last) = self.last {
            self.lasted += now.saturating_duration_since(last).min(LONGEST_STEP);
        }
        self.last = Some(now);
        if self.lasted >= PATIENCE {
            return Answer::GiveUp;
        }
        let since = self
            .noted
            .map(|noted| now.saturating_duration_since(noted) >= NOTED_EVERY);
        match since {
            Some(false) => Answer::Wait,
            told => {
                self.noted = Some(now);
                if told.is_none() {
                    Answer::Tell
                } else {
                    Answer::Note
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(20);

    #[test]
    fn one_refused_picture_is_told_once_and_the_game_goes_on() {
        let mut refusals = Refusals::default();
        let start = Instant::now();
        assert_eq!(refusals.refused(start), Answer::Tell);
        for frame in 1..500 {
            let now = start + FRAME * frame;
            if frame % 2 == 0 {
                let answer = refusals.refused(now);
                let due = frame % 50 == 0;
                assert_eq!(answer, if due { Answer::Note } else { Answer::Wait });
            } else {
                refusals.accepted();
            }
        }
    }

    #[test]
    fn a_whole_second_of_refused_pictures_ends_the_game() {
        let mut refusals = Refusals::default();
        let start = Instant::now();
        let ends =
            (0..100).find(|frame| refusals.refused(start + FRAME * *frame) == Answer::GiveUp);
        assert_eq!(ends, Some(50));
    }

    #[test]
    fn a_pause_between_two_refused_pictures_is_not_a_second_of_them() {
        let mut refusals = Refusals::default();
        let start = Instant::now();
        refusals.refused(start);
        let later = start + Duration::from_secs(60);
        assert_eq!(refusals.refused(later), Answer::Note);
    }
}
