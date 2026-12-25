use crate::wide::{div_i128, isqrt_u128};
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};

pub const FRACTION_BITS: u32 = 16;

const CONSTANT_LIMIT: f64 = 140737488355328.0;
const SHORT_DIVIDEND: i64 = 1 << 47;

#[macro_export]
macro_rules! fix {
    ($value:expr) => {
        const { $crate::real::Real::from_constant($value) }
    };
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct Real(i64);

impl Real {
    pub const ZERO: Real = Real(0);
    pub const ONE: Real = Real(1 << FRACTION_BITS);
    pub const HALF: Real = Real(1 << (FRACTION_BITS - 1));
    pub const EPSILON: Real = Real(1);
    pub const MAX: Real = Real(i64::MAX);
    pub const MIN: Real = Real(-i64::MAX);
    pub const INVALID: Real = Real(i64::MIN);

    pub const fn from_raw(raw: i64) -> Real {
        Real(raw)
    }

    pub const fn raw(self) -> i64 {
        self.0
    }

    pub const fn from_constant(value: f32) -> Real {
        let value = value as f64;
        assert!(value < CONSTANT_LIMIT && value > -CONSTANT_LIMIT);
        let half = if value >= 0.0 { 0.5 } else { -0.5 };
        Real((value * Real::ONE.0 as f64 + half) as i64)
    }

    pub const fn from_int(value: i64) -> Real {
        debug_assert!(value < SHORT_DIVIDEND && value >= -SHORT_DIVIDEND);
        Real(value << FRACTION_BITS)
    }

    pub const fn is_valid(self) -> bool {
        self.0 != i64::MIN
    }

    pub const fn wrapping_add(self, other: Real) -> Real {
        Real(self.0.wrapping_add(other.0))
    }

    pub const fn wrapping_sub(self, other: Real) -> Real {
        Real(self.0.wrapping_sub(other.0))
    }

    pub const fn wrapping_neg(self) -> Real {
        Real(self.0.wrapping_neg())
    }

    pub const fn wrapping_mul(self, other: Real) -> Real {
        Real(round_product(self.0 as i128 * other.0 as i128) as i64)
    }

    pub fn saturating_add(self, other: Real) -> Real {
        Real(self.0.saturating_add(other.0).max(Real::MIN.0))
    }

    pub fn saturating_sub(self, other: Real) -> Real {
        Real(self.0.saturating_sub(other.0).max(Real::MIN.0))
    }

    pub fn mul_div(self, factor: Real, divisor: Real) -> Real {
        let product = self.0 as i128 * factor.0 as i128;
        if divisor.0 == 0 {
            return Real::limit_with_sign_of(product);
        }
        Real::saturate(div_i128(product, divisor.0 as i128))
    }

    pub fn sqrt(self) -> Real {
        if self.0 <= 0 {
            return Real::ZERO;
        }
        Real(isqrt_u128((self.0 as u128) << FRACTION_BITS) as i64)
    }

    pub fn abs(self) -> Real {
        if self.0 < 0 { -self } else { self }
    }

    pub fn min(self, other: Real) -> Real {
        if self.0 < other.0 { self } else { other }
    }

    pub fn max(self, other: Real) -> Real {
        if self.0 > other.0 { self } else { other }
    }

    pub fn clamp(self, lower: Real, upper: Real) -> Real {
        if self.0 < lower.0 {
            lower
        } else if upper.0 < self.0 {
            upper
        } else {
            self
        }
    }

    pub const fn floor(self) -> Real {
        Real(self.0 & !(Real::ONE.0 - 1))
    }

    pub const fn ceil(self) -> Real {
        Real(self.0.wrapping_add(Real::ONE.0 - 1) & !(Real::ONE.0 - 1))
    }

    pub const fn trunc_to_int(self) -> i32 {
        (self.0 / Real::ONE.0) as i32
    }

    pub const fn floor_to_int(self) -> i32 {
        (self.0 >> FRACTION_BITS) as i32
    }

    pub const fn round_to_int(self) -> i32 {
        (self.0.wrapping_add(Real::HALF.0) >> FRACTION_BITS) as i32
    }

    fn limit_with_sign_of(value: i128) -> Real {
        match value.signum() {
            1 => Real::MAX,
            -1 => Real::MIN,
            _ => Real::ZERO,
        }
    }

    fn saturate(value: i128) -> Real {
        Real(value.clamp(Real::MIN.0 as i128, Real::MAX.0 as i128) as i64)
    }
}

pub(crate) const fn round_product(product: i128) -> i128 {
    product.wrapping_add(Real::HALF.0 as i128) >> FRACTION_BITS
}

pub(crate) fn mul_raw(a: i64, b: i64) -> i64 {
    let rounded = round_product(a as i128 * b as i128);
    debug_assert!(
        rounded as i64 as i128 == rounded,
        "fixed-point product out of range"
    );
    rounded as i64
}

impl Add for Real {
    type Output = Real;
    fn add(self, other: Real) -> Real {
        Real(self.0 + other.0)
    }
}

impl Sub for Real {
    type Output = Real;
    fn sub(self, other: Real) -> Real {
        Real(self.0 - other.0)
    }
}

impl Neg for Real {
    type Output = Real;
    fn neg(self) -> Real {
        Real(-self.0)
    }
}

impl Mul for Real {
    type Output = Real;
    fn mul(self, other: Real) -> Real {
        Real(mul_raw(self.0, other.0))
    }
}

impl Div for Real {
    type Output = Real;
    fn div(self, other: Real) -> Real {
        if other.0 == 0 {
            return Real::limit_with_sign_of(self.0 as i128);
        }
        if -SHORT_DIVIDEND < self.0 && self.0 < SHORT_DIVIDEND {
            return Real((self.0 << FRACTION_BITS) / other.0);
        }
        Real::saturate(div_i128((self.0 as i128) << FRACTION_BITS, other.0 as i128))
    }
}

impl AddAssign for Real {
    fn add_assign(&mut self, other: Real) {
        *self = *self + other;
    }
}

impl SubAssign for Real {
    fn sub_assign(&mut self, other: Real) {
        *self = *self - other;
    }
}

impl MulAssign for Real {
    fn mul_assign(&mut self, other: Real) {
        *self = *self * other;
    }
}

impl DivAssign for Real {
    fn div_assign(&mut self, other: Real) {
        *self = *self / other;
    }
}

pub const FIXED30_ONE: i32 = 1 << 30;
const FIXED30_SHIFT: u32 = 30 - FRACTION_BITS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Fixed30(i32);

impl Fixed30 {
    pub const fn from_raw(raw: i32) -> Fixed30 {
        Fixed30(raw)
    }

    pub const fn raw(self) -> i32 {
        self.0
    }

    pub fn from_real(value: Real) -> Fixed30 {
        let limit = 2 * Real::ONE.0;
        if value.0 >= limit {
            Fixed30(i32::MAX)
        } else if value.0 < -limit {
            Fixed30(i32::MIN)
        } else {
            Fixed30((value.0 << FIXED30_SHIFT) as i32)
        }
    }

    pub fn to_real(self) -> Real {
        Real((self.0 as i64 + (1 << (FIXED30_SHIFT - 1))) >> FIXED30_SHIFT)
    }
}
