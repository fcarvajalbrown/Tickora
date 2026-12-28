use std::f64::consts::{PI, TAU};

const TICKS_PER_SECOND: f64 = 60.0;
const WALKING: [f64; 2] = [1.2, 1.0];
const RUNNING: [f64; 2] = [2.0, 1.8];
const GROWS_BY_A_TICK: f64 = 10.0 / TICKS_PER_SECOND;
const CATCHES_UP: f64 = 0.5;
const SHAKES_A_SECOND: [f64; 3] = [11.0, 13.0, 9.0];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Walked {
    pub is_moving: bool,
    pub is_running: bool,
    pub stride: f64,
    pub length: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Head {
    footfalls: f64,
    stride: f64,
    along: f64,
    reach: [f64; 2],
    before: [f64; 2],
    now: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shake {
    pub size: f64,
    pub grows: f64,
    pub holds: f64,
    pub fades: f64,
}

impl Head {
    pub fn tick(&mut self, walked: Walked) {
        let most = match (walked.is_moving, walked.is_running) {
            (false, _) => [0.0; 2],
            (true, false) => WALKING,
            (true, true) => RUNNING,
        };
        for (reach, most) in self.reach.iter_mut().zip(most) {
            *reach += (most - *reach).clamp(-GROWS_BY_A_TICK, GROWS_BY_A_TICK);
        }
        if walked.is_moving && walked.length > 0.0 {
            if walked.stride < self.stride {
                self.footfalls += 1.0;
            }
            self.stride = walked.stride;
            let wanted = self.footfalls + walked.stride / walked.length;
            self.along += (wanted - self.along) * CATCHES_UP;
        }
        self.before = self.now;
        let [aside, down] = self.reach;
        self.now = [
            aside * (self.along * PI).cos(),
            -down * (1.0 + (self.along * TAU).cos()),
        ];
    }

    pub fn aside_and_up(&self, part: f64, strength: f64) -> [f64; 2] {
        [0, 1].map(|axis| {
            let (before, now) = (self.before[axis], self.now[axis]);
            (before + (now - before) * part) * strength
        })
    }
}

impl Shake {
    fn strength(&self, seconds: f64) -> f64 {
        let grown = if self.grows > 0.0 {
            seconds / self.grows
        } else {
            1.0
        };
        let left = self.grows + self.holds + self.fades - seconds;
        let faded = if self.fades > 0.0 {
            left / self.fades
        } else {
            left.signum()
        };
        grown.min(faded).clamp(0.0, 1.0)
    }

    pub fn at(&self, seconds: f64) -> [f64; 3] {
        let size = self.size * self.strength(seconds);
        SHAKES_A_SECOND.map(|often| size * (seconds * often * TAU).sin())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f64 = 75.0;

    fn walking(ticks: u32, is_running: bool) -> Vec<Head> {
        let mut head = Head::default();
        let mut stride = 0.0;
        let heads = (0..ticks).map(|_| {
            stride = (stride + 3.0) % STEP;
            head.tick(Walked {
                is_moving: true,
                is_running,
                stride,
                length: STEP,
            });
            head
        });
        heads.collect()
    }

    fn lowest(heads: &[Head], strength: f64) -> f64 {
        let up = heads.iter().map(|head| head.aside_and_up(1.0, strength)[1]);
        up.fold(0.0, f64::min)
    }

    #[test]
    fn the_head_goes_down_with_each_footfall_and_farther_when_running() {
        let walk = walking(300, false);
        let run = walking(300, true);
        assert!((lowest(&walk, 1.0) + 2.0 * WALKING[1]).abs() < 0.1);
        assert!(lowest(&run, 1.0) < lowest(&walk, 1.0));
        let low = |head: &&Head| head.aside_and_up(1.0, 1.0)[1] < -1.9 * WALKING[1];
        let after_the_start = &walk[100..];
        let runs = after_the_start.chunk_by(|a, b| low(&a) == low(&b));
        let footfalls = runs.filter(|run| low(&&run[0])).count();
        assert!((7..=9).contains(&footfalls), "{footfalls}");
    }

    #[test]
    fn the_view_never_jumps_and_rests_when_he_stands() {
        let mut heads = walking(200, false);
        let mut head = heads[heads.len() - 1];
        for _ in 0..60 {
            head.tick(Walked::default());
            heads.push(head);
        }
        for pair in heads.windows(2) {
            let [before, now] = [pair[0], pair[1]].map(|head| head.aside_and_up(1.0, 1.0));
            assert!((now[0] - before[0]).abs() < 0.5, "{before:?} {now:?}");
            assert!((now[1] - before[1]).abs() < 0.5, "{before:?} {now:?}");
        }
        assert_eq!(head.aside_and_up(0.5, 1.0).map(f64::abs), [0.0; 2]);
    }

    #[test]
    fn at_none_nothing_moves_and_half_is_half() {
        for head in walking(200, true) {
            assert_eq!(head.aside_and_up(0.3, 0.0).map(f64::abs), [0.0; 2]);
            let [half, full] = [0.5, 1.0].map(|strength| head.aside_and_up(0.3, strength)[1]);
            assert!((half * 2.0 - full).abs() < 1e-12);
        }
    }

    #[test]
    fn a_shake_grows_holds_and_ends() {
        let shake = Shake {
            size: 4.0,
            grows: 0.1,
            holds: 0.2,
            fades: 0.5,
        };
        assert_eq!([0.0, 0.9, 5.0].map(|at| shake.strength(at)), [0.0; 3]);
        assert_eq!([0.15, 0.25].map(|at| shake.strength(at)), [1.0; 2]);
        assert!((shake.strength(0.55) - 0.5).abs() < 1e-9);
        for tick in 0..60 {
            let moved = shake.at(f64::from(tick) / TICKS_PER_SECOND);
            assert!(moved.iter().all(|by| by.abs() <= 4.0));
        }
    }
}
