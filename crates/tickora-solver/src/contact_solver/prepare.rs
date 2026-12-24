use super::{ContactConstraint, ManifoldConstraint, ManifoldConstraintPoint};
use crate::body::{BodySim, BodyState, decode_awake_index};
use crate::constants::{MIN_FRICTION_WEIGHT, speculative_distance};
use crate::contact::{Contact, contact_flags};
use crate::core::NULL_INDEX;
use crate::inverse::{
    Inverse, InverseMat2, InverseMatrix3, inv_reciprocal, invert2_across_scales, matrix_of_inverse,
    scaled_add_mm, scaled_dot, scaled_mul_mv,
};
use crate::math_functions::{
    MAT3_ZERO, VEC3_ZERO, Vec2, add, clamp_float, cross, distance, dot, mul_add, mul_sv, perp, sub,
};
use crate::real::Real;
use crate::solver::StepContext;

pub fn prepare_one_contact(
    contact: &mut Contact,
    sims: &[BodySim],
    states: &[BodyState],
    context: &StepContext,
    warm_start_scale: Real,
) -> ContactConstraint {
    let index_a = decode_awake_index(contact.encoded_body_sim_a);
    let index_b = decode_awake_index(contact.encoded_body_sim_b);

    let (m_a, i_a) = if index_a == NULL_INDEX {
        (Inverse::ZERO, InverseMatrix3::ZERO)
    } else {
        let sim_a = &sims[index_a as usize];
        (sim_a.inv_mass, sim_a.inv_inertia_world)
    };

    let (m_b, i_b) = if index_b == NULL_INDEX {
        (Inverse::ZERO, InverseMatrix3::ZERO)
    } else {
        let sim_b = &sims[index_b as usize];
        (sim_b.inv_mass, sim_b.inv_inertia_world)
    };

    let inv_tau = fix!(1.0) / speculative_distance();

    let manifold_count = contact.manifold_count();
    let softness = if (contact.flags & contact_flags::STATIC_FLAG) != 0 {
        context.static_softness
    } else {
        context.contact_softness
    };

    let mut constraint = ContactConstraint {
        constraints: Vec::with_capacity(manifold_count as usize),
        contact_id: contact.contact_id,
        index_a,
        index_b,
        inv_mass_a: m_a,
        inv_mass_b: m_b,
        inv_i_a: i_a,
        inv_i_b: i_b,
        softness,
        rolling_mass: if contact.rolling_resistance > fix!(0.0) {
            matrix_of_inverse(scaled_add_mm(i_a, i_b))
        } else {
            MAT3_ZERO
        },
        friction: contact.friction,
        restitution: contact.restitution,
        rolling_resistance: contact.rolling_resistance,
        manifold_count,
    };

    let have_restitution = contact.restitution > fix!(0.0);
    let hit_events = (contact.flags & contact_flags::SIM_ENABLE_HIT_EVENT) != 0;
    let sample_velocity = have_restitution || hit_events;

    let mut v_a = VEC3_ZERO;
    let mut w_a = VEC3_ZERO;
    let mut v_b = VEC3_ZERO;
    let mut w_b = VEC3_ZERO;

    if sample_velocity {
        if index_a != NULL_INDEX {
            v_a = states[index_a as usize].linear_velocity;
            w_a = states[index_a as usize].angular_velocity;
        }

        if index_b != NULL_INDEX {
            v_b = states[index_b as usize].linear_velocity;
            w_b = states[index_b as usize].angular_velocity;
        }
    }

    let tangent_velocity = contact.tangent_velocity;

    for manifold_index in 0..manifold_count as usize {
        let manifold = &mut contact.manifolds[manifold_index];
        let point_count = manifold.point_count;
        let normal = manifold.normal;
        let tangent1 = perp(normal);
        let tangent2 = cross(tangent1, normal);

        let mut mc = ManifoldConstraint {
            point_count,
            normal,
            tangent1,
            tangent2,
            tangent_velocity1: dot(tangent_velocity, tangent1),
            tangent_velocity2: dot(tangent_velocity, tangent2),
            ..ManifoldConstraint::default()
        };

        let mut center_a = VEC3_ZERO;
        let mut center_b = VEC3_ZERO;
        let mut total_friction_weight = fix!(0.0);

        for point_index in 0..point_count as usize {
            let mp = &mut manifold.points[point_index];
            let s = mp.separation;
            let mut cp = ManifoldConstraintPoint {
                r_a: mp.anchor_a,
                r_b: mp.anchor_b,
                base_separation: s - dot(sub(mp.anchor_b, mp.anchor_a), normal),
                normal_impulse: warm_start_scale * mp.normal_impulse,
                total_normal_impulse: fix!(0.0),
                restitution_impulse: fix!(0.0),
                ..ManifoldConstraintPoint::default()
            };

            let r_a = cp.r_a;
            let r_b = cp.r_b;

            let rn_a = cross(r_a, normal);
            let rn_b = cross(r_b, normal);
            let k_normal = m_a
                + m_b
                + scaled_dot(scaled_mul_mv(i_a, rn_a), rn_a)
                + scaled_dot(scaled_mul_mv(i_b, rn_b), rn_b);
            cp.normal_mass = if k_normal > Inverse::ZERO {
                inv_reciprocal(k_normal)
            } else {
                fix!(0.0)
            };

            if sample_velocity {
                let vr_a = add(v_a, cross(w_a, r_a));
                let vr_b = add(v_b, cross(w_b, r_b));
                let vn = dot(normal, sub(vr_b, vr_a));

                cp.relative_velocity = vn;
                mp.normal_velocity = if hit_events { vn } else { fix!(0.0) };
            } else {
                cp.relative_velocity = fix!(0.0);
                mp.normal_velocity = fix!(0.0);
            }

            let weight = clamp_float(fix!(2.0) - s * inv_tau, MIN_FRICTION_WEIGHT, fix!(1.0));
            center_a = mul_add(center_a, weight, r_a);
            center_b = mul_add(center_b, weight, r_b);
            total_friction_weight += weight;

            mc.points[point_index] = cp;
        }

        let inv_weight = fix!(1.0) / total_friction_weight;
        center_a = mul_sv(inv_weight, center_a);
        center_b = mul_sv(inv_weight, center_b);
        mc.center_a = center_a;
        mc.center_b = center_b;

        for point_index in 0..point_count as usize {
            mc.points[point_index].lever_arm = distance(mc.points[point_index].r_a, center_a);
        }

        let rt_a1 = cross(center_a, tangent1);
        let rt_a2 = cross(center_a, tangent2);
        let rt_b1 = cross(center_b, tangent1);
        let rt_b2 = cross(center_b, tangent2);

        {
            let mut k = InverseMat2::default();
            k.cx.x = m_a
                + m_b
                + scaled_dot(scaled_mul_mv(i_a, rt_a1), rt_a1)
                + scaled_dot(scaled_mul_mv(i_b, rt_b1), rt_b1);
            k.cy.y = m_a
                + m_b
                + scaled_dot(scaled_mul_mv(i_a, rt_a2), rt_a2)
                + scaled_dot(scaled_mul_mv(i_b, rt_b2), rt_b2);
            k.cx.y = scaled_dot(scaled_mul_mv(i_a, rt_a2), rt_a1)
                + scaled_dot(scaled_mul_mv(i_b, rt_b2), rt_b1);
            k.cy.x = k.cx.y;

            mc.tangent_mass = invert2_across_scales(k);
            mc.friction_impulse = Vec2 {
                x: warm_start_scale * dot(manifold.friction_impulse, tangent1),
                y: warm_start_scale * dot(manifold.friction_impulse, tangent2),
            };
        }

        {
            let k = scaled_dot(scaled_mul_mv(scaled_add_mm(i_a, i_b), normal), normal);
            mc.twist_mass = if k > Inverse::ZERO {
                inv_reciprocal(k)
            } else {
                fix!(0.0)
            };
            mc.twist_impulse = warm_start_scale * manifold.twist_impulse;
        }

        mc.rolling_impulse = mul_sv(warm_start_scale, manifold.rolling_impulse);

        constraint.constraints.push(mc);
    }

    constraint
}

pub fn prepare_contacts(
    constraints: &mut Vec<ContactConstraint>,
    mesh_specs: &[crate::contact::ContactSpec],
    contacts: &mut [Contact],
    sims: &[BodySim],
    states: &[BodyState],
    context: &StepContext,
) -> bool {
    let warm_start_scale = if context.enable_warm_starting {
        fix!(1.0)
    } else {
        fix!(0.0)
    };
    let mut any_restitution = false;

    constraints.clear();
    constraints.reserve(mesh_specs.len());

    for spec in mesh_specs {
        let contact = &mut contacts[spec.contact_id as usize];
        debug_assert!(contact.contact_id == spec.contact_id);
        any_restitution = any_restitution || contact.restitution > fix!(0.0);
        constraints.push(prepare_one_contact(
            contact,
            sims,
            states,
            context,
            warm_start_scale,
        ));
    }

    any_restitution
}
