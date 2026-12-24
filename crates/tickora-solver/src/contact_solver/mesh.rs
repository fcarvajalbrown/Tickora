use super::prepare::effective_mass;
use super::{ContactConstraint, friction_scale, rolling_scale};
use crate::body::BodyState;
use crate::inverse::{inv_mul_mv, inv_mul_sv, scaled_dot, scaled_mul_mv};
use crate::math_functions::{
    Vec2, add, add2, blend2, clamp_float, cross, dot, mul_mv, mul_mv2, mul_sv, neg, rotate_vector,
    sub, sub2,
};
use crate::real::Real;
use crate::solver::StepContext;

pub fn warm_start_mesh(contact: &ContactConstraint, states: &mut [BodyState]) {
    let (body_a, body_b) = (&contact.body_a, &contact.body_b);
    let state_a = body_a.state(states);
    let state_b = body_b.state(states);
    let mut v_a = state_a.linear_velocity;
    let mut w_a = state_a.angular_velocity;
    let mut v_b = state_b.linear_velocity;
    let mut w_b = state_b.angular_velocity;

    let (m_a, i_a) = (body_a.inv_mass, body_a.inv_inertia);
    let (m_b, i_b) = (body_b.inv_mass, body_b.inv_inertia);

    for constraint in &contact.constraints {
        let normal = constraint.normal;
        for cp in &constraint.points[..constraint.point_count as usize] {
            let impulse = mul_sv(cp.normal_impulse, normal);
            w_a = sub(w_a, inv_mul_mv(i_a, cross(cp.r_a, impulse)));
            v_a = sub(v_a, inv_mul_sv(m_a, impulse));
            w_b = add(w_b, inv_mul_mv(i_b, cross(cp.r_b, impulse)));
            v_b = add(v_b, inv_mul_sv(m_b, impulse));
        }

        let friction = constraint.friction_impulse;
        let impulse = blend2(
            friction.x,
            constraint.tangent1,
            friction.y,
            constraint.tangent2,
        );
        w_a = sub(w_a, inv_mul_mv(i_a, cross(constraint.center_a, impulse)));
        v_a = sub(v_a, inv_mul_sv(m_a, impulse));
        w_b = add(w_b, inv_mul_mv(i_b, cross(constraint.center_b, impulse)));
        v_b = add(v_b, inv_mul_sv(m_b, impulse));

        let twist = mul_sv(constraint.twist_impulse, normal);
        w_a = sub(w_a, inv_mul_mv(i_a, twist));
        w_b = add(w_b, inv_mul_mv(i_b, twist));

        w_a = sub(w_a, inv_mul_mv(i_a, constraint.rolling_impulse));
        w_b = add(w_b, inv_mul_mv(i_b, constraint.rolling_impulse));
    }

    body_a.store_velocity(states, v_a, w_a);
    body_b.store_velocity(states, v_b, w_b);
}

