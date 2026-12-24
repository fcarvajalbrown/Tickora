use super::vector::{
    dot_raw, in_unit_component_range, normalization_lift, normalize_by_length, real_from_dot_raw,
};
use super::*;
use crate::real::Real;
use crate::real::{FIXED30_ONE, Fixed30};
use crate::trig::normalize_component30;
use crate::wide::isqrt_u128;

pub fn is_normalized_quat(q: Quat) -> bool {
    if ![q.v.x, q.v.y, q.v.z, q.s]
        .into_iter()
        .all(in_unit_component_range)
    {
        return false;
    }
    let qq = q.v.x * q.v.x + q.v.y * q.v.y + q.v.z * q.v.z + q.s * q.s;
    (Real::ONE - qq).abs().raw() < 100
}

pub fn rotate_vector(q: Quat, v: Vec3) -> Vec3 {
    let t1 = cross(q.v, v);
    let t2 = mul_add(t1, q.s, v);
    let t3 = cross(q.v, t2);
    mul_add(v, fix!(2.0), t3)
}

pub fn inv_rotate_vector(q: Quat, v: Vec3) -> Vec3 {
    let t1 = cross(q.v, v);
    let t2 = mul_sub(t1, q.s, v);
    let t3 = cross(q.v, t2);
    mul_add(v, fix!(2.0), t3)
}

fn raw_product(a: Real, b: Real) -> i128 {
    a.raw() as i128 * b.raw() as i128
}

pub fn dot_quat(a: Quat, b: Quat) -> Real {
    real_from_dot_raw(dot_raw(a.v, b.v).wrapping_add(raw_product(a.s, b.s)))
}

pub fn mul_quat(q1: Quat, q2: Quat) -> Quat {
    let component = |a: Real, b: Real, c: Real, d: Real, v2: Real, v1: Real| {
        real_from_dot_raw(
            raw_product(a, b)
                .wrapping_sub(raw_product(c, d))
                .wrapping_add(raw_product(q1.s, v2))
                .wrapping_add(raw_product(q2.s, v1)),
        )
    };
    Quat {
        v: Vec3 {
            x: component(q1.v.y, q2.v.z, q1.v.z, q2.v.y, q2.v.x, q1.v.x),
            y: component(q1.v.z, q2.v.x, q1.v.x, q2.v.z, q2.v.y, q1.v.y),
            z: component(q1.v.x, q2.v.y, q1.v.y, q2.v.x, q2.v.z, q1.v.z),
        },
        s: real_from_dot_raw(raw_product(q1.s, q2.s).wrapping_sub(dot_raw(q1.v, q2.v))),
    }
}

pub fn inv_mul_quat(q1: Quat, q2: Quat) -> Quat {
    let component = |a: Real, b: Real, c: Real, d: Real, v2: Real, v1: Real| {
        real_from_dot_raw(
            raw_product(a, b)
                .wrapping_sub(raw_product(c, d))
                .wrapping_add(raw_product(q1.s, v2))
                .wrapping_sub(raw_product(q2.s, v1)),
        )
    };
    Quat {
        v: Vec3 {
            x: component(q2.v.y, q1.v.z, q2.v.z, q1.v.y, q2.v.x, q1.v.x),
            y: component(q2.v.z, q1.v.x, q2.v.x, q1.v.z, q2.v.y, q1.v.y),
            z: component(q2.v.x, q1.v.y, q2.v.y, q1.v.x, q2.v.z, q1.v.z),
        },
        s: real_from_dot_raw(raw_product(q1.s, q2.s).wrapping_add(dot_raw(q1.v, q2.v))),
    }
}

pub fn conjugate(q: Quat) -> Quat {
    Quat {
        v: Vec3 {
            x: -q.v.x,
            y: -q.v.y,
            z: -q.v.z,
        },
        s: q.s,
    }
}

pub fn negate_quat(q: Quat) -> Quat {
    Quat {
        v: Vec3 {
            x: -q.v.x,
            y: -q.v.y,
            z: -q.v.z,
        },
        s: -q.s,
    }
}

fn quat_length(q: Quat) -> u64 {
    isqrt_u128(dot_raw(q.v, q.v).wrapping_add(raw_product(q.s, q.s)) as u128)
}

