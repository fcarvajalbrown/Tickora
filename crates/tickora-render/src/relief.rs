use crate::look_numbers::{
    RELIEF_FEWEST_STEPS, RELIEF_GONE_AT_CM, RELIEF_LEAST_FACING, RELIEF_REFINEMENTS,
    RELIEF_STEPS_MORE_WHEN_FLAT, RELIEF_WHOLE_WITHIN_CM,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Relief {
    Off,
    Simple,
    #[default]
    Full,
}

impl Relief {
    pub const ALL: [Relief; 3] = [Relief::Off, Relief::Simple, Relief::Full];

    pub fn name(self) -> &'static str {
        match self {
            Relief::Off => "off",
            Relief::Simple => "simple",
            Relief::Full => "full",
        }
    }

    pub fn parse(text: &str) -> Option<Relief> {
        Relief::ALL.into_iter().find(|one| one.name() == text)
    }
}

pub fn steps(facing: f64) -> u32 {
    (RELIEF_FEWEST_STEPS + RELIEF_STEPS_MORE_WHEN_FLAT * (1.0 - facing * facing)) as u32
}

pub fn share_left(away_cm: f64) -> f64 {
    let gone = (away_cm - RELIEF_WHOLE_WITHIN_CM) / (RELIEF_GONE_AT_CM - RELIEF_WHOLE_WITHIN_CM);
    let gone = gone.clamp(0.0, 1.0);
    1.0 - gone * gone * (3.0 - 2.0 * gone)
}

pub fn moved_cm(facing: f64, depth_cm: f64, sunk_cm: impl Fn(f64) -> f64) -> f64 {
    let aside = (1.0 - facing * facing).max(0.0).sqrt();
    let whole = depth_cm * aside / facing.max(RELIEF_LEAST_FACING);
    let above = |at: f64| at * depth_cm < sunk_cm(whole * at);
    let steps = steps(facing);
    let mut step = 1.0 / f64::from(steps);
    let mut at = 0.0;
    for _ in 1..steps {
        if !above(at) {
            break;
        }
        at += step;
    }
    for _ in 0..RELIEF_REFINEMENTS {
        if above(at) {
            at += step;
        }
        step *= 0.5;
        at = f64::max(at - step, 0.0);
    }
    whole * at
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEPTH: f64 = 2.0;
    const FACINGS: [f64; 5] = [0.98, 0.87, 0.5, 0.3, 0.2];

    fn straight(facing: f64, sunk: f64) -> f64 {
        sunk * (1.0 - facing * facing).sqrt() / facing
    }

    #[test]
    fn a_step_takes_the_steps_of_the_bunker() {
        assert_eq!([1.0, 0.5, 0.0].map(steps), [2, 11, 14]);
    }

    #[test]
    fn what_lies_on_the_mesh_does_not_move() {
        for facing in FACINGS {
            assert_eq!(moved_cm(facing, DEPTH, |_| 0.0), 0.0);
        }
    }

    #[test]
    fn an_even_floor_moves_as_far_as_the_eye_would_see_it() {
        for facing in FACINGS {
            for sunk in [0.5, 1.0, 1.7] {
                let slack = straight(facing, DEPTH) / f64::from(steps(facing)) / 8.0;
                let off = moved_cm(facing, DEPTH, |_| sunk) - straight(facing, sunk);
                assert!(
                    off.abs() <= slack + 1e-9,
                    "{facing} {sunk}: {off} of {slack}"
                );
            }
        }
    }

    #[test]
    fn a_ledge_hides_what_lies_behind_it() {
        let facing = 0.5;
        let ledge = |x: f64| if x < 1.0 { DEPTH } else { 0.0 };
        let moved = moved_cm(facing, DEPTH, ledge);
        assert!((moved - 1.0).abs() < 0.2, "{moved}");
    }

    #[test]
    fn it_is_gone_with_distance_and_never_jumps() {
        assert_eq!(
            [0.0, 600.0, 900.0, 5_000.0].map(share_left),
            [1.0, 1.0, 0.0, 0.0]
        );
        let shares: Vec<f64> = (0..100)
            .map(|cm| share_left(550.0 + f64::from(cm) * 4.0))
            .collect();
        assert!(
            shares
                .windows(2)
                .all(|two| two[0] >= two[1] && two[0] - two[1] < 0.03)
        );
    }

    #[test]
    fn every_level_is_read_as_it_is_written() {
        for level in Relief::ALL {
            assert_eq!(Relief::parse(level.name()), Some(level));
        }
        assert_eq!(Relief::parse("deep"), None);
    }
}
