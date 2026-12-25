use crate::real::Real;
mod clamp;
mod convex;
mod mesh;
mod motion;
mod prepare;
mod solve;
mod store;

use crate::constants::MAX_MANIFOLD_POINTS;
use crate::math_functions::{MAT2_ZERO, Mat2, Matrix3, VEC2_ZERO, VEC3_ZERO, Vec2, Vec3};
use crate::solver::Softness;

pub use clamp::{friction_scale, rolling_scale};
pub use convex::ConvexRows;
pub use motion::SolverBody;
pub use prepare::prepare_contacts;
pub use solve::{apply_restitution, push_contacts, solve_contacts, warm_start_contacts};
pub use store::{flag_hit_events, store_impulses};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ManifoldConstraintPoint {
    pub r_a: Vec3,
    pub r_b: Vec3,
    pub base_separation: Real,
    pub relative_velocity: Real,
    pub normal_impulse: Real,
    pub total_normal_impulse: Real,
    pub restitution_impulse: Real,
    pub normal_mass: Real,
    pub lever_arm: Real,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ManifoldConstraint {
    pub points: [ManifoldConstraintPoint; MAX_MANIFOLD_POINTS],
    pub point_count: i32,
    pub normal: Vec3,
    pub tangent1: Vec3,
    pub tangent2: Vec3,
    pub center_a: Vec3,
    pub center_b: Vec3,
    pub twist_mass: Real,
    pub twist_impulse: Real,
    pub tangent_mass: Mat2,
    pub friction_impulse: Vec2,
    pub rolling_impulse: Vec3,
    pub tangent_velocity1: Real,
    pub tangent_velocity2: Real,
}

impl Default for ManifoldConstraint {
    fn default() -> Self {
        ManifoldConstraint {
            points: [ManifoldConstraintPoint::default(); MAX_MANIFOLD_POINTS],
            point_count: 0,
            normal: VEC3_ZERO,
            tangent1: VEC3_ZERO,
            tangent2: VEC3_ZERO,
            center_a: VEC3_ZERO,
            center_b: VEC3_ZERO,
            twist_mass: fix!(0.0),
            twist_impulse: fix!(0.0),
            tangent_mass: MAT2_ZERO,
            friction_impulse: VEC2_ZERO,
            rolling_impulse: VEC3_ZERO,
            tangent_velocity1: fix!(0.0),
            tangent_velocity2: fix!(0.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContactConstraint {
    pub constraints: Vec<ManifoldConstraint>,
    pub convex: Option<Box<ConvexRows>>,
    pub contact_id: i32,
    pub body_a: SolverBody,
    pub body_b: SolverBody,
    pub softness: Softness,
    pub rolling_mass: Matrix3,
    pub friction: Real,
    pub restitution: Real,
    pub rolling_resistance: Real,
}
