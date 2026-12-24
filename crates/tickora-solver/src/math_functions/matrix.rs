use super::*;
use crate::real::Real;
use crate::wide::{
    U256, cofactor_i128, div_i128, div_shifted, div_shifted_256, div_shifted_wide, in_range_i128,
};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Mat2 {
    pub cx: Vec2,
    pub cy: Vec2,
}

pub const MAT2_ZERO: Mat2 = Mat2 {
    cx: Vec2 {
        x: fix!(0.0),
        y: fix!(0.0),
    },
    cy: Vec2 {
        x: fix!(0.0),
        y: fix!(0.0),
    },
};

pub fn det(m: Matrix3) -> Real {
    dot(m.cx, cross(m.cy, m.cz))
}

pub fn mul_mv(m: Matrix3, a: Vec3) -> Vec3 {
    Vec3 {
        x: m.cx.x * a.x + m.cy.x * a.y + m.cz.x * a.z,
        y: m.cx.y * a.x + m.cy.y * a.y + m.cz.y * a.z,
        z: m.cx.z * a.x + m.cy.z * a.y + m.cz.z * a.z,
    }
}

pub fn negate_mat3(a: Matrix3) -> Matrix3 {
    Matrix3 {
        cx: Vec3 {
            x: -a.cx.x,
            y: -a.cx.y,
            z: -a.cx.z,
        },
        cy: Vec3 {
            x: -a.cy.x,
            y: -a.cy.y,
            z: -a.cy.z,
        },
        cz: Vec3 {
            x: -a.cz.x,
            y: -a.cz.y,
            z: -a.cz.z,
        },
    }
}

pub fn add_mm(a: Matrix3, b: Matrix3) -> Matrix3 {
    Matrix3 {
        cx: Vec3 {
            x: a.cx.x + b.cx.x,
            y: a.cx.y + b.cx.y,
            z: a.cx.z + b.cx.z,
        },
        cy: Vec3 {
            x: a.cy.x + b.cy.x,
            y: a.cy.y + b.cy.y,
            z: a.cy.z + b.cy.z,
        },
        cz: Vec3 {
            x: a.cz.x + b.cz.x,
            y: a.cz.y + b.cz.y,
            z: a.cz.z + b.cz.z,
        },
    }
}

pub fn sub_mm(a: Matrix3, b: Matrix3) -> Matrix3 {
    Matrix3 {
        cx: Vec3 {
            x: a.cx.x - b.cx.x,
            y: a.cx.y - b.cx.y,
            z: a.cx.z - b.cx.z,
        },
        cy: Vec3 {
            x: a.cy.x - b.cy.x,
            y: a.cy.y - b.cy.y,
            z: a.cy.z - b.cy.z,
        },
        cz: Vec3 {
            x: a.cz.x - b.cz.x,
            y: a.cz.y - b.cz.y,
            z: a.cz.z - b.cz.z,
        },
    }
}

pub fn mul_sm(s: Real, a: Matrix3) -> Matrix3 {
    Matrix3 {
        cx: Vec3 {
            x: s * a.cx.x,
            y: s * a.cx.y,
            z: s * a.cx.z,
        },
        cy: Vec3 {
            x: s * a.cy.x,
            y: s * a.cy.y,
            z: s * a.cy.z,
        },
        cz: Vec3 {
            x: s * a.cz.x,
            y: s * a.cz.y,
            z: s * a.cz.z,
        },
    }
}

pub fn mul_mm(a: Matrix3, b: Matrix3) -> Matrix3 {
    Matrix3 {
        cx: mul_mv(a, b.cx),
        cy: mul_mv(a, b.cy),
        cz: mul_mv(a, b.cz),
    }
}

pub fn transpose(m: Matrix3) -> Matrix3 {
    Matrix3 {
        cx: Vec3 {
            x: m.cx.x,
            y: m.cy.x,
            z: m.cz.x,
        },
        cy: Vec3 {
            x: m.cx.y,
            y: m.cy.y,
            z: m.cz.y,
        },
        cz: Vec3 {
            x: m.cx.z,
            y: m.cy.z,
            z: m.cz.z,
        },
    }
}

const COFACTOR_LIMIT: i128 = 1 << 62;
const NUMERATOR_LIMIT: i128 = 1 << 110;

pub(crate) struct Cofactors {
    pub(crate) x: [i128; 3],
    pub(crate) y: [i128; 3],
    pub(crate) z: [i128; 3],
}

impl Cofactors {
    pub(crate) fn new(m: Matrix3) -> Cofactors {
        let cofactor =
            |a: Real, b: Real, c: Real, d: Real| cofactor_i128(a.raw(), b.raw(), c.raw(), d.raw());
        Cofactors {
            x: [
                cofactor(m.cy.y, m.cz.z, m.cy.z, m.cz.y),
                cofactor(m.cy.z, m.cz.x, m.cy.x, m.cz.z),
                cofactor(m.cy.x, m.cz.y, m.cy.y, m.cz.x),
            ],
            y: [
                cofactor(m.cz.y, m.cx.z, m.cz.z, m.cx.y),
                cofactor(m.cz.z, m.cx.x, m.cz.x, m.cx.z),
                cofactor(m.cz.x, m.cx.y, m.cz.y, m.cx.x),
            ],
            z: [
                cofactor(m.cx.y, m.cy.z, m.cx.z, m.cy.y),
                cofactor(m.cx.z, m.cy.x, m.cx.x, m.cy.z),
                cofactor(m.cx.x, m.cy.y, m.cx.y, m.cy.x),
            ],
        }
    }

