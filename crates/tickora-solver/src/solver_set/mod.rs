mod sleep;
mod transfer;
mod wake;

pub use sleep::try_sleep_island;
pub use transfer::{merge_solver_sets, transfer_body, transfer_joint};
pub use wake::wake_solver_set;

use crate::body::{BodySim, BodyState};
use crate::core::NULL_INDEX;
use crate::island::IslandSim;
use crate::joint::JointSim;
use crate::world::World;

pub const STATIC_SET: i32 = 0;
pub const DISABLED_SET: i32 = 1;
pub const AWAKE_SET: i32 = 2;
pub const FIRST_SLEEPING_SET: i32 = 3;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct SolverSet {
    pub body_sims: Vec<BodySim>,

    pub body_states: Vec<BodyState>,

    pub joint_sims: Vec<JointSim>,

    pub contact_indices: Vec<i32>,

    pub island_sims: Vec<IslandSim>,

    pub set_index: i32,
}

impl SolverSet {
    pub fn free_slot() -> SolverSet {
        SolverSet {
            set_index: NULL_INDEX,
            ..Default::default()
        }
    }
}

pub fn destroy_solver_set(world: &mut World, set_index: i32) {
    let set = &mut world.solver_sets[set_index as usize];
    *set = SolverSet::default();
    set.set_index = NULL_INDEX;
    world.solver_set_id_pool.free_id(set_index);
}
