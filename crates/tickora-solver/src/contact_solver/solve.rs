use super::ContactConstraint;
use super::convex::{restitute_convex, solve_convex, warm_start_convex};
use super::mesh::{restitute_mesh, solve_mesh, warm_start_mesh};
use crate::body::BodyState;
use crate::real::Real;
use crate::solver::StepContext;

pub fn warm_start_contacts(constraints: &mut [ContactConstraint], states: &mut [BodyState]) {
    for contact in constraints.iter() {
        match &contact.convex {
            Some(rows) => warm_start_convex(contact, rows, states),
            None => warm_start_mesh(contact, states),
        }
    }
}

fn solve_all(
    constraints: &mut [ContactConstraint],
    states: &mut [BodyState],
    context: &StepContext,
    use_bias: bool,
) {
    for contact in constraints {
        if let Some(mut rows) = contact.convex.take() {
            solve_convex(contact, &mut rows, states, context, use_bias);
            contact.convex = Some(rows);
        } else {
            solve_mesh(contact, states, context, use_bias);
        }
    }
}

pub fn push_contacts(
    constraints: &mut [ContactConstraint],
    states: &mut [BodyState],
    context: &StepContext,
) {
    solve_all(constraints, states, context, true);
}

pub fn solve_contacts(
    constraints: &mut [ContactConstraint],
    states: &mut [BodyState],
    context: &StepContext,
) {
    solve_all(constraints, states, context, false);
}

pub fn apply_restitution(
    constraints: &mut [ContactConstraint],
    states: &mut [BodyState],
    context: &StepContext,
    restitution_threshold: Real,
    propagate: bool,
) {
    for contact in constraints {
        if !propagate && contact.restitution == fix!(0.0) {
            continue;
        }
        if let Some(rows) = contact.convex.take() {
            restitute_convex(contact, &rows, states, context, restitution_threshold);
            contact.convex = Some(rows);
        } else {
            restitute_mesh(contact, states, context, restitution_threshold);
        }
    }
}
