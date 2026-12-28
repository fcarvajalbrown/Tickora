use std::sync::{Arc, OnceLock};

use tickora_render::{Effects, Grade, GradeTable};

pub const GRADE: Grade = Grade {
    shadows: [0.0, 0.003, 0.0],
    middle: [0.93, 0.975, 0.84],
    lights: [0.95, 0.885, 0.72],
    contrast: 1.05,
    around: 0.15,
    saturation: 1.0,
};

pub(super) fn effects() -> Effects {
    static TABLE: OnceLock<Arc<GradeTable>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let table = GRADE.table();
        Arc::new(table.unwrap_or_else(|e| unreachable!("the grade of the mine: {e}")))
    });
    Effects {
        grade: Some(table.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f64 = 1.0 / 255.0;

    fn grey(step: u32) -> [f64; 3] {
        GRADE.graded([f64::from(step) * STEP; 3])
    }

    #[test]
    fn black_is_black_and_nothing_burns_out() {
        assert_eq!(grey(0), [0.0; 3]);
        assert!((0..=5).all(|step| grey(step)[0] <= f64::from(step) * STEP));
        for bright in [[1.0; 3], [1.0, 0.8, 0.5], [1.0, 0.3, 0.0], [0.0, 0.0, 1.0]] {
            assert!(GRADE.graded(bright).iter().all(|value| *value < 1.0));
        }
    }

    #[test]
    fn grey_turns_from_purple_in_the_shade_to_amber_in_the_light_and_never_green() {
        for step in 6..=30 {
            let [red, green, blue] = grey(step);
            assert!(green < red && green < blue, "{step}");
            assert!(red - green < 0.03 && blue - green < 0.03, "{step}");
        }
        for step in 60..=255 {
            let [red, green, blue] = grey(step);
            assert!(red > green && (step < 100 || green > blue), "{step}");
        }
        for step in 2..=255 {
            let [red, green, blue] = grey(step);
            let before = grey(step - 1);
            assert!(green < red.max(blue) + STEP / 2.0, "{step}");
            assert!((0..3).all(|channel| grey(step)[channel] >= before[channel]));
        }
    }
}
