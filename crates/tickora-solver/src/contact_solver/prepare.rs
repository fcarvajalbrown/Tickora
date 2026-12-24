use super::{
    ContactConstraint, ConvexRows, ManifoldConstraint, ManifoldConstraintPoint, SolverBody,
};
use crate::body::{BodySim, BodyState, decode_awake_index};
use crate::constants::{MIN_FRICTION_WEIGHT, speculative_distance};
use crate::constraint_graph::OVERFLOW_INDEX;
use crate::contact::{Contact, contact_flags};
use crate::core::NULL_INDEX;
use crate::inverse::{
    Inverse, InverseMat2, inv_reciprocal, invert2_across_scales, matrix_of_inverse, scaled_add_mm,
    scaled_dot, scaled_mul_mv,
};
use crate::manifold::Manifold;
use crate::math_functions::{
    MAT3_ZERO, VEC3_ZERO, Vec2, Vec3, add, clamp_float, cross, distance, dot, mul_add, mul_sv,
    perp, sub,
};
use crate::real::Real;
use crate::solver::StepContext;

pub fn effective_mass(k: Inverse) -> Real {
    if k > Inverse::ZERO {
        inv_reciprocal(k)
    } else {
        fix!(0.0)
    }
}

fn turning_share(body: &SolverBody, arm1: Vec3, arm2: Vec3) -> Inverse {
    scaled_dot(scaled_mul_mv(body.inv_inertia, arm2), arm1)
}