fn map_quat(q: Quat, change: impl Fn(Real) -> Real) -> Quat {
    Quat {
        v: Vec3 {
            x: change(q.v.x),
            y: change(q.v.y),
            z: change(q.v.z),
        },
        s: change(q.s),
    }
}

pub fn normalize_quat(q: Quat) -> Quat {
    let length = quat_length(q);
    if length >= Real::HALF.raw() as u64 {
        return map_quat(q, |a| normalize_by_length(a.raw(), length));
    }
    let bits = [q.v.x, q.v.y, q.v.z, q.s]
        .into_iter()
        .fold(0, |bits, a| bits | a.raw().unsigned_abs());
    if bits == 0 {
        return QUAT_IDENTITY;
    }
    let lift = normalization_lift(bits);
    let lifted = map_quat(q, |a| Real::from_raw(a.raw() << lift));
    let length = quat_length(lifted);
    map_quat(lifted, |a| normalize_by_length(a.raw(), length))
}

pub fn integrate_rotation(q1: Quat, delta_rotation: Vec3) -> Quat {
    let mut qd = Quat {
        v: mul_sv(fix!(0.5), delta_rotation),
        s: fix!(0.0),
    };
    qd = mul_quat(qd, q1);
    let q2 = Quat {
        v: add(q1.v, qd.v),
        s: qd.s + q1.s,
    };
    normalize_quat(q2)
}

pub fn make_quat_from_axis_angle(axis: Vec3, radians: Real) -> Quat {
    debug_assert!(is_normalized(axis));
    let cs = compute_cos_sin(fix!(0.5) * radians);
    Quat {
        v: Vec3 {
            x: cs.sine * axis.x,
            y: cs.sine * axis.y,
            z: cs.sine * axis.z,
        },
        s: cs.cosine,
    }
}

pub fn get_axis_angle(radians: &mut Real, q: Quat) -> Vec3 {
    let length = length(q.v);
    *radians = fix!(2.0) * atan2(length, q.s);
    if length > Real::ZERO {
        normalize(q.v)
    } else {
        VEC3_ZERO
    }
}

pub fn get_quat_angle(q: Quat) -> Real {
    fix!(2.0) * atan2(length(q.v), q.s)
}

pub fn make_quat_from_matrix(m: &Matrix3) -> Quat {
    let c1 = m.cx;
    let c2 = m.cy;
    let c3 = m.cz;

    let q: Quat;

    let trace = m.cx.x + m.cy.y + m.cz.z;
    if trace >= fix!(0.0) {
        q = Quat {
            v: Vec3 {
                x: c2.z - c3.y,
                y: c3.x - c1.z,
                z: c1.y - c2.x,
            },
            s: trace + fix!(1.0),
        };
    } else if c1.x > c2.y && c1.x > c3.z {
        q = Quat {
            v: Vec3 {
                x: c1.x - c2.y - c3.z + fix!(1.0),
                y: c2.x + c1.y,
                z: c3.x + c1.z,
            },
            s: c2.z - c3.y,
        };
    } else if c2.y > c3.z {
        q = Quat {
            v: Vec3 {
                x: c1.y + c2.x,
                y: c2.y - c3.z - c1.x + fix!(1.0),
                z: c3.y + c2.z,
            },
            s: c3.x - c1.z,
        };
    } else {
        q = Quat {
            v: Vec3 {
                x: c1.z + c3.x,
                y: c2.z + c3.y,
                z: c3.z - c1.x - c2.y + fix!(1.0),
            },
            s: c1.y - c2.x,
        };
    }

    normalize_quat(q)
}

pub fn compute_quat_between_unit_vectors(v1: Vec3, v2: Vec3) -> Quat {
    debug_assert!(is_normalized(v1));
    debug_assert!(is_normalized(v2));

    let out: Quat;

    let mut m = lerp(v1, v2, fix!(0.5));

    if length_squared(m) > fix!(0.0001) {
        m = normalize(m);
        out = Quat {
            v: cross(v1, m),
            s: dot(v1, m),
        };
    } else {
        if abs_float(v1.x) > fix!(0.5) {
            out = Quat {
                v: Vec3 {
                    x: v1.y,
                    y: -v1.x,
                    z: fix!(0.0),
                },
                s: fix!(0.0),
            };
        } else {
            out = Quat {
                v: Vec3 {
                    x: fix!(0.0),
                    y: v1.z,
                    z: -v1.y,
                },
                s: fix!(0.0),
            };
        }
    }

    normalize_quat(out)
}

