use super::{IDENTITY, Matrix};

const CENTIMETRES_PER_METRE: f64 = 100.0;
pub const SMALLEST_UNIT_CM: f64 = 0.000_1;
pub const LARGEST_UNIT_CM: f64 = 1_000_000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Up {
    #[default]
    Y,
    Z,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    pub up: Option<Up>,
    pub unit_cm: Option<f64>,
}

impl Up {
    pub const ALL: [Up; 2] = [Up::Y, Up::Z];

    pub fn word(self) -> &'static str {
        match self {
            Up::Y => "y",
            Up::Z => "z",
        }
    }

    pub fn named(word: &str) -> Option<Up> {
        Up::ALL.into_iter().find(|up| up.word() == word)
    }
}

impl Reading {
    pub fn is_usual(&self) -> bool {
        *self == Reading::default()
    }

    pub(crate) fn size(&self) -> f32 {
        let unit = self.unit_cm.unwrap_or(CENTIMETRES_PER_METRE);
        (unit / CENTIMETRES_PER_METRE) as f32
    }

    pub(crate) fn is_z_up(&self) -> bool {
        self.up == Some(Up::Z)
    }

    pub(crate) fn matrix(&self) -> Matrix {
        let size = self.size();
        let mut matrix = IDENTITY;
        matrix[0][0] = size;
        if self.is_z_up() {
            matrix[1] = [0.0, 0.0, -size, 0.0];
            matrix[2] = [0.0, size, 0.0, 0.0];
        } else {
            matrix[1][1] = size;
            matrix[2][2] = size;
        }
        matrix
    }
}
