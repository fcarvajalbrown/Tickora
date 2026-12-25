use super::ContactConstraint;
use crate::bitset::BitSet;
use crate::contact::{Contact, contact_flags};
use crate::math_functions::blend2;
use crate::real::Real;

pub fn store_impulses(constraints: &[ContactConstraint], contacts: &mut [Contact]) {
    for contact_constraint in constraints {
        let contact = &mut contacts[contact_constraint.contact_id as usize];
        debug_assert!(contact.contact_id == contact_constraint.contact_id);
        debug_assert!(contact_constraint.constraints.len() == contact.manifolds.len());
        let reports_hits = (contact.flags & contact_flags::SIM_ENABLE_HIT_EVENT) != 0;

        for (manifold, constraint) in contact
            .manifolds
            .iter_mut()
            .zip(&contact_constraint.constraints)
        {
            manifold.twist_impulse = constraint.twist_impulse;
            manifold.friction_impulse = blend2(
                constraint.friction_impulse.x,
                constraint.tangent1,
                constraint.friction_impulse.y,
                constraint.tangent2,
            );
            manifold.rolling_impulse = constraint.rolling_impulse;

            debug_assert!(constraint.point_count == manifold.point_count);
            let point_count = constraint.point_count as usize;
            for (mp, cp) in manifold.points[..point_count]
                .iter_mut()
                .zip(&constraint.points)
            {
                mp.normal_impulse = cp.normal_impulse;
                mp.total_normal_impulse = cp.total_normal_impulse;
                mp.normal_velocity = if reports_hits {
                    cp.relative_velocity
                } else {
                    fix!(0.0)
                };
            }
        }
    }
}

pub fn flag_hit_events(
    constraints: &[ContactConstraint],
    contacts: &[Contact],
    hit_event_bit_set: &mut BitSet,
    has_hit_events: &mut bool,
    neg_hit_threshold: Real,
) {
    for contact_constraint in constraints {
        let contact = &contacts[contact_constraint.contact_id as usize];
        if (contact.flags & contact_flags::SIM_ENABLE_HIT_EVENT) == 0 {
            continue;
        }

        let is_hit = contact.manifolds.iter().any(|manifold| {
            manifold.points[..manifold.point_count as usize]
                .iter()
                .any(|mp| {
                    mp.normal_velocity < neg_hit_threshold && mp.total_normal_impulse > fix!(0.0)
                })
        });
        if is_hit {
            hit_event_bit_set.set_bit(contact.contact_id as u32);
            *has_hit_events = true;
        }
    }
}