    fn fit_in_128_bits(&self) -> bool {
        let fits = |row: &[i128; 3]| {
            row.iter()
                .all(|&value| in_range_i128(value, COFACTOR_LIMIT))
        };
        fits(&self.x) && fits(&self.y) && fits(&self.z)
    }

    fn determinant(&self, m: Matrix3) -> i128 {
        self.x[0] * m.cx.x.raw() as i128
            + self.y[0] * m.cy.x.raw() as i128
            + self.z[0] * m.cz.x.raw() as i128
    }

    pub(crate) fn wide_determinant(&self, m: Matrix3) -> U256 {
        U256::mul_i128_by_i64(self.x[0], m.cx.x.raw())
            .wrapping_add(U256::mul_i128_by_i64(self.y[0], m.cy.x.raw()))
            .wrapping_add(U256::mul_i128_by_i64(self.z[0], m.cz.x.raw()))
    }

    pub(crate) fn to_matrix(&self, divide: impl Fn(i128) -> i64) -> Matrix3 {
        let column = |index: usize| Vec3 {
            x: Real::from_raw(divide(self.x[index])),
            y: Real::from_raw(divide(self.y[index])),
            z: Real::from_raw(divide(self.z[index])),
        };
        Matrix3 {
            cx: column(0),
            cy: column(1),
            cz: column(2),
        }
    }

    pub(crate) fn wide_solve(&self, a: Vec3, shift: u32, determinant: U256) -> Vec3 {
        let solve = |row: &[i128; 3]| {
            let numerator = U256::mul_i128_by_i64(row[0], a.x.raw())
                .wrapping_add(U256::mul_i128_by_i64(row[1], a.y.raw()))
                .wrapping_add(U256::mul_i128_by_i64(row[2], a.z.raw()));
            Real::from_raw(div_shifted_256(numerator, shift, determinant))
        };
        Vec3 {
            x: solve(&self.x),
            y: solve(&self.y),
            z: solve(&self.z),
        }
    }
}

pub fn invert_matrix(m: Matrix3) -> Matrix3 {
    let cofactors = Cofactors::new(m);
    if cofactors.fit_in_128_bits() {
        let det = cofactors.determinant(m);
        if det == 0 {
            return MAT3_ZERO;
        }
        return cofactors.to_matrix(|value| div_shifted(value, 32, det));
    }
    let det = cofactors.wide_determinant(m);
    if det.is_zero() {
        return MAT3_ZERO;
    }
    cofactors.to_matrix(|value| div_shifted_wide(value, 32, det))
}

pub fn solve3(m: Matrix3, a: Vec3) -> Vec3 {
    let cofactors = Cofactors::new(m);
    if cofactors.fit_in_128_bits() {
        let det = cofactors.determinant(m);
        if det == 0 {
            return VEC3_ZERO;
        }
        let numerator = |row: &[i128; 3]| {
            (row[0] * a.x.raw() as i128)
                .wrapping_add(row[1] * a.y.raw() as i128)
                .wrapping_add(row[2] * a.z.raw() as i128)
        };
        let x = numerator(&cofactors.x);
        let y = numerator(&cofactors.y);
        let z = numerator(&cofactors.z);
        if in_range_i128(x, NUMERATOR_LIMIT)
            && in_range_i128(y, NUMERATOR_LIMIT)
            && in_range_i128(z, NUMERATOR_LIMIT)
        {
            return Vec3 {
                x: Real::from_raw(div_shifted(x, 16, det)),
                y: Real::from_raw(div_shifted(y, 16, det)),
                z: Real::from_raw(div_shifted(z, 16, det)),
            };
        }
    }
    let det = cofactors.wide_determinant(m);
    if det.is_zero() {
        return VEC3_ZERO;
    }
    cofactors.wide_solve(a, 16, det)
}

pub fn invert_t(m: Matrix3) -> Matrix3 {
    transpose(invert_matrix(m))
}

pub fn abs_matrix3(m: Matrix3) -> Matrix3 {
    Matrix3 {
        cx: abs(m.cx),
        cy: abs(m.cy),
        cz: abs(m.cz),
    }
}

