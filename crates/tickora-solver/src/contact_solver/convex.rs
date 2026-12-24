use super::prepare::effective_mass;
use super::{ContactConstraint, friction_scale, rolling_scale};
use crate::body::BodyState;
use crate::constants::MAX_MANIFOLD_POINTS;
use crate::inverse::{
    Inverse, InverseMatrix3, InverseVec3, inv_mul_mv, inv_mul_sv, inv_mul_vs, scaled_dot,
    scaled_mul_mv,
};
use crate::math_functions::{
    Mat2, Matrix3, Quat, VEC3_ZERO, Vec2, Vec3, add, blend2, clamp_float, cross, dot, dot_raw,
    mul_sv, real_from_dot_raw, sub, sub2,
};
use crate::real::{FRACTION_BITS, Real};
use crate::solver::StepContext;

const CONTACTS_PER_GROUP: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ConvexRow {
    pub rn_a: Vec3,
    pub rn_b: Vec3,
    pub inv_rn_a: InverseVec3,
    pub inv_rn_b: InverseVec3,
    pub separation: Real,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConvexRows {
    pub rows: [ConvexRow; MAX_MANIFOLD_POINTS],
    pub mass_normal_a: InverseVec3,
    pub mass_normal_b: InverseVec3,
    pub inv_normal_a: InverseVec3,
    pub inv_normal_b: InverseVec3,
    pub rt_a1: Vec3,
    pub rt_a2: Vec3,
    pub rt_b1: Vec3,
    pub rt_b2: Vec3,
    pub separation_generation: i32,
    pub group_rolls: bool,
}

fn scaled_mul_sv(s: Inverse, v: Vec3) -> InverseVec3 {
    InverseVec3 {
        x: s * v.x,
        y: s * v.y,
        z: s * v.z,
    }
}

fn mirror_inverse(m: InverseMatrix3) -> InverseMatrix3 {
    let mut mirrored = m;
    mirrored.cy.x = m.cx.y;
    mirrored.cz.x = m.cx.z;
    mirrored.cz.y = m.cy.z;
    mirrored
}

fn mirror(m: Matrix3) -> Matrix3 {
    let mut mirrored = m;
    mirrored.cy.x = m.cx.y;
    mirrored.cz.x = m.cx.z;
    mirrored.cz.y = m.cy.z;
    mirrored
}

fn narrow(v: Vec3) -> Vec3 {
    let limit = Real::from_raw(i32::MAX as i64);
    let fit = |x: Real| {
        debug_assert!(-limit <= x && x <= limit);
        clamp_float(x, -limit, limit)
    };
    Vec3 {
        x: fit(v.x),
        y: fit(v.y),
        z: fit(v.z),
    }
}

fn rotation_rows(q: Quat) -> [Vec3; 3] {
    let product = |a: Real, b: Real| a.raw() as i128 * b.raw() as i128;
    let one = (Real::ONE.raw() as i128) << FRACTION_BITS;
    let doubled = |raw: i128| real_from_dot_raw(raw << 1);
    let (x, y, z, s) = (q.v.x, q.v.y, q.v.z, q.s);
    let diagonal =
        |a: Real, b: Real| real_from_dot_raw(one - ((product(a, a) + product(b, b)) << 1));
    [
        Vec3 {
            x: diagonal(y, z),
            y: doubled(product(x, y) - product(z, s)),
            z: doubled(product(x, z) + product(y, s)),
        },
        Vec3 {
            x: doubled(product(x, y) + product(z, s)),
            y: diagonal(x, z),
            z: doubled(product(y, z) - product(x, s)),
        },
        Vec3 {
            x: doubled(product(x, z) - product(y, s)),
            y: doubled(product(y, z) + product(x, s)),
            z: diagonal(x, y),
        },
    ]
}

fn mul_rows(rows: &[Vec3; 3], v: Vec3) -> Vec3 {
    Vec3 {
        x: dot(rows[0], v),
        y: dot(rows[1], v),
        z: dot(rows[2], v),
    }
}

fn relative_velocity(dv: Vec3, axis: Vec3, w_b: Vec3, arm_b: Vec3, w_a: Vec3, arm_a: Vec3) -> Real {
    real_from_dot_raw(dot_raw(dv, axis) + dot_raw(w_b, arm_b) - dot_raw(w_a, arm_a))
}

fn mul_mv2_rounding_once(m: Mat2, v: Vec2) -> Vec2 {
    let along = |a: Real, b: Real| {
        real_from_dot_raw(a.raw() as i128 * v.x.raw() as i128 + b.raw() as i128 * v.y.raw() as i128)
    };
    Vec2 {
        x: along(m.cx.x, m.cx.y),
        y: along(m.cx.y, m.cy.y),
    }
}

struct Separations {
    rows_a: [Vec3; 3],
    rows_b: [Vec3; 3],
    dp: Vec3,
    normal: Vec3,
}

impl Separations {
    fn new(state_a: &BodyState, state_b: &BodyState, normal: Vec3) -> Separations {
        Separations {
            rows_a: rotation_rows(state_a.delta_rotation),
            rows_b: rotation_rows(state_b.delta_rotation),
            dp: sub(state_b.delta_position, state_a.delta_position),
            normal,
        }
    }

    fn at(&self, r_a: Vec3, r_b: Vec3, base: Real) -> Real {
        let turned = sub(mul_rows(&self.rows_b, r_b), mul_rows(&self.rows_a, r_a));
        dot(self.normal, add(self.dp, turned)) + base
    }
}

impl ConvexRows {
    pub fn prepare(contact: &mut ContactConstraint) -> ConvexRows {
        let ContactConstraint {
            constraints,
            body_a,
            body_b,
            rolling_mass,
            ..
        } = contact;
        let constraint = &mut constraints[0];
        let normal = constraint.normal;

        let mut rows = [ConvexRow::default(); MAX_MANIFOLD_POINTS];
        let point_count = constraint.point_count as usize;
        for (row, cp) in rows.iter_mut().zip(&mut constraint.points[..point_count]) {
            let rn_a = cross(cp.r_a, normal);
            let rn_b = cross(cp.r_b, normal);
            row.inv_rn_a = scaled_mul_mv(body_a.inv_inertia, rn_a);
            row.inv_rn_b = scaled_mul_mv(body_b.inv_inertia, rn_b);
            row.rn_a = narrow(rn_a);
            row.rn_b = narrow(rn_b);
            cp.r_a = narrow(cp.r_a);
            cp.r_b = narrow(cp.r_b);
        }

        let inv_normal_a = scaled_mul_mv(body_a.inv_inertia, normal);
        let inv_normal_b = scaled_mul_mv(body_b.inv_inertia, normal);
        constraint.twist_mass =
            effective_mass(scaled_dot(inv_normal_a, normal) + scaled_dot(inv_normal_b, normal));

        let prepared = ConvexRows {
            rows,
            mass_normal_a: scaled_mul_sv(body_a.inv_mass, normal),
            mass_normal_b: scaled_mul_sv(body_b.inv_mass, normal),
            inv_normal_a,
            inv_normal_b,
            rt_a1: narrow(cross(constraint.center_a, constraint.tangent1)),
            rt_a2: narrow(cross(constraint.center_a, constraint.tangent2)),
            rt_b1: narrow(cross(constraint.center_b, constraint.tangent1)),
            rt_b2: narrow(cross(constraint.center_b, constraint.tangent2)),
            separation_generation: -1,
            group_rolls: false,
        };

        body_a.inv_inertia = mirror_inverse(body_a.inv_inertia);
        body_b.inv_inertia = mirror_inverse(body_b.inv_inertia);
        *rolling_mass = mirror(*rolling_mass);
        prepared
    }

    pub fn share_rolling(contacts: &mut [ContactConstraint]) {
        for group in contacts.chunks_mut(CONTACTS_PER_GROUP) {
            let group_rolls = group
                .iter()
                .any(|contact| contact.rolling_resistance != fix!(0.0));
            for contact in group {
                if let Some(convex) = &mut contact.convex {
                    convex.group_rolls = group_rolls;
                }
            }
        }
    }
}

pub fn warm_start_convex(contact: &ContactConstraint, rows: &ConvexRows, states: &mut [BodyState]) {
    let (body_a, body_b) = (&contact.body_a, &contact.body_b);
    let state_a = body_a.state(states);
    let state_b = body_b.state(states);
    let mut v_a = state_a.linear_velocity;
    let mut w_a = state_a.angular_velocity;
    let mut v_b = state_b.linear_velocity;
    let mut w_b = state_b.angular_velocity;

    let constraint = &contact.constraints[0];
    let point_count = constraint.point_count as usize;
    for (cp, row) in constraint.points[..point_count].iter().zip(&rows.rows) {
        v_a = sub(v_a, inv_mul_vs(rows.mass_normal_a, cp.normal_impulse));
        w_a = sub(w_a, inv_mul_vs(row.inv_rn_a, cp.normal_impulse));
        v_b = add(v_b, inv_mul_vs(rows.mass_normal_b, cp.normal_impulse));
        w_b = add(w_b, inv_mul_vs(row.inv_rn_b, cp.normal_impulse));
    }

    let friction = constraint.friction_impulse;
    let p = blend2(
        friction.x,
        constraint.tangent1,
        friction.y,
        constraint.tangent2,
    );
    let l_a = blend2(friction.x, rows.rt_a1, friction.y, rows.rt_a2);
    let l_b = blend2(friction.x, rows.rt_b1, friction.y, rows.rt_b2);
    w_a = sub(w_a, inv_mul_mv(body_a.inv_inertia, l_a));
    v_a = sub(v_a, inv_mul_sv(body_a.inv_mass, p));
    w_b = add(w_b, inv_mul_mv(body_b.inv_inertia, l_b));
    v_b = add(v_b, inv_mul_sv(body_b.inv_mass, p));

    w_a = sub(w_a, inv_mul_vs(rows.inv_normal_a, constraint.twist_impulse));
    w_b = add(w_b, inv_mul_vs(rows.inv_normal_b, constraint.twist_impulse));

    let rolling = constraint.rolling_impulse;
    w_a = sub(w_a, inv_mul_mv(body_a.inv_inertia, rolling));
    w_b = add(w_b, inv_mul_mv(body_b.inv_inertia, rolling));

    body_a.store_velocity(states, v_a, w_a);
    body_b.store_velocity(states, v_b, w_b);
}

pub fn solve_convex(
    contact: &mut ContactConstraint,
    rows: &mut ConvexRows,
    states: &mut [BodyState],
    context: &StepContext,
    use_bias: bool,
) {
    let (body_a, body_b) = (contact.body_a, contact.body_b);
    let state_a = body_a.state(states);
    let state_b = body_b.state(states);
    let mut v_a = state_a.linear_velocity;
    let mut w_a = state_a.angular_velocity;
    let mut v_b = state_b.linear_velocity;
    let mut w_b = state_b.angular_velocity;

    let constraint = &mut contact.constraints[0];
    let normal = constraint.normal;
    let point_count = constraint.point_count as usize;

    if rows.separation_generation != context.position_generation {
        let separations = Separations::new(&state_a, &state_b, normal);
        for (row, cp) in rows.rows.iter_mut().zip(&constraint.points[..point_count]) {
            row.separation = separations.at(cp.r_a, cp.r_b, cp.base_separation);
        }
        rows.separation_generation = context.position_generation;
    }

    let softness = contact.softness;
    let bias_rate = softness.mass_scale * softness.bias_rate;
    let mut total_normal_impulse = fix!(0.0);
    let mut total_twist_limit = fix!(0.0);

    for (cp, row) in constraint.points[..point_count].iter_mut().zip(&rows.rows) {
        let s = row.separation;
        let mut bias = fix!(0.0);
        let mut mass_scale = fix!(1.0);
        let mut impulse_scale = fix!(0.0);
        if s > fix!(0.0) {
            bias = s * context.inv_h;
        } else if use_bias {
            bias = (bias_rate * s).max(-context.contact_speed);
            mass_scale = softness.mass_scale;
            impulse_scale = softness.impulse_scale;
        }

        let vn = relative_velocity(sub(v_b, v_a), normal, w_b, row.rn_b, w_a, row.rn_a);
        let neg_impulse =
            cp.normal_mass * (mass_scale * vn + bias) + impulse_scale * cp.normal_impulse;
        let new_impulse = (cp.normal_impulse - neg_impulse).max(fix!(0.0));
        let delta_impulse = new_impulse - cp.normal_impulse;
        cp.normal_impulse = new_impulse;
        if !use_bias {
            cp.total_normal_impulse += new_impulse;
        }
        total_normal_impulse += new_impulse;
        total_twist_limit += cp.lever_arm * new_impulse;

        v_a = sub(v_a, inv_mul_vs(rows.mass_normal_a, delta_impulse));
        w_a = sub(w_a, inv_mul_vs(row.inv_rn_a, delta_impulse));
        v_b = add(v_b, inv_mul_vs(rows.mass_normal_b, delta_impulse));
        w_b = add(w_b, inv_mul_vs(row.inv_rn_b, delta_impulse));
    }

    if !use_bias {
        if rows.group_rolls {
            let old_impulse = constraint.rolling_impulse;
            let rolling_mass = &contact.rolling_mass;
            let slip = sub(w_a, w_b);
            let delta_impulse = Vec3 {
                x: dot(rolling_mass.cx, slip),
                y: dot(rolling_mass.cy, slip),
                z: dot(rolling_mass.cz, slip),
            };
            let mut new_impulse = add(old_impulse, delta_impulse);
            let max_impulse = contact.rolling_resistance * total_normal_impulse;
            if contact.rolling_resistance <= fix!(0.0) {
                new_impulse = VEC3_ZERO;
            } else if let Some(scale) = rolling_scale(new_impulse, max_impulse, Real::EPSILON) {
                new_impulse = mul_sv(scale, new_impulse);
            }
            constraint.rolling_impulse = new_impulse;
            let delta_impulse = sub(new_impulse, old_impulse);
            w_a = sub(w_a, inv_mul_mv(body_a.inv_inertia, delta_impulse));
            w_b = add(w_b, inv_mul_mv(body_b.inv_inertia, delta_impulse));
        }

        {
            let twist_speed = dot(normal, sub(w_b, w_a));
            let max_impulse = contact.friction * total_twist_limit;
            let old_impulse = constraint.twist_impulse;
            constraint.twist_impulse = clamp_float(
                old_impulse - constraint.twist_mass * twist_speed,
                -max_impulse,
                max_impulse,
            );
            let delta_impulse = constraint.twist_impulse - old_impulse;
            w_a = sub(w_a, inv_mul_vs(rows.inv_normal_a, delta_impulse));
            w_b = add(w_b, inv_mul_vs(rows.inv_normal_b, delta_impulse));
        }

        {
            let tangent1 = constraint.tangent1;
            let tangent2 = constraint.tangent2;
            let dv = sub(v_b, v_a);
            let vt = Vec2 {
                x: relative_velocity(dv, tangent1, w_b, rows.rt_b1, w_a, rows.rt_a1)
                    - constraint.tangent_velocity1,
                y: relative_velocity(dv, tangent2, w_b, rows.rt_b2, w_a, rows.rt_a2)
                    - constraint.tangent_velocity2,
            };

            let old_impulse = constraint.friction_impulse;
            let mut new_impulse = sub2(
                old_impulse,
                mul_mv2_rounding_once(constraint.tangent_mass, vt),
            );
            let max_impulse = contact.friction * total_normal_impulse;
            if let Some(scale) = friction_scale(new_impulse, max_impulse, Real::EPSILON) {
                new_impulse.x *= scale;
                new_impulse.y *= scale;
            }
            constraint.friction_impulse = new_impulse;

            let delta = sub2(new_impulse, old_impulse);
            let p = blend2(delta.x, tangent1, delta.y, tangent2);
            let l_a = blend2(delta.x, rows.rt_a1, delta.y, rows.rt_a2);
            let l_b = blend2(delta.x, rows.rt_b1, delta.y, rows.rt_b2);
            w_a = sub(w_a, inv_mul_mv(body_a.inv_inertia, l_a));
            v_a = sub(v_a, inv_mul_sv(body_a.inv_mass, p));
            w_b = add(w_b, inv_mul_mv(body_b.inv_inertia, l_b));
            v_b = add(v_b, inv_mul_sv(body_b.inv_mass, p));
        }
    }

    body_a.store_velocity(states, v_a, w_a);
    body_b.store_velocity(states, v_b, w_b);
}

pub fn restitute_convex(
    contact: &mut ContactConstraint,
    rows: &ConvexRows,
    states: &mut [BodyState],
    context: &StepContext,
    threshold: Real,
) {
    let restitution = contact.restitution;
    let (body_a, body_b) = (contact.body_a, contact.body_b);
    let state_a = body_a.state(states);
    let state_b = body_b.state(states);
    let mut v_a = state_a.linear_velocity;
    let mut w_a = state_a.angular_velocity;
    let mut v_b = state_b.linear_velocity;
    let mut w_b = state_b.angular_velocity;
    let inv_i_a = body_a.current_inverse_inertia(states);
    let inv_i_b = body_b.current_inverse_inertia(states);

    let constraint = &mut contact.constraints[0];
    let normal = constraint.normal;
    let point_count = constraint.point_count as usize;
    let separations = Separations::new(&state_a, &state_b, normal);

    for (cp, row) in constraint.points[..point_count].iter_mut().zip(&rows.rows) {
        let inv_rn_a = scaled_mul_mv(inv_i_a, row.rn_a);
        let inv_rn_b = scaled_mul_mv(inv_i_b, row.rn_b);
        let k_normal = body_a.inv_mass
            + body_b.inv_mass
            + scaled_dot(inv_rn_a, row.rn_a)
            + scaled_dot(inv_rn_b, row.rn_b);
        let normal_mass = if cp.normal_mass > fix!(0.0) {
            effective_mass(k_normal)
        } else {
            fix!(0.0)
        };

        let compression_impulse = cp.total_normal_impulse - cp.restitution_impulse;
        let armed = restitution > fix!(0.0)
            && cp.relative_velocity < -threshold
            && compression_impulse > fix!(0.0);
        let velocity_bias = if armed {
            restitution * cp.relative_velocity
        } else {
            let s = separations.at(cp.r_a, cp.r_b, cp.base_separation);
            (s * context.inv_h).max(fix!(0.0))
        };

        let vn = relative_velocity(sub(v_b, v_a), normal, w_b, row.rn_b, w_a, row.rn_a);
        let neg_impulse = normal_mass * (vn + velocity_bias);
        let new_impulse = (cp.normal_impulse - neg_impulse).max(fix!(0.0));
        let mut impulse = new_impulse - cp.normal_impulse;

        let approach_impulse = (-(normal_mass * vn))
            .max(fix!(0.0))
            .min(impulse.max(fix!(0.0)));
        if armed {
            let allowance =
                restitution * (compression_impulse + approach_impulse) - cp.restitution_impulse;
            impulse = impulse.min(approach_impulse + allowance.max(fix!(0.0)));
        }

        cp.normal_impulse += impulse;
        cp.restitution_impulse += impulse - approach_impulse;
        cp.total_normal_impulse += impulse;

        v_a = sub(v_a, inv_mul_vs(rows.mass_normal_a, impulse));
        w_a = sub(w_a, inv_mul_vs(inv_rn_a, impulse));
        v_b = add(v_b, inv_mul_vs(rows.mass_normal_b, impulse));
        w_b = add(w_b, inv_mul_vs(inv_rn_b, impulse));
    }

    body_a.store_velocity(states, v_a, w_a);
    body_b.store_velocity(states, v_b, w_b);
}
