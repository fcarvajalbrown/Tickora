use crate::body::{BodySim, BodyState, IDENTITY_BODY_STATE, body_flags};
use crate::core::NULL_INDEX;
use crate::inverse::{Inverse, InverseMatrix3, world_inverse_inertia};
use crate::math_functions::{QUAT_IDENTITY, Quat, Vec3, mul_quat};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolverBody {
    pub index: i32,
    pub inv_mass: Inverse,
    pub inv_inertia: InverseMatrix3,
    pub inv_inertia_local: InverseMatrix3,
    pub rotation: Quat,
}

impl SolverBody {
    pub fn new(index: i32, sims: &[BodySim]) -> SolverBody {
        if index == NULL_INDEX {
            return SolverBody {
                index,
                inv_mass: Inverse::ZERO,
                inv_inertia: InverseMatrix3::ZERO,
                inv_inertia_local: InverseMatrix3::ZERO,
                rotation: QUAT_IDENTITY,
            };
        }
        let sim = &sims[index as usize];
        SolverBody {
            index,
            inv_mass: sim.inv_mass,
            inv_inertia: sim.inv_inertia_world,
            inv_inertia_local: sim.inv_inertia_local,
            rotation: sim.transform.q,
        }
    }

    pub fn state(&self, states: &[BodyState]) -> BodyState {
        if self.index == NULL_INDEX {
            IDENTITY_BODY_STATE
        } else {
            states[self.index as usize]
        }
    }

    pub fn store_velocity(&self, states: &mut [BodyState], v: Vec3, w: Vec3) {
        if self.index == NULL_INDEX {
            return;
        }
        let state = &mut states[self.index as usize];
        if (state.flags & body_flags::DYNAMIC_FLAG) != 0 {
            state.linear_velocity = v;
            state.angular_velocity = w;
        }
    }

    pub fn current_inverse_inertia(&self, states: &[BodyState]) -> InverseMatrix3 {
        if self.index == NULL_INDEX {
            return InverseMatrix3::ZERO;
        }
        let turn = states[self.index as usize].delta_rotation;
        world_inverse_inertia(mul_quat(turn, self.rotation), self.inv_inertia_local)
    }
}