pub fn make_matrix_from_quat(q: Quat) -> Matrix3 {
    let xx = q.v.x * q.v.x;
    let yy = q.v.y * q.v.y;
    let zz = q.v.z * q.v.z;
    let xy = q.v.x * q.v.y;
    let xz = q.v.x * q.v.z;
    let xw = q.v.x * q.s;
    let yz = q.v.y * q.v.z;
    let yw = q.v.y * q.s;
    let zw = q.v.z * q.s;

    Matrix3 {
        cx: Vec3 {
            x: fix!(1.0) - fix!(2.0) * (yy + zz),
            y: fix!(2.0) * (xy + zw),
            z: fix!(2.0) * (xz - yw),
        },
        cy: Vec3 {
            x: fix!(2.0) * (xy - zw),
            y: fix!(1.0) - fix!(2.0) * (xx + zz),
            z: fix!(2.0) * (yz + xw),
        },
        cz: Vec3 {
            x: fix!(2.0) * (xz + yw),
            y: fix!(2.0) * (yz - xw),
            z: fix!(1.0) - fix!(2.0) * (xx + yy),
        },
    }
}

pub fn steiner(mass: Real, origin: Vec3) -> Matrix3 {
    let ixx = mass * (origin.y * origin.y + origin.z * origin.z);
    let iyy = mass * (origin.x * origin.x + origin.z * origin.z);
    let izz = mass * (origin.x * origin.x + origin.y * origin.y);
    let ixy = -mass * origin.x * origin.y;
    let ixz = -mass * origin.x * origin.z;
    let iyz = -mass * origin.y * origin.z;

    let mut out = MAT3_ZERO;
    out.cx.x = ixx;
    out.cy.x = ixy;
    out.cz.x = ixz;
    out.cx.y = ixy;
    out.cy.y = iyy;
    out.cz.y = iyz;
    out.cx.z = ixz;
    out.cy.z = iyz;
    out.cz.z = izz;

    out
}

pub fn mul_mv2(m: Mat2, a: Vec2) -> Vec2 {
    Vec2 {
        x: m.cx.x * a.x + m.cy.x * a.y,
        y: m.cx.y * a.x + m.cy.y * a.y,
    }
}

pub fn mul_mm2(m1: Mat2, m2: Mat2) -> Mat2 {
    Mat2 {
        cx: mul_mv2(m1, m2.cx),
        cy: mul_mv2(m1, m2.cy),
    }
}

pub fn invert2(m: Mat2) -> Mat2 {
    let det = cofactor_i128(m.cx.x.raw(), m.cy.y.raw(), m.cx.y.raw(), m.cy.x.raw());
    if det == 0 {
        return MAT2_ZERO;
    }
    let divide = |value: Real| Real::from_raw(div_i128((value.raw() as i128) << 32, det) as i64);
    Mat2 {
        cx: Vec2 {
            x: divide(m.cy.y),
            y: divide(-m.cx.y),
        },
        cy: Vec2 {
            x: divide(-m.cy.x),
            y: divide(m.cx.x),
        },
    }
}

pub fn solve2(m: Mat2, b: Vec2) -> Vec2 {
    let det = cofactor_i128(m.cx.x.raw(), m.cy.y.raw(), m.cx.y.raw(), m.cy.x.raw());
    if det <= 0 {
        return VEC2_ZERO;
    }
    let x = cofactor_i128(m.cy.y.raw(), b.x.raw(), m.cy.x.raw(), b.y.raw());
    let y = cofactor_i128(m.cx.x.raw(), b.y.raw(), m.cx.y.raw(), b.x.raw());
    Vec2 {
        x: Real::from_raw(div_i128(x << 16, det) as i64),
        y: Real::from_raw(div_i128(y << 16, det) as i64),
    }
}

pub fn skew(v: Vec3) -> Matrix3 {
    Matrix3 {
        cx: Vec3 {
            x: fix!(0.0),
            y: v.z,
            z: -v.y,
        },
        cy: Vec3 {
            x: -v.z,
            y: fix!(0.0),
            z: v.x,
        },
        cz: Vec3 {
            x: v.y,
            y: -v.x,
            z: fix!(0.0),
        },
    }
}

pub fn skew_sandwich(m: Matrix3, r: Vec3) -> Matrix3 {
    let t = Matrix3 {
        cx: Vec3 {
            x: m.cy.x * r.z + m.cz.x * -r.y,
            y: m.cy.y * r.z + m.cz.y * -r.y,
            z: m.cy.z * r.z + m.cz.z * -r.y,
        },
        cy: Vec3 {
            x: m.cx.x * -r.z + m.cz.x * r.x,
            y: m.cx.y * -r.z + m.cz.y * r.x,
            z: m.cx.z * -r.z + m.cz.z * r.x,
        },
        cz: Vec3 {
            x: m.cx.x * r.y + m.cy.x * -r.x,
            y: m.cx.y * r.y + m.cy.y * -r.x,
            z: m.cx.z * r.y + m.cy.z * -r.x,
        },
    };
    let row = |c: Vec3| Vec3 {
        x: -r.z * c.y + r.y * c.z,
        y: r.z * c.x + -r.x * c.z,
        z: -r.y * c.x + r.x * c.y,
    };
    Matrix3 {
        cx: row(t.cx),
        cy: row(t.cy),
        cz: row(t.cz),
    }
}
