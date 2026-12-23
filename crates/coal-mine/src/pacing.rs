use std::time::{Duration, Instant};

pub const TICK_RATE: u128 = 60;
pub const MAX_TICKS_PER_FRAME: u32 = 5;
const SECOND: u128 = 1_000_000_000;

#[derive(Clone, Copy, Debug, Default)]
pub struct Pacer {
    bank: u128,
}

impl Pacer {
    pub fn advance(&mut self, elapsed: Duration) -> u32 {
        self.bank += elapsed.as_nanos() * TICK_RATE;
        let due = self.bank / SECOND;
        self.bank %= SECOND;
        due.min(u128::from(MAX_TICKS_PER_FRAME)) as u32
    }

    pub fn alpha(&self) -> f64 {
        self.bank as f64 / SECOND as f64
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Limiter {
    next: Option<Instant>,
}

impl Limiter {
    pub fn wait(&mut self, now: Instant, frames_per_second: u32) -> Option<Instant> {
        if frames_per_second == 0 {
            self.next = None;
            return None;
        }
        let period = Duration::from_secs(1) / frames_per_second;
        let due = self.next.unwrap_or(now);
        if now < due && due - now <= period {
            return Some(due);
        }
        let behind = now.saturating_duration_since(due) > period;
        self.next = Some(if behind { now } else { due } + period);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_second_of_frames_is_sixty_ticks() {
        let mut pacer = Pacer::default();
        let frame = Duration::from_nanos(1_000_000_000 / 144);
        let ticks: u32 = (0..144).map(|_| pacer.advance(frame)).sum();
        assert!((59..=60).contains(&ticks), "{ticks}");
    }

    #[test]
    fn a_long_frame_is_capped_and_the_rest_dropped() {
        let mut pacer = Pacer::default();
        assert_eq!(pacer.advance(Duration::from_secs(2)), MAX_TICKS_PER_FRAME);
        assert_eq!(pacer.advance(Duration::ZERO), 0);
    }

    #[test]
    fn the_limiter_lets_the_asked_number_of_frames_through() {
        let start = Instant::now();
        for limit in [30, 60, 144] {
            let mut limiter = Limiter::default();
            let frames = (0..10_000)
                .filter(|step| {
                    let now = start + Duration::from_micros(step * 100);
                    limiter.wait(now, limit).is_none()
                })
                .count();
            assert!(
                frames.abs_diff(limit as usize) <= 1,
                "{limit} gave {frames}"
            );
        }
        let mut limiter = Limiter::default();
        assert_eq!(limiter.wait(start, 0), None);
        assert_eq!(limiter.wait(start, 0), None);
    }

    #[test]
    fn alpha_is_the_part_of_a_tick_left_over() {
        let mut pacer = Pacer::default();
        assert_eq!(pacer.advance(Duration::from_millis(25)), 1);
        assert!((pacer.alpha() - 0.5).abs() < 1e-9);
    }
}
