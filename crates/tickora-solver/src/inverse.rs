use crate::math_functions::{
    Cofactors, MAT2_ZERO, MAT3_ZERO, Mat2, Matrix3, Quat, VEC2_ZERO, VEC3_ZERO, Vec2, Vec3, add_mm,
    dot, make_matrix_from_quat, mul_mm, mul_mv, negate_mat3, rotate_inertia, skew_sandwich,
    transpose,
};
use crate::real::{FRACTION_BITS, Real};
use crate::wide::{U256, cofactor_i128, div_shifted, div_shifted_wide, in_range_i128};
use std::ops::{Add, AddAssign, Mul, Neg, Sub};

pub const INVERSE_FRACTION_BITS: u32 = 40;
pub const INVERSE_EXTRA_BITS: u32 = INVERSE_FRACTION_BITS - FRACTION_BITS;
const UNIT_SHIFT: u32 = FRACTION_BITS + INVERSE_FRACTION_BITS;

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
pub struct Inverse(i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct InverseVec3 {
    pub x: Inverse,
    pub y: Inverse,
    pub z: Inverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct InverseMatrix3 {
    pub cx: InverseVec3,
    pub cy: InverseVec3,
    pub cz: InverseVec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InverseVec2 {
    pub x: Inverse,
    pub y: Inverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InverseMat2 {
    pub cx: InverseVec2,
    pub cy: InverseVec2,
}

impl Inverse {
    pub const ZERO: Inverse = Inverse(0);
    pub const EPSILON: Inverse = Inverse(1);
    pub const MAX: Inverse = Inverse(i64::MAX);

    pub const fn from_raw(raw: i64) -> Inverse {
        Inverse(raw)
    }

    pub const fn raw(self) -> i64 {
        self.0
    }

    const fn same_bits(self) -> Real {
        Real::from_raw(self.0)
    }

    const fn from_same_bits(value: Real) -> Inverse {
        Inverse(value.raw())
    }
}

impl InverseVec3 {
    pub const ZERO: InverseVec3 = InverseVec3 {
        x: Inverse::ZERO,
        y: Inverse::ZERO,
        z: Inverse::ZERO,
    };

    fn same_bits(self) -> Vec3 {
        Vec3 {
            x: self.x.same_bits(),
            y: self.y.same_bits(),
            z: self.z.same_bits(),
        }
    }

    fn from_same_bits(v: Vec3) -> InverseVec3 {
        InverseVec3 {
            x: Inverse::from_same_bits(v.x),
            y: Inverse::from_same_bits(v.y),
            z: Inverse::from_same_bits(v.z),
        }
    }
}

impl InverseMatrix3 {
    pub const ZERO: InverseMatrix3 = InverseMatrix3 {
        cx: InverseVec3::ZERO,
        cy: InverseVec3::ZERO,
        cz: InverseVec3::ZERO,
    };

    pub fn trace(self) -> Inverse {
        self.cx.x + self.cy.y + self.cz.z
    }

    fn same_bits(self) -> Matrix3 {
        Matrix3 {
            cx: self.cx.same_bits(),
            cy: self.cy.same_bits(),
            cz: self.cz.same_bits(),
        }
    }

    fn from_same_bits(m: Matrix3) -> InverseMatrix3 {
        InverseMatrix3 {
            cx: InverseVec3::from_same_bits(m.cx),
            cy: InverseVec3::from_same_bits(m.cy),
            cz: InverseVec3::from_same_bits(m.cz),
        }
    }
}

impl Add for Inverse {
    type Output = Inverse;
    fn add(self, other: Inverse) -> Inverse {
        Inverse(self.0 + other.0)
    }
}

impl Sub for Inverse {
    type Output = Inverse;
    fn sub(self, other: Inverse) -> Inverse {
        Inverse(self.0 - other.0)
    }
}

impl Neg for Inverse {
    type Output = Inverse;
    fn neg(self) -> Inverse {
        Inverse(-self.0)
    }
}

impl AddAssign for Inverse {
    fn add_assign(&mut self, other: Inverse) {
        *self = *self + other;
    }
}

impl Mul<Real> for Inverse {
    type Output = Inverse;
    fn mul(self, factor: Real) -> Inverse {
        Inverse::from_same_bits(self.same_bits() * factor)
    }
}

pub fn inv_from_fixed(a: Real) -> Inverse {
    let raw = a.raw() << INVERSE_EXTRA_BITS;
    debug_assert!(raw >> INVERSE_EXTRA_BITS == a.raw(), "inverse out of range");
    Inverse(raw)
}

pub fn fixed_from_inv(a: Inverse) -> Real {
    Real::from_raw(a.0 >> INVERSE_EXTRA_BITS)
}

pub fn inv_from_ratio(a: Real) -> Inverse {
    if a == Real::ZERO {
        return Inverse::ZERO;
    }
    Inverse((1i64 << UNIT_SHIFT) / a.raw())
}

pub fn inv_reciprocal(k: Inverse) -> Real {
    if k == Inverse::ZERO {
        return Real::ZERO;
    }
    Real::from_raw((1i64 << UNIT_SHIFT) / k.0)
}

pub fn inv_mul(a: Inverse, b: Real) -> Real {
    let half = 1i128 << (INVERSE_FRACTION_BITS - 1);
    let rounded = (a.0 as i128 * b.raw() as i128 + half) >> INVERSE_FRACTION_BITS;
    debug_assert!(
        rounded as i64 as i128 == rounded,
        "inverse product out of range"
    );
    Real::from_raw(rounded as i64)
}

pub fn inv_mul_sv(a: Inverse, v: Vec3) -> Vec3 {
    Vec3 {
        x: inv_mul(a, v.x),
        y: inv_mul(a, v.y),
        z: inv_mul(a, v.z),
    }
}

pub fn inv_mul_vs(v: InverseVec3, factor: Real) -> Vec3 {
    Vec3 {
        x: inv_mul(v.x, factor),
        y: inv_mul(v.y, factor),
        z: inv_mul(v.z, factor),
    }
}

pub fn inv_mul_mv(m: InverseMatrix3, v: Vec3) -> Vec3 {
    Vec3 {
        x: inv_mul(m.cx.x, v.x) + inv_mul(m.cy.x, v.y) + inv_mul(m.cz.x, v.z),
        y: inv_mul(m.cx.y, v.x) + inv_mul(m.cy.y, v.y) + inv_mul(m.cz.y, v.z),
        z: inv_mul(m.cx.z, v.x) + inv_mul(m.cy.z, v.y) + inv_mul(m.cz.z, v.z),
    }
}

pub fn fixed_from_inv_matrix(m: InverseMatrix3) -> Matrix3 {
    let column = |v: InverseVec3| Vec3 {
        x: fixed_from_inv(v.x),
        y: fixed_from_inv(v.y),
        z: fixed_from_inv(v.z),
    };
    Matrix3 {
        cx: column(m.cx),
        cy: column(m.cy),
        cz: column(m.cz),
    }
}

pub fn scaled_mul_mv(m: InverseMatrix3, v: Vec3) -> InverseVec3 {
    InverseVec3::from_same_bits(mul_mv(m.same_bits(), v))
}

pub fn scaled_dot(a: InverseVec3, b: Vec3) -> Inverse {
    Inverse::from_same_bits(dot(a.same_bits(), b))
}

pub fn scaled_add_mm(a: InverseMatrix3, b: InverseMatrix3) -> InverseMatrix3 {
    InverseMatrix3::from_same_bits(add_mm(a.same_bits(), b.same_bits()))
}

pub fn scaled_skew_sandwich(m: InverseMatrix3, r: Vec3) -> InverseMatrix3 {
    InverseMatrix3::from_same_bits(skew_sandwich(m.same_bits(), r))
}

pub fn scaled_rotate_inertia(q: Quat, m: InverseMatrix3) -> InverseMatrix3 {
    InverseMatrix3::from_same_bits(rotate_inertia(q, m.same_bits()))
}

pub fn scaled_point_mass(
    mass_a: Inverse,
    inertia_a: InverseMatrix3,
    arm_a: Vec3,
    mass_b: Inverse,
    inertia_b: InverseMatrix3,
    arm_b: Vec3,
) -> InverseMatrix3 {
    let turning = add_mm(
        skew_sandwich(inertia_a.same_bits(), arm_a),
        skew_sandwich(inertia_b.same_bits(), arm_b),
    );
    let mut k = InverseMatrix3::from_same_bits(negate_mat3(turning));
    k.cx.x += mass_a + mass_b;
    k.cy.y += mass_a + mass_b;
    k.cz.z += mass_a + mass_b;
    k
}

pub fn inverse_mass(mass: Real) -> Inverse {
    if mass <= Real::ZERO {
        return Inverse::ZERO;
    }
    inv_from_ratio(mass).max(Inverse::EPSILON)
}

pub fn world_inverse_inertia(q: Quat, local: InverseMatrix3) -> InverseMatrix3 {
    let rotation = make_matrix_from_quat(q);
    let turned = mul_mm(rotation, local.same_bits());
    InverseMatrix3::from_same_bits(mul_mm(turned, transpose(rotation)))
}

fn invert_same_bits(m: Matrix3) -> Matrix3 {
    let cofactors = Cofactors::new(m);
    let det = cofactors.wide_determinant(m);
    if det.is_zero() {
        return MAT3_ZERO;
    }
    cofactors.to_matrix(|value| div_shifted_wide(value, UNIT_SHIFT, det))
}

pub fn inverse_of_matrix(m: Matrix3) -> InverseMatrix3 {
    InverseMatrix3::from_same_bits(invert_same_bits(m))
}

pub fn matrix_of_inverse(m: InverseMatrix3) -> Matrix3 {
    invert_same_bits(m.same_bits())
}

pub fn solve3_across_scales(m: InverseMatrix3, a: Vec3) -> Vec3 {
    if a == VEC3_ZERO {
        return VEC3_ZERO;
    }
    let m = m.same_bits();
    let cofactors = Cofactors::new(m);
    let det = cofactors.wide_determinant(m);
    if det.is_zero() {
        return VEC3_ZERO;
    }
    cofactors.wide_solve(a, INVERSE_FRACTION_BITS, det)
}

pub fn invert2_across_scales(m: InverseMat2) -> Mat2 {
    let det = cofactor_i128(m.cx.x.0, m.cy.y.0, m.cx.y.0, m.cy.x.0);
    if det == 0 {
        return MAT2_ZERO;
    }
    let divide = |raw: i64| Real::from_raw(div_shifted(raw as i128, UNIT_SHIFT, det));
    Mat2 {
        cx: Vec2 {
            x: divide(m.cy.y.0),
            y: divide(-m.cx.y.0),
        },
        cy: Vec2 {
            x: divide(-m.cy.x.0),
            y: divide(m.cx.x.0),
        },
    }
}

pub fn solve2_across_scales(m: InverseMat2, b: Vec2) -> Vec2 {
    let det = cofactor_i128(m.cx.x.0, m.cy.y.0, m.cx.y.0, m.cy.x.0);
    if det <= 0 {
        return VEC2_ZERO;
    }
    let x = cofactor_i128(m.cy.y.0, b.x.raw(), m.cy.x.0, b.y.raw());
    let y = cofactor_i128(m.cx.x.0, b.y.raw(), m.cx.y.0, b.x.raw());
    let limit = 1i128 << (127 - INVERSE_FRACTION_BITS);
    let fits = in_range_i128(x, limit) && in_range_i128(y, limit);
    let divide = |numerator: i128| {
        Real::from_raw(if fits {
            div_shifted(numerator, INVERSE_FRACTION_BITS, det)
        } else {
            div_shifted_wide(numerator, INVERSE_FRACTION_BITS, U256::from_i128(det))
        })
    };
    Vec2 {
        x: divide(x),
        y: divide(y),
    }
}
