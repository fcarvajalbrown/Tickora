use std::sync::Arc;

pub const GRADE_SIDE: usize = 32;

const CELLS: usize = GRADE_SIDE * GRADE_SIDE * GRADE_SIDE;
const LUMA: [f64; 3] = [0.2126, 0.7152, 0.0722];
const SHADOWS_REACH: f32 = 0.2;
const MIDDLE: (f32, f32) = (0.5, 2.0);
const MOST_LIGHT: f32 = 2.0;
const CONTRAST: (f32, f32) = (0.5, 2.0);
const AROUND: (f32, f32) = (0.05, 0.5);
const MOST_SATURATION: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grade {
    pub shadows: [f32; 3],
    pub middle: [f32; 3],
    pub lights: [f32; 3],
    pub contrast: f32,
    pub around: f32,
    pub saturation: f32,
}

impl Grade {
    pub const NEUTRAL: Grade = Grade {
        shadows: [0.0; 3],
        middle: [1.0; 3],
        lights: [1.0; 3],
        contrast: 1.0,
        around: 0.15,
        saturation: 1.0,
    };

    pub fn check(&self) -> Result<(), String> {
        let each = |name: &str, values: [f32; 3], least: f32, most: f32| {
            values
                .into_iter()
                .try_for_each(|value| in_range(name, value, least, most))
        };
        each("shadows", self.shadows, -SHADOWS_REACH, SHADOWS_REACH)?;
        each("middle", self.middle, MIDDLE.0, MIDDLE.1)?;
        each("lights", self.lights, 0.0, MOST_LIGHT)?;
        in_range("contrast", self.contrast, CONTRAST.0, CONTRAST.1)?;
        in_range("around", self.around, AROUND.0, AROUND.1)?;
        in_range("saturation", self.saturation, 0.0, MOST_SATURATION)
    }

    pub fn graded(&self, encoded: [f64; 3]) -> [f64; 3] {
        let around = f64::from(self.around);
        let shaped: [f64; 3] = std::array::from_fn(|channel| {
            let moved = encoded[channel] * f64::from(self.lights[channel])
                + f64::from(self.shadows[channel]);
            let bent = moved.max(0.0).powf(f64::from(self.middle[channel]));
            around + (bent - around) * f64::from(self.contrast)
        });
        let luma: f64 = shaped
            .iter()
            .zip(LUMA)
            .map(|(value, part)| value * part)
            .sum();
        shaped.map(|value| (luma + (value - luma) * f64::from(self.saturation)).clamp(0.0, 1.0))
    }

    pub fn table(&self) -> Result<GradeTable, String> {
        self.check()?;
        Ok(GradeTable::filled(|encoded| self.graded(encoded)))
    }
}

impl Default for Grade {
    fn default() -> Self {
        Grade::NEUTRAL
    }
}

