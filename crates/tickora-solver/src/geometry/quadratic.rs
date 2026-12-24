use crate::wide::isqrt_u128;

const LIMIT: i128 = 1 << 62;

pub(super) struct Quadratic {
    pub square: i128,
    pub half_linear: i128,
    pub constant: i128,
}

impl Quadratic {
    pub(super) fn fit_discriminant(mut self) -> Quadratic {
        while self.square >= LIMIT || -self.half_linear >= LIMIT || self.constant >= LIMIT {
            self.square >>= 8;
            self.half_linear >>= 8;
            self.constant >>= 8;
        }
        self
    }

    pub(super) fn near_root_q32(&self) -> Option<i128> {
        let discriminant = self.half_linear * self.half_linear - self.square * self.constant;
        if discriminant < 0 {
            return None;
        }
        let denominator = -self.half_linear + isqrt_u128(discriminant as u128) as i128;
        if denominator <= 0 {
            return None;
        }
        Some((self.constant << 32) / denominator)
    }
}
