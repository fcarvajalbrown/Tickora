use tickora_core::fx::Fx;
use tickora_core::noise::Location;

const PARTS_OF_ONE: i64 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shine {
    pub at: Location,
    pub color: [Fx; 3],
    pub strength: Fx,
    pub reach: Fx,
}

pub(crate) fn fixed(value: f64) -> Fx {
    let parts = (value * PARTS_OF_ONE as f64).round();
    if parts.is_finite() {
        Fx::from_ratio(parts as i64, PARTS_OF_ONE)
    } else {
        Fx::ZERO
    }
}

pub(crate) fn far(from: Location, to: Location) -> Fx {
    let raw = |to: Fx, from: Fx| i128::from(to.raw()) - i128::from(from.raw());
    let away = [raw(to.x, from.x), raw(to.y, from.y), raw(to.z, from.z)];
    let squares: i128 = away.iter().map(|part| part * part).sum();
    Fx::from_raw(i64::try_from(squares.unsigned_abs().isqrt()).unwrap_or(i64::MAX))
}

impl Shine {
    pub const DARK: [Fx; 3] = [Fx::ZERO; 3];

    pub fn falls_on(&self, at: Location) -> [Fx; 3] {
        let far = far(self.at, at);
        if self.reach <= Fx::ZERO || far >= self.reach {
            return Shine::DARK;
        }
        let share = (Fx::ONE - far / self.reach) * self.strength;
        self.color.map(|part| part * share)
    }
}

pub fn add(one: [Fx; 3], other: [Fx; 3]) -> [Fx; 3] {
    [0, 1, 2].map(|part| one[part].saturating_add(other[part]))
}