fn in_range(name: &str, value: f32, least: f32, most: f32) -> Result<(), String> {
    if (least..=most).contains(&value) {
        Ok(())
    } else {
        Err(format!(
            "grade {name} must be from {least} to {most}, got {value}"
        ))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GradeTable {
    cells: Vec<[f32; 3]>,
}

impl GradeTable {
    pub fn neutral() -> GradeTable {
        GradeTable::filled(|encoded| encoded)
    }

    fn filled(graded: impl Fn([f64; 3]) -> [f64; 3]) -> GradeTable {
        let last = (GRADE_SIDE - 1) as f64;
        let cells = (0..CELLS)
            .map(|index| {
                let steps = [
                    index % GRADE_SIDE,
                    index / GRADE_SIDE % GRADE_SIDE,
                    index / GRADE_SIDE / GRADE_SIDE,
                ];
                graded(steps.map(|step| step as f64 / last)).map(|value| value as f32)
            })
            .collect();
        GradeTable { cells }
    }

    pub fn cells(&self) -> &[[f32; 3]] {
        &self.cells
    }

    pub(crate) fn half_floats(&self) -> Vec<u8> {
        self.cells
            .iter()
            .flat_map(|&[red, green, blue]| [red, green, blue, 1.0])
            .flat_map(|value| half_float(value).to_le_bytes())
            .collect()
    }
}

pub fn mixed(tables: &[(&GradeTable, f32)]) -> GradeTable {
    let whole: f32 = tables.iter().map(|(_, share)| share.max(0.0)).sum();
    if !(whole.is_finite() && whole > 0.0) {
        return GradeTable::neutral();
    }
    let mut cells = vec![[0.0f32; 3]; CELLS];
    for (table, share) in tables {
        let part = share.max(0.0) / whole;
        for (sum, cell) in cells.iter_mut().zip(&table.cells) {
            for (sum, value) in sum.iter_mut().zip(cell) {
                *sum += part * value;
            }
        }
    }
    GradeTable { cells }
}

const HALF_FRACTION_STEPS: f32 = 1024.0;
const HALF_LEAST_EXPONENT: i32 = -14;

fn half_float(value: f32) -> u16 {
    let value = value.clamp(0.0, 1.0);
    let least = 2.0f32.powi(HALF_LEAST_EXPONENT);
    if value < least {
        return (value / least * HALF_FRACTION_STEPS).round() as u16;
    }
    let exponent = (value.to_bits() >> 23) as i32 - 127;
    let fraction = (value / 2.0f32.powi(exponent) - 1.0) * HALF_FRACTION_STEPS;
    let biased = (exponent - HALF_LEAST_EXPONENT + 1) as u16;
    (biased << 10) + fraction.round() as u16
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effects {
    pub grade: Option<Arc<GradeTable>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const BESIDE: f64 = 0.04;
    const STRONG: Grade = Grade {
        shadows: [0.01, -0.02, 0.015],
        middle: [0.9, 1.1, 1.2],
        lights: [1.0, 0.9, 0.7],
        contrast: 1.2,
        around: 0.15,
        saturation: 0.8,
    };

    fn looked_up(table: &GradeTable, encoded: [f64; 3]) -> [f64; 3] {
        let last = GRADE_SIDE - 1;
        let at = encoded.map(|value| value * last as f64);
        let low = at.map(|value| (value as usize).min(last - 1));
        let mut sum = [0.0; 3];
        for corner in 0..8usize {
            let up = [corner & 1, (corner >> 1) & 1, corner >> 2];
            let share: f64 = (0..3)
                .map(|axis| {
                    let part = at[axis] - low[axis] as f64;
                    if up[axis] == 1 { part } else { 1.0 - part }
                })
                .product();
            let [red, green, blue]: [usize; 3] = std::array::from_fn(|axis| low[axis] + up[axis]);
            let cell = table.cells[red + GRADE_SIDE * (green + GRADE_SIDE * blue)];
            for (sum, value) in sum.iter_mut().zip(cell) {
                *sum += share * f64::from(value);
            }
        }
        sum
    }

    fn from_half(bits: u16) -> f64 {
        let fraction = f64::from(bits & 1023) / 1024.0;
        match i32::from(bits >> 10) {
            0 => fraction * 2f64.powi(-14),
            exponent => (1.0 + fraction) * 2f64.powi(exponent - 15),
        }
    }

    #[test]
    fn a_neutral_grade_gives_every_colour_back() {
        assert_eq!(Grade::NEUTRAL.table().unwrap(), GradeTable::neutral());
        for colour in [[0.0; 3], [1.0; 3], [0.013, 0.4, 0.97], [0.2, 0.05, 0.6]] {
            let table = looked_up(&GradeTable::neutral(), colour);
            for (seen, wanted) in table.into_iter().zip(colour) {
                assert!((seen - wanted).abs() < 1e-6, "{seen} {wanted}");
            }
            assert!(
                Grade::NEUTRAL
                    .graded(colour)
                    .into_iter()
                    .zip(colour)
                    .all(|(seen, wanted)| (seen - wanted).abs() < 1e-12)
            );
        }
    }

    #[test]
    fn the_formula_is_the_one_of_the_plan() {
        let grade = Grade {
            shadows: [0.02, 0.0, -0.1],
            middle: [2.0, 1.0, 1.0],
            lights: [0.98, 0.5, 1.0],
            contrast: 1.5,
            around: 0.1,
            saturation: 0.5,
        };
        let shaped: [f64; 3] = [
            0.1 + (0.51 * 0.51 - 0.1) * 1.5,
            0.1 + (0.25 - 0.1) * 1.5,
            0.1 + (0.4 - 0.1) * 1.5,
        ];
        let luma = 0.2126 * shaped[0] + 0.7152 * shaped[1] + 0.0722 * shaped[2];
        for (seen, value) in grade.graded([0.5; 3]).into_iter().zip(shaped) {
            assert!((seen - (luma + (value - luma) * 0.5)).abs() < 1e-6);
        }
        assert_eq!(STRONG.graded([0.0; 3])[1], 0.0);
    }

    #[test]
    fn the_table_keeps_to_the_formula_within_one_step_and_three_beside_a_clamp() {
        let table = STRONG.table().unwrap();
        let mut furthest = 0.0f64;
        for index in 0..20_000u32 {
            let part = |prime: u32| f64::from(index.wrapping_mul(prime) % 9_973) / 9_972.0;
            let colour = [part(7_919), part(5_309), part(3_571)];
            let wanted = STRONG.graded(colour);
            let clamped = wanted
                .iter()
                .any(|value| *value <= BESIDE || *value >= 1.0 - BESIDE);
            for (seen, wanted) in looked_up(&table, colour).into_iter().zip(wanted) {
                let steps = (seen - wanted).abs() * 255.0;
                assert!(
                    steps <= if clamped { 3.0 } else { 1.0 },
                    "{colour:?} {steps}"
                );
                furthest = furthest.max(steps);
            }
        }
        assert!(furthest > 0.0);
    }

    #[test]
    fn tables_are_mixed_by_their_shares_and_the_shares_need_not_sum_to_one() {
        let (neutral, strong) = (GradeTable::neutral(), STRONG.table().unwrap());
        assert_eq!(mixed(&[(&strong, 1.0)]), strong);
        assert_eq!(mixed(&[(&strong, 0.3), (&neutral, 0.0)]), strong);
        assert_eq!(mixed(&[]), neutral);
        assert_eq!(mixed(&[(&strong, f32::NAN)]), neutral);
        let third = mixed(&[(&neutral, 2.0), (&strong, 1.0)]);
        for ((one, other), sum) in neutral.cells.iter().zip(&strong.cells).zip(&third.cells) {
            for channel in 0..3 {
                let wanted = (2.0 * one[channel] + other[channel]) / 3.0;
                assert!((sum[channel] - wanted).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn half_floats_keep_eleven_bits() {
        assert_eq!(half_float(0.0), 0);
        assert_eq!(half_float(1.0), 0x3c00);
        assert_eq!(half_float(0.5), 0x3800);
        assert_eq!(half_float(-1.0), 0);
        for index in 0..=100_000 {
            let value = index as f32 / 100_000.0;
            let back = from_half(half_float(value));
            let step = (f64::from(value) / 2_047.0).max(2f64.powi(-25));
            assert!((back - f64::from(value)).abs() <= step, "{value} {back}");
        }
        assert_eq!(GradeTable::neutral().half_floats().len(), CELLS * 8);
    }

    #[test]
    fn numbers_out_of_range_make_no_table() {
        let wrong = |change: &dyn Fn(&mut Grade)| {
            let mut grade = Grade::NEUTRAL;
            change(&mut grade);
            grade.table().is_err()
        };
        assert!(wrong(&|grade| grade.shadows[2] = 0.3));
        assert!(wrong(&|grade| grade.middle[0] = 0.0));
        assert!(wrong(&|grade| grade.lights[1] = f32::NAN));
        assert!(wrong(&|grade| grade.contrast = 3.0));
        assert!(wrong(&|grade| grade.around = 0.0));
        assert!(wrong(&|grade| grade.saturation = -0.1));
        assert!(!wrong(&|_| {}));
    }
}
