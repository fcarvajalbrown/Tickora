use std::time::{Duration, Instant};

pub const FIRST_WAIT: Duration = Duration::from_millis(500);
pub const LONGEST_WAIT: Duration = Duration::from_secs(8);

pub trait Link {
    fn failure(&self) -> Option<&str>;
}

#[derive(Debug, PartialEq)]
pub enum Change<L> {
    Lost(L),
    Returned,
}

#[derive(Debug)]
pub struct Lifeline<L> {
    link: Option<L>,
    wait: Duration,
    due: Instant,
    since: Instant,
}

impl<L: Link> Lifeline<L> {
    pub fn new(link: L, now: Instant) -> Self {
        Lifeline {
            link: Some(link),
            wait: FIRST_WAIT,
            due: now,
            since: now,
        }
    }

    pub fn link(&self) -> Option<&L> {
        self.link.as_ref()
    }

    pub fn link_mut(&mut self) -> Option<&mut L> {
        self.link.as_mut()
    }

    pub fn mend(
        &mut self,
        now: Instant,
        open: impl FnOnce() -> Result<L, String>,
    ) -> Option<Change<L>> {
        if let Some(link) = &self.link {
            link.failure()?;
            if now.saturating_duration_since(self.since) >= LONGEST_WAIT {
                self.wait = FIRST_WAIT;
            }
            self.due = now + self.wait;
            return self.link.take().map(Change::Lost);
        }
        if now < self.due {
            return None;
        }
        self.wait = (self.wait * 2).min(LONGEST_WAIT);
        match open() {
            Ok(link) => {
                self.link = Some(link);
                self.since = now;
                Some(Change::Returned)
            }
            Err(_) => {
                self.due = now + self.wait;
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(20);

    #[derive(Debug, Default, PartialEq)]
    struct Toy {
        broke: Option<String>,
    }

    impl Link for Toy {
        fn failure(&self) -> Option<&str> {
            self.broke.as_deref()
        }
    }

    struct Bench {
        line: Lifeline<Toy>,
        began: Instant,
        passed: Duration,
        is_there: bool,
        tried: Vec<Duration>,
        lost: usize,
        returned: usize,
    }

    impl Bench {
        fn new() -> Self {
            let began = Instant::now();
            Bench {
                line: Lifeline::new(Toy::default(), began),
                began,
                passed: Duration::ZERO,
                is_there: false,
                tried: Vec::new(),
                lost: 0,
                returned: 0,
            }
        }

        fn run(&mut self, time: Duration) {
            let end = self.passed + time;
            while self.passed < end {
                self.passed += FRAME;
                let (passed, is_there) = (self.passed, self.is_there);
                let tried = &mut self.tried;
                let change = self.line.mend(self.began + passed, || {
                    tried.push(passed);
                    is_there
                        .then(Toy::default)
                        .ok_or_else(|| "no output device".to_string())
                });
                match change {
                    Some(Change::Lost(_)) => self.lost += 1,
                    Some(Change::Returned) => self.returned += 1,
                    None => {}
                }
            }
        }

        fn run_until(&mut self, is_reached: impl Fn(&Lifeline<Toy>) -> bool) {
            let limit = self.passed + LONGEST_WAIT * 2;
            while !is_reached(&self.line) {
                assert!(self.passed < limit, "still waiting after {:?}", self.passed);
                self.run(FRAME);
            }
        }

        fn pull_out(&mut self) {
            self.line.link_mut().expect("a link").broke = Some("gone".to_string());
        }

        fn waits(&self) -> Vec<u128> {
            self.tried
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).as_millis())
                .collect()
        }
    }

    #[test]
    fn a_sound_link_is_left_alone() {
        let mut bench = Bench::new();
        bench.run(Duration::from_secs(60));
        assert_eq!((bench.tried.len(), bench.lost, bench.returned), (0, 0, 0));
        assert!(bench.line.link().is_some());
    }

    #[test]
    fn a_lost_link_is_opened_again_after_a_short_wait() {
        let mut bench = Bench::new();
        bench.run(Duration::from_secs(1));
        bench.pull_out();
        bench.is_there = true;
        bench.run(Duration::from_secs(60));
        assert_eq!((bench.lost, bench.returned), (1, 1));
        assert_eq!(bench.tried, [Duration::from_secs(1) + FRAME + FIRST_WAIT]);
        assert_eq!(bench.line.link(), Some(&Toy::default()));
    }

    #[test]
    fn the_waits_grow_up_to_a_longest_one_and_go_on() {
        let mut bench = Bench::new();
        bench.pull_out();
        bench.run(Duration::from_secs(40));
        assert_eq!(bench.waits(), [1000, 2000, 4000, 8000, 8000, 8000]);
        assert_eq!((bench.lost, bench.returned), (1, 0));
        bench.is_there = true;
        bench.run(LONGEST_WAIT);
        assert_eq!((bench.lost, bench.returned), (1, 1));
    }

    #[test]
    fn a_link_that_breaks_at_once_is_not_opened_in_a_tight_loop() {
        let mut bench = Bench::new();
        bench.is_there = true;
        for _ in 0..6 {
            bench.pull_out();
            bench.run_until(|line| line.link().is_none());
            bench.run_until(|line| line.link().is_some());
        }
        assert_eq!(bench.waits(), [1020, 2020, 4020, 8020, 8020]);
    }

    #[test]
    fn a_link_that_held_is_tried_soon_after_it_breaks_again() {
        let mut bench = Bench::new();
        bench.pull_out();
        bench.run(Duration::from_secs(20));
        bench.is_there = true;
        bench.run(LONGEST_WAIT * 3);
        bench.pull_out();
        let broke = bench.passed;
        bench.run(LONGEST_WAIT);
        assert_eq!(bench.tried.last(), Some(&(broke + FRAME + FIRST_WAIT)));
        assert_eq!((bench.lost, bench.returned), (2, 2));
    }
}
