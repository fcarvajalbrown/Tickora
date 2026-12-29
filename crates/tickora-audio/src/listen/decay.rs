use crate::wav::READ_SAMPLE_RATE;

const STARTS_AT_DB: f64 = -5.0;
const ENDS_AT_DB: f64 = -35.0;
const WHOLE_FALL_DB: f64 = 60.0;

pub fn ring_seconds(echo: &[f64]) -> Option<f64> {
    let mut left_over = 0.0;
    let mut curve: Vec<f64> = echo
        .iter()
        .rev()
        .map(|sample| {
            left_over += sample * sample;
            left_over
        })
        .collect();
    curve.reverse();
    let whole = curve.first().copied().filter(|energy| *energy > 0.0)?;
    let falls_to = |db: f64| {
        let level = whole * libm::pow(10.0, db / 10.0);
        curve.iter().position(|energy| *energy <= level)
    };
    let samples = falls_to(ENDS_AT_DB)? - falls_to(STARTS_AT_DB)?;
    let measured = STARTS_AT_DB - ENDS_AT_DB;
    Some(samples as f64 / f64::from(READ_SAMPLE_RATE) * WHOLE_FALL_DB / measured)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tail_that_loses_sixty_decibels_in_a_second_rings_for_a_second() {
        let rate = f64::from(READ_SAMPLE_RATE);
        let tail = (0..3 * READ_SAMPLE_RATE).map(|at| libm::pow(10.0, -3.0 * f64::from(at) / rate));
        let measured = ring_seconds(&tail.collect::<Vec<f64>>()).unwrap();
        assert!((measured - 1.0).abs() < 0.001, "{measured}");
        assert_eq!(ring_seconds(&[0.0; 10]), None);
        assert_eq!(ring_seconds(&[]), None);
    }
}
