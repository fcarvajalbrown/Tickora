use std::time::Duration;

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
    fn alpha_is_the_part_of_a_tick_left_over() {
        let mut pacer = Pacer::default();
        assert_eq!(pacer.advance(Duration::from_millis(25)), 1);
        assert!((pacer.alpha() - 0.5).abs() < 1e-9);
    }
}