pub fn get_twist_angle(q: Quat) -> Real {
    let mut twist = if q.s < fix!(0.0) {
        atan2(-q.v.z, -q.s)
    } else {
        atan2(q.v.z, q.s)
    };
    twist *= fix!(2.0);
    debug_assert!(twist.abs().raw() <= PI.raw() + 2);
    twist
}

pub fn delta_quat_to_rotation(q: Quat, target: Quat) -> Vec3 {
    let mut s = q;
    if dot_quat(q, target) < fix!(0.0) {
        s = negate_quat(q);
    }

    let diff = Quat {
        v: sub(target.v, s.v),
        s: target.s - s.s,
    };
    let product = mul_quat(diff, conjugate(s));
    mul_sv(fix!(2.0), product.v)
}

pub fn get_swing_angle(q: Quat) -> Real {
    let x = length(Vec3::new(q.v.z, q.s, Real::ZERO));
    let y = length(Vec3::new(q.v.x, q.v.y, Real::ZERO));
    let swing = fix!(2.0) * atan2(y, x);
    debug_assert!(swing >= Real::ZERO && swing.raw() <= PI.raw() + 2);
    swing
}

pub fn nlerp(mut q1: Quat, q2: Quat, alpha: Real) -> Quat {
    debug_assert!((fix!(0.0)..=fix!(1.0)).contains(&alpha));
    if dot_quat(q1, q2) < fix!(0.0) {
        q1 = Quat {
            v: Vec3 {
                x: -q1.v.x,
                y: -q1.v.y,
                z: -q1.v.z,
            },
            s: -q1.s,
        };
    }

    let q = Quat {
        v: lerp(q1.v, q2.v, alpha),
        s: (fix!(1.0) - alpha) * q1.s + alpha * q2.s,
    };

    normalize_quat(q)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quat30 {
    pub x: Fixed30,
    pub y: Fixed30,
    pub z: Fixed30,
    pub w: Fixed30,
}

pub fn quat30_from_quat(q: Quat) -> Quat30 {
    Quat30 {
        x: Fixed30::from_real(q.v.x),
        y: Fixed30::from_real(q.v.y),
        z: Fixed30::from_real(q.v.z),
        w: Fixed30::from_real(q.s),
    }
}

pub fn quat_from_quat30(q: Quat30) -> Quat {
    Quat {
        v: Vec3 {
            x: q.x.to_real(),
            y: q.y.to_real(),
            z: q.z.to_real(),
        },
        s: q.w.to_real(),
    }
}

fn quat30_length_squared(q: Quat30) -> u128 {
    [q.x, q.y, q.z, q.w]
        .into_iter()
        .map(|a| (a.raw() as i128 * a.raw() as i128) as u128)
        .sum()
}

pub fn normalize_quat30(q: Quat30) -> Quat30 {
    let length_squared = quat30_length_squared(q);
    if length_squared == 0 {
        return Quat30 {
            x: Fixed30::from_raw(0),
            y: Fixed30::from_raw(0),
            z: Fixed30::from_raw(0),
            w: Fixed30::from_raw(FIXED30_ONE),
        };
    }
    let length = isqrt_u128(length_squared);
    Quat30 {
        x: normalize_component30(q.x.raw(), length),
        y: normalize_component30(q.y.raw(), length),
        z: normalize_component30(q.z.raw(), length),
        w: normalize_component30(q.w.raw(), length),
    }
}

pub fn is_normalized_quat30(q: Quat30) -> bool {
    quat30_length_squared(q).abs_diff(1 << 60) < 1 << 40
}

pub fn make_random_quat(random: &mut impl FnMut() -> Real) -> Quat {
    let mut point_in_disc = || {
        loop {
            let x = random();
            let y = random();
            let z = x * x + y * y;
            if z < Real::ONE && z != Real::ZERO {
                return (x, y, z);
            }
        }
    };
    let (x, y, z) = point_in_disc();
    let (u, v, w) = point_in_disc();
    let s = ((Real::ONE - z) / w).sqrt();
    normalize_quat(Quat {
        v: Vec3 { x, y, z: s * u },
        s: s * v,
    })
}