fn prepare_manifold(
    manifold: &Manifold,
    tangent_velocity: Vec3,
    bodies: [&SolverBody; 2],
    states: [&BodyState; 2],
    warm_start_scale: Real,
) -> ManifoldConstraint {
    let [body_a, body_b] = bodies;
    let [state_a, state_b] = states;
    let inv_mass = body_a.inv_mass + body_b.inv_mass;

    let normal = manifold.normal;
    let tangent1 = perp(normal);
    let tangent2 = cross(tangent1, normal);

    let mut constraint = ManifoldConstraint {
        point_count: manifold.point_count,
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
    let point_count = manifold.point_count as usize;

    for (mp, cp) in manifold.points[..point_count]
        .iter()
        .zip(&mut constraint.points)
    {
        let r_a = mp.anchor_a;
        let r_b = mp.anchor_b;
        let s = mp.separation;

        let rn_a = cross(r_a, normal);
        let rn_b = cross(r_b, normal);
        let k_normal =
            inv_mass + turning_share(body_a, rn_a, rn_a) + turning_share(body_b, rn_b, rn_b);

        let vr_a = add(
            state_a.linear_velocity,
            cross(state_a.angular_velocity, r_a),
        );
        let vr_b = add(
            state_b.linear_velocity,
            cross(state_b.angular_velocity, r_b),
        );

        *cp = ManifoldConstraintPoint {
            r_a,
            r_b,
            base_separation: s - dot(sub(r_b, r_a), normal),
            relative_velocity: dot(normal, sub(vr_b, vr_a)),
            normal_impulse: warm_start_scale * mp.normal_impulse,
            normal_mass: effective_mass(k_normal),
            ..ManifoldConstraintPoint::default()
        };

        let weight = clamp_float(
            fix!(2.0) - s / speculative_distance(),
            MIN_FRICTION_WEIGHT,
            fix!(1.0),
        );
        center_a = mul_add(center_a, weight, r_a);
        center_b = mul_add(center_b, weight, r_b);
        total_friction_weight += weight;
    }

    let inv_weight = fix!(1.0) / total_friction_weight;
    center_a = mul_sv(inv_weight, center_a);
    center_b = mul_sv(inv_weight, center_b);
    constraint.center_a = center_a;
    constraint.center_b = center_b;

    for cp in &mut constraint.points[..point_count] {
        cp.lever_arm = distance(cp.r_a, center_a);
    }

    let rt_a1 = cross(center_a, tangent1);
    let rt_a2 = cross(center_a, tangent2);
    let rt_b1 = cross(center_b, tangent1);
    let rt_b2 = cross(center_b, tangent2);

    let mut k = InverseMat2::default();
    k.cx.x = inv_mass + turning_share(body_a, rt_a1, rt_a1) + turning_share(body_b, rt_b1, rt_b1);
    k.cy.y = inv_mass + turning_share(body_a, rt_a2, rt_a2) + turning_share(body_b, rt_b2, rt_b2);
    k.cx.y = turning_share(body_a, rt_a1, rt_a2) + turning_share(body_b, rt_b1, rt_b2);
    k.cy.x = k.cx.y;
    constraint.tangent_mass = invert2_across_scales(k);

    constraint.friction_impulse = Vec2 {
        x: warm_start_scale * dot(manifold.friction_impulse, tangent1),
        y: warm_start_scale * dot(manifold.friction_impulse, tangent2),
    };
    constraint.twist_impulse = warm_start_scale * manifold.twist_impulse;
    constraint.rolling_impulse = mul_sv(warm_start_scale, manifold.rolling_impulse);
    constraint
}

fn prepare_one_contact(
    contact: &Contact,
    sims: &[BodySim],
    states: &[BodyState],
    context: &StepContext,
    warm_start_scale: Real,
) -> ContactConstraint {
    let body_a = SolverBody::new(decode_awake_index(contact.encoded_body_sim_a), sims);
    let body_b = SolverBody::new(decode_awake_index(contact.encoded_body_sim_b), sims);
    let state_a = body_a.state(states);
    let state_b = body_b.state(states);

    let is_convex = (contact.flags & contact_flags::SIM_MESH_CONTACT) == 0
        && contact.color_index != OVERFLOW_INDEX;
    let is_static = if is_convex {
        body_a.index == NULL_INDEX || body_b.index == NULL_INDEX
    } else {
        (contact.flags & contact_flags::STATIC_FLAG) != 0
    };

    let inv_inertia = scaled_add_mm(body_a.inv_inertia, body_b.inv_inertia);
    let constraints = contact
        .manifolds
        .iter()
        .map(|manifold| {
            let mut constraint = prepare_manifold(
                manifold,
                contact.tangent_velocity,
                [&body_a, &body_b],
                [&state_a, &state_b],
                warm_start_scale,
            );
            let normal = constraint.normal;
            constraint.twist_mass =
                effective_mass(scaled_dot(scaled_mul_mv(inv_inertia, normal), normal));
            constraint
        })
        .collect();

    let mut constraint = ContactConstraint {
        constraints,
        convex: None,
        contact_id: contact.contact_id,
        body_a,
        body_b,
        softness: if is_static {
            context.static_softness
        } else {
            context.contact_softness
        },
        rolling_mass: if contact.rolling_resistance > fix!(0.0) {
            matrix_of_inverse(inv_inertia)
        } else {
            MAT3_ZERO
        },
        friction: contact.friction,
        restitution: contact.restitution,
        rolling_resistance: contact.rolling_resistance,
    };
    if is_convex {
        debug_assert!(contact.manifold_count() == 1);
        constraint.convex = Some(Box::new(ConvexRows::prepare(&mut constraint)));
    }
    constraint
}

pub fn prepare_contacts(
    constraints: &mut Vec<ContactConstraint>,
    specs: &[crate::contact::ContactSpec],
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

    constraints.clear();
    constraints.extend(specs.iter().map(|spec| {
        let contact = &contacts[spec.contact_id as usize];
        debug_assert!(contact.contact_id == spec.contact_id);
        prepare_one_contact(contact, sims, states, context, warm_start_scale)
    }));
    ConvexRows::share_rolling(constraints);

    constraints
        .iter()
        .any(|constraint| constraint.restitution > fix!(0.0))
}