pub fn solve_mesh(
    contact: &mut ContactConstraint,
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
    let (dq_a, dq_b) = (state_a.delta_rotation, state_b.delta_rotation);

    let (m_a, i_a) = (body_a.inv_mass, body_a.inv_inertia);
    let (m_b, i_b) = (body_b.inv_mass, body_b.inv_inertia);

    let dp = sub(state_b.delta_position, state_a.delta_position);
    let softness = contact.softness;
    let friction = contact.friction;
    let rolling_resistance = contact.rolling_resistance;

    for constraint in &mut contact.constraints {
        let normal = constraint.normal;
        let point_count = constraint.point_count as usize;
        let mut total_normal_impulse = fix!(0.0);
        let mut total_twist_limit = fix!(0.0);

        for cp in &mut constraint.points[..point_count] {
            let r_a = cp.r_a;
            let r_b = cp.r_b;

            let ds = add(dp, sub(rotate_vector(dq_b, r_b), rotate_vector(dq_a, r_a)));
            let s = dot(ds, normal) + cp.base_separation;

            let mut velocity_bias = fix!(0.0);
            let mut mass_scale = fix!(1.0);
            let mut impulse_scale = fix!(0.0);
            if s > fix!(0.0) {
                velocity_bias = s * context.inv_h;
            } else if use_bias {
                velocity_bias =
                    (softness.mass_scale * softness.bias_rate * s).max(-context.contact_speed);
                mass_scale = softness.mass_scale;
                impulse_scale = softness.impulse_scale;
            }

            let vr_a = add(v_a, cross(w_a, r_a));
            let vr_b = add(v_b, cross(w_b, r_b));
            let vn = dot(sub(vr_b, vr_a), normal);

            let wanted_impulse = -cp.normal_mass * (mass_scale * vn + velocity_bias)
                - impulse_scale * cp.normal_impulse;
            let new_impulse = (cp.normal_impulse + wanted_impulse).max(fix!(0.0));
            let delta_impulse = new_impulse - cp.normal_impulse;
            cp.normal_impulse = new_impulse;
            if !use_bias {
                cp.total_normal_impulse += new_impulse;
            }
            total_normal_impulse += new_impulse;
            total_twist_limit += cp.lever_arm * new_impulse;

            let p = mul_sv(delta_impulse, normal);
            v_a = sub(v_a, inv_mul_sv(m_a, p));
            w_a = sub(w_a, inv_mul_mv(i_a, cross(r_a, p)));
            v_b = add(v_b, inv_mul_sv(m_b, p));
            w_b = add(w_b, inv_mul_mv(i_b, cross(r_b, p)));
        }

        if use_bias {
            continue;
        }

        {
            let twist_speed = dot(normal, sub(w_b, w_a));
            let max_impulse = friction * total_twist_limit;
            let old_impulse = constraint.twist_impulse;
            constraint.twist_impulse = clamp_float(
                old_impulse + -constraint.twist_mass * twist_speed,
                -max_impulse,
                max_impulse,
            );
            let delta_impulse = mul_sv(constraint.twist_impulse - old_impulse, normal);
            w_a = sub(w_a, inv_mul_mv(i_a, delta_impulse));
            w_b = add(w_b, inv_mul_mv(i_b, delta_impulse));
        }

        if rolling_resistance > fix!(0.0) {
            let old_impulse = constraint.rolling_impulse;
            let slip = mul_mv(contact.rolling_mass, sub(w_b, w_a));
            let mut new_impulse = add(old_impulse, neg(slip));
            let max_impulse = rolling_resistance * total_normal_impulse;
            if let Some(scale) = rolling_scale(new_impulse, max_impulse, Real::ZERO) {
                new_impulse = mul_sv(scale, new_impulse);
            }
            constraint.rolling_impulse = new_impulse;
            let delta_impulse = sub(new_impulse, old_impulse);
            w_a = sub(w_a, inv_mul_mv(i_a, delta_impulse));
            w_b = add(w_b, inv_mul_mv(i_b, delta_impulse));
        }

        {
            let tangent1 = constraint.tangent1;
            let tangent2 = constraint.tangent2;
            let r_a = constraint.center_a;
            let r_b = constraint.center_b;

            let vr_a = add(v_a, cross(w_a, r_a));
            let vr_b = add(v_b, cross(w_b, r_b));
            let vr = sub(vr_b, vr_a);
            let vt = Vec2 {
                x: dot(vr, tangent1) - constraint.tangent_velocity1,
                y: dot(vr, tangent2) - constraint.tangent_velocity2,
            };

            let tm = mul_mv2(constraint.tangent_mass, vt);
            let old_impulse = constraint.friction_impulse;
            let mut new_impulse = add2(old_impulse, Vec2 { x: -tm.x, y: -tm.y });
            let max_impulse = friction * total_normal_impulse;
            if let Some(scale) = friction_scale(new_impulse, max_impulse, Real::ZERO) {
                new_impulse.x *= scale;
                new_impulse.y *= scale;
            }
            constraint.friction_impulse = new_impulse;

            let delta = sub2(new_impulse, old_impulse);
            let p = blend2(delta.x, tangent1, delta.y, tangent2);
            v_a = sub(v_a, inv_mul_sv(m_a, p));
            w_a = sub(w_a, inv_mul_mv(i_a, cross(r_a, p)));
            v_b = add(v_b, inv_mul_sv(m_b, p));
            w_b = add(w_b, inv_mul_mv(i_b, cross(r_b, p)));
        }
    }

    body_a.store_velocity(states, v_a, w_a);
    body_b.store_velocity(states, v_b, w_b);
}

pub fn restitute_mesh(
    contact: &mut ContactConstraint,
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
    let (dq_a, dq_b) = (state_a.delta_rotation, state_b.delta_rotation);
    let dp = sub(state_b.delta_position, state_a.delta_position);

    let (m_a, i_a) = (body_a.inv_mass, body_a.current_inverse_inertia(states));
    let (m_b, i_b) = (body_b.inv_mass, body_b.current_inverse_inertia(states));

    for constraint in &mut contact.constraints {
        let normal = constraint.normal;
        let point_count = constraint.point_count as usize;
        debug_assert!(0 < point_count && point_count <= constraint.points.len());

        for cp in &mut constraint.points[..point_count] {
            let r_a = cp.r_a;
            let r_b = cp.r_b;

            let compression_impulse = cp.total_normal_impulse - cp.restitution_impulse;
            let armed = restitution > fix!(0.0)
                && cp.relative_velocity < -threshold
                && compression_impulse > fix!(0.0);
            let velocity_bias = if armed {
                restitution * cp.relative_velocity
            } else {
                let ds = add(dp, sub(rotate_vector(dq_b, r_b), rotate_vector(dq_a, r_a)));
                let s = dot(ds, normal) + cp.base_separation;
                (s * context.inv_h).max(fix!(0.0))
            };

            let vr_a = add(v_a, cross(w_a, r_a));
            let vr_b = add(v_b, cross(w_b, r_b));
            let vn = dot(sub(vr_b, vr_a), normal);

            let rn_a = cross(r_a, normal);
            let rn_b = cross(r_b, normal);
            let k_normal = m_a
                + m_b
                + scaled_dot(scaled_mul_mv(i_a, rn_a), rn_a)
                + scaled_dot(scaled_mul_mv(i_b, rn_b), rn_b);
            let normal_mass = if cp.normal_mass > fix!(0.0) {
                effective_mass(k_normal)
            } else {
                fix!(0.0)
            };

            let wanted_impulse = -normal_mass * (vn + velocity_bias);
            let new_impulse = (cp.normal_impulse + wanted_impulse).max(fix!(0.0));
            let mut impulse = new_impulse - cp.normal_impulse;

            let approach_impulse = (-normal_mass * vn)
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

            let p = mul_sv(impulse, normal);
            v_a = sub(v_a, inv_mul_sv(m_a, p));
            w_a = sub(w_a, inv_mul_mv(i_a, cross(r_a, p)));
            v_b = add(v_b, inv_mul_sv(m_b, p));
            w_b = add(w_b, inv_mul_mv(i_b, cross(r_b, p)));
        }
    }

    body_a.store_velocity(states, v_a, w_a);
    body_b.store_velocity(states, v_b, w_b);
}
