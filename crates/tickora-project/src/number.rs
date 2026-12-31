use std::fmt;

use tickora_core::fx::Fx;

const PER_WHOLE: i64 = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hundredths(i64);

impl Hundredths {
    pub const ZERO: Hundredths = Hundredths(0);
    pub const SMALLEST: Hundredths = Hundredths(1);
    pub const MIN: Hundredths = Hundredths(-1_000_000_000);
    pub const MAX: Hundredths = Hundredths(1_000_000_000);

    pub fn new(count: i64) -> Option<Hundredths> {
        (Self::MIN.0..=Self::MAX.0)
            .contains(&count)
            .then_some(Hundredths(count))
    }

    pub fn nearest(value: f64) -> Option<Hundredths> {
        let count = (value * PER_WHOLE as f64).round();
        if !count.is_finite() {
            return None;
        }
        Hundredths::new(count as i64)
    }

    pub const fn whole(value: i16) -> Hundredths {
        Hundredths(value as i64 * PER_WHOLE)
    }

    pub const fn parts(count: i16) -> Hundredths {
        Hundredths(count as i64)
    }

    pub const fn count(self) -> i64 {
        self.0
    }

    pub fn to_fx(self) -> Fx {
        Fx::from_ratio(self.0, PER_WHOLE)
    }

    pub fn to_f64(self) -> f64 {
        self.0 as f64 / PER_WHOLE as f64
    }
}

impl fmt::Display for Hundredths {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let whole = self.0.abs() / PER_WHOLE;
        let rest = self.0.abs() % PER_WHOLE;
        write!(f, "{sign}{whole}")?;
        match (rest / 10, rest % 10) {
            (0, 0) => Ok(()),
            (tenths, 0) => write!(f, ".{tenths}"),
            (tenths, last) => write!(f, ".{tenths}{last}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_with_no_more_digits_than_they_need() {
        for (count, text) in [
            (0, "0"),
            (5, "0.05"),
            (-5, "-0.05"),
            (50, "0.5"),
            (15050, "150.5"),
            (-15055, "-150.55"),
            (42000, "420"),
        ] {
            assert_eq!(Hundredths::new(count).unwrap().to_string(), text);
        }
    }

    #[test]
    fn every_text_reads_back_as_the_same_number() {
        let edges = (Hundredths::MAX.0 - 2_000)..=Hundredths::MAX.0;
        for count in (-20_000..=20_000).chain(edges) {
            let number = Hundredths::new(count).unwrap();
            let read: f64 = number.to_string().parse().unwrap();
            assert_eq!(Hundredths::nearest(read), Some(number));
        }
    }

    #[test]
    fn finer_input_is_rounded_and_far_input_is_refused() {
        assert_eq!(Hundredths::nearest(1.234), Hundredths::new(123));
        assert_eq!(Hundredths::nearest(-0.001), Some(Hundredths::ZERO));
        for bad in [f64::NAN, f64::INFINITY, 1e300, 10_000_000.01] {
            assert_eq!(Hundredths::nearest(bad), None);
        }
    }

    #[test]
    fn a_number_enters_the_simulation_without_a_float() {
        let number = Hundredths::new(15050).unwrap();
        assert_eq!(number.to_fx(), Fx::from_ratio(301, 2));
        assert_eq!(number.to_f64(), 150.5);
    }
}
