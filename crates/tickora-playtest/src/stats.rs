const Z95: f64 = 1.959_963_984_540_054;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub value: f64,
    pub low: f64,
    pub high: f64,
}

pub fn share(hits: u64, runs: u64) -> Interval {
    if runs == 0 {
        return Interval {
            value: 0.0,
            low: 0.0,
            high: 1.0,
        };
    }
    let n = runs as f64;
    let p = hits as f64 / n;
    let z = Z95 * Z95;
    let middle = (p + z / (2.0 * n)) / (1.0 + z / n);
    let reach = Z95 / (1.0 + z / n) * (p * (1.0 - p) / n + z / (4.0 * n * n)).sqrt();
    Interval {
        value: p,
        low: (middle - reach).max(0.0),
        high: (middle + reach).min(1.0),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paired {
    pub seeds: u64,
    pub gained: u64,
    pub lost: u64,
    pub difference: Interval,
    pub p: f64,
}

pub fn mcnemar(pairs: impl IntoIterator<Item = (bool, bool)>) -> Paired {
    let (mut seeds, mut gained, mut lost) = (0_u64, 0_u64, 0_u64);
    for (before, after) in pairs {
        seeds += 1;
        gained += u64::from(!before && after);
        lost += u64::from(before && !after);
    }
    let n = seeds.max(1) as f64;
    let (up, down) = (gained as f64, lost as f64);
    let value = (up - down) / n;
    let reach = Z95 * (up + down - (up - down).powi(2) / n).max(0.0).sqrt() / n;
    Paired {
        seeds,
        gained,
        lost,
        difference: Interval {
            value,
            low: value - reach,
            high: value + reach,
        },
        p: exact_sign(gained, lost),
    }
}

fn exact_sign(gained: u64, lost: u64) -> f64 {
    let n = gained + lost;
    let mut log_term = -(n as f64) * std::f64::consts::LN_2;
    let mut tail = 0.0;
    for k in 0..=gained.min(lost) {
        if k > 0 {
            log_term += ((n - k + 1) as f64).ln() - (k as f64).ln();
        }
        tail += log_term.exp();
    }
    (2.0 * tail).min(1.0)
}

pub fn quantile(sorted: &[u64], percent: usize) -> u64 {
    match sorted.len() {
        0 => 0,
        count => sorted[(count - 1) * percent / 100],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 5e-4
    }

    #[test]
    fn the_wilson_interval_matches_known_values() {
        let half = share(5, 10);
        assert!(near(half.low, 0.2366) && near(half.high, 0.7634));
        let none = share(0, 10);
        assert!(near(none.low, 0.0) && near(none.high, 0.2775));
    }

    #[test]
    fn mcnemar_counts_only_the_seeds_that_changed() {
        let pairs = [(false, true); 8]
            .into_iter()
            .chain([(true, false); 2])
            .chain([(true, true); 40]);
        let paired = mcnemar(pairs);
        assert_eq!((paired.seeds, paired.gained, paired.lost), (50, 8, 2));
        assert!(near(paired.p, 0.1094));
        assert!(near(paired.difference.value, 0.12));
        assert!(near(mcnemar([(true, true)]).p, 1.0));
    }

    #[test]
    fn quantiles_come_from_the_runs_themselves() {
        assert_eq!(quantile(&[1, 2, 3, 4, 50], 50), 3);
        assert_eq!(quantile(&[], 50), 0);
    }
}
