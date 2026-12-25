use rhai::{Dynamic, Engine, EvalAltResult, INT, Position};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use tickora_core::fx::Fx;
use tickora_project::Hundredths;

const DECIMALS: u32 = 2;
const PER_WHOLE: i64 = 100;

type Outcome<T> = Result<T, Box<EvalAltResult>>;

fn refused(message: String) -> Box<EvalAltResult> {
    EvalAltResult::ErrorArithmetic(message, Position::NONE).into()
}

pub fn from_decimal(value: Decimal) -> Option<Hundredths> {
    let mut rounded =
        value.round_dp_with_strategy(DECIMALS, RoundingStrategy::MidpointAwayFromZero);
    rounded.rescale(DECIMALS);
    let exact = rounded.scale() == DECIMALS;
    let count = i64::try_from(rounded.mantissa()).ok()?;
    exact.then(|| Hundredths::new(count)).flatten()
}

pub fn from_whole(value: i64) -> Option<Hundredths> {
    Hundredths::new(value.checked_mul(PER_WHOLE)?)
}

pub fn from_script(value: &Dynamic) -> Option<Hundredths> {
    match value.as_int() {
        Ok(whole) => from_whole(whole),
        Err(_) => from_decimal(value.as_decimal().ok()?),
    }
}

pub fn to_fx(value: &Dynamic) -> Option<Fx> {
    from_script(value).map(Hundredths::to_fx)
}

pub fn to_script(value: Hundredths) -> Dynamic {
    Decimal::new(value.count(), DECIMALS).normalize().into()
}

fn whole(value: Decimal) -> Outcome<INT> {
    value
        .to_i64()
        .ok_or_else(|| refused(format!("{value} is too large for a whole number")))
}

fn nearest(value: Decimal) -> Outcome<INT> {
    whole(value.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero))
}

fn negated(value: INT) -> Outcome<INT> {
    value
        .checked_neg()
        .ok_or_else(|| refused(format!("-({value}) is too large for a whole number")))
}

fn size(value: INT) -> Outcome<INT> {
    if value < 0 { negated(value) } else { Ok(value) }
}

pub(crate) fn add_words(engine: &mut Engine) {
    engine
        .register_fn("-", negated)
        .register_fn("-", |value: Decimal| -value)
        .register_fn("+", |value: INT| value)
        .register_fn("+", |value: Decimal| value)
        .register_fn("round", |value: INT| value)
        .register_fn("round", nearest)
        .register_fn("floor", |value: INT| value)
        .register_fn("floor", |value: Decimal| whole(value.floor()))
        .register_fn("abs", size)
        .register_fn("abs", |value: Decimal| value.abs())
        .register_fn("min", |a: INT, b: INT| a.min(b))
        .register_fn("min", |a: Decimal, b: Decimal| a.min(b))
        .register_fn("min", |a: INT, b: Decimal| Decimal::from(a).min(b))
        .register_fn("min", |a: Decimal, b: INT| a.min(Decimal::from(b)))
        .register_fn("max", |a: INT, b: INT| a.max(b))
        .register_fn("max", |a: Decimal, b: Decimal| a.max(b))
        .register_fn("max", |a: INT, b: Decimal| Decimal::from(a).max(b))
        .register_fn("max", |a: Decimal, b: INT| a.max(Decimal::from(b)))
        .register_fn("to_string", |value: &mut INT| value.to_string())
        .register_fn("to_string", |value: &mut bool| value.to_string())
        .register_fn("to_string", |value: &mut Decimal| {
            value.normalize().to_string()
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decimal(text: &str) -> Decimal {
        text.parse().unwrap()
    }

    #[test]
    fn halves_round_away_from_zero_as_in_a_level_file() {
        for (text, count) in [
            ("1.005", 101),
            ("-1.005", -101),
            ("1.0049999999999999999999999999", 100),
            ("0.1", 10),
            ("7", 700),
            ("-0.004", 0),
            ("10000000", 1_000_000_000),
            ("10000000.004", 1_000_000_000),
        ] {
            assert_eq!(
                from_decimal(decimal(text)),
                Hundredths::new(count),
                "{text}"
            );
        }
    }

    #[test]
    fn numbers_past_ten_million_are_refused() {
        for text in [
            "10000000.005",
            "-10000000.01",
            "79228162514264337593543950335",
            "-79228162514264337593543950335",
        ] {
            assert_eq!(from_decimal(decimal(text)), None, "{text}");
        }
        for value in [10_000_001, i64::MAX, i64::MIN] {
            assert_eq!(from_whole(value), None);
        }
        assert_eq!(from_whole(-10_000_000), Some(Hundredths::MIN));
    }

    #[test]
    fn a_number_of_a_script_enters_the_simulation_exactly() {
        let value = Dynamic::from(decimal("1.5"));
        assert_eq!(to_fx(&value), Some(Fx::from_ratio(3, 2)));
        assert_eq!(to_fx(&Dynamic::from(3_i64)), Some(Fx::from_int(3)));
        assert_eq!(to_fx(&Dynamic::from(true)), None);
    }

    #[test]
    fn every_hundredth_comes_back_from_a_script_unchanged() {
        for count in -20_000..=20_000 {
            let number = Hundredths::new(count).unwrap();
            assert_eq!(from_script(&to_script(number)), Some(number));
        }
    }
}
