use crate::real::Real;
mod prepare;
mod restitution;
mod solve;
mod store;
mod warm_start;

use crate::constants::MAX_MANIFOLD_POINTS;
use crate::core::NULL_INDEX;
use crate::inverse::{Inverse, InverseMatrix3};
use crate::math_functions::{
    MAT2_ZERO, MAT3_ZERO, Mat2, Matrix3, VEC2_ZERO, VEC3_ZERO, Vec2, Vec3,
};
use crate::solver::Softness;

pub use prepare::prepare_contacts;
pub use restitution::apply_restitution;
pub use solve::{push_contacts, solve_contacts};
pub use store::{flag_hit_events, store_impulses};
pub use warm_start::warm_start_contacts;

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
    pub contact_id: i32,
    pub index_a: i32,
    pub index_b: i32,
    pub inv_mass_a: Inverse,
    pub inv_mass_b: Inverse,
    pub inv_i_a: InverseMatrix3,
    pub inv_i_b: InverseMatrix3,
    pub softness: Softness,
    pub rolling_mass: Matrix3,
    pub friction: Real,
    pub restitution: Real,
    pub rolling_resistance: Real,
    pub manifold_count: i32,
}

impl Default for ContactConstraint {
    fn default() -> Self {
        ContactConstraint {
            constraints: Vec::new(),
            contact_id: NULL_INDEX,
            index_a: NULL_INDEX,
            index_b: NULL_INDEX,
            inv_mass_a: Inverse::ZERO,
            inv_mass_b: Inverse::ZERO,
            inv_i_a: InverseMatrix3::ZERO,
            inv_i_b: InverseMatrix3::ZERO,
            softness: Softness::default(),
            rolling_mass: MAT3_ZERO,
            friction: fix!(0.0),
            restitution: fix!(0.0),
            rolling_resistance: fix!(0.0),
            manifold_count: 0,
        }
    }
}
