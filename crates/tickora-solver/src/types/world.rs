use crate::core::SECRET_COOKIE;
use crate::math_functions::Vec3;
use crate::real::Real;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Capacity {
    pub static_shape_count: i32,
    pub dynamic_shape_count: i32,
    pub static_body_count: i32,
    pub dynamic_body_count: i32,
    pub contact_count: i32,
}

pub type FrictionCallback = fn(Real, u64, Real, u64) -> Real;

pub type RestitutionCallback = fn(Real, u64, Real, u64) -> Real;

#[derive(Debug, Clone)]
pub struct WorldDef {
    pub gravity: Vec3,
    pub restitution_threshold: Real,
    pub restitution_iterations: i32,
    pub enable_restitution_propagation: bool,
    pub hit_event_threshold: Real,
    pub contact_hertz: Real,
    pub contact_damping_ratio: Real,
    pub contact_speed: Real,
    pub maximum_linear_speed: Real,
    pub friction_callback: Option<FrictionCallback>,
    pub restitution_callback: Option<RestitutionCallback>,
    pub enable_sleep: bool,
    pub enable_continuous: bool,
    pub user_data: u64,
    pub capacity: Capacity,
    pub internal_value: i32,
}

pub fn default_world_def() -> WorldDef {
    WorldDef {
        gravity: Vec3 {
            x: fix!(0.0),
            y: -fix!(10.0),
            z: fix!(0.0),
        },
        restitution_threshold: fix!(1.0),
        restitution_iterations: 2,
        enable_restitution_propagation: false,
        hit_event_threshold: fix!(1.0),
        contact_hertz: fix!(30.0),
        contact_damping_ratio: fix!(10.0),
        contact_speed: fix!(3.0),
        maximum_linear_speed: fix!(400.0),
        friction_callback: None,
        restitution_callback: None,
        enable_sleep: true,
        enable_continuous: true,
        user_data: 0,
        capacity: Capacity::default(),
        internal_value: SECRET_COOKIE,
    }
}

impl Default for WorldDef {
    fn default() -> Self {
        default_world_def()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldCastOutput {
    pub normal: Vec3,
    pub point: crate::math_functions::Pos,
    pub fraction: Real,
    pub iterations: i32,
    pub triangle_index: i32,
    pub child_index: i32,
    pub material_index: i32,
    pub hit: bool,
}

impl Default for WorldCastOutput {
    fn default() -> Self {
        WorldCastOutput {
            normal: crate::math_functions::VEC3_ZERO,
            point: crate::math_functions::POS_ZERO,
            fraction: fix!(0.0),
            iterations: 0,
            triangle_index: crate::core::NULL_INDEX,
            child_index: 0,
            material_index: 0,
            hit: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayResult {
    pub shape_id: crate::id::ShapeId,
    pub point: crate::math_functions::Pos,
    pub normal: Vec3,
    pub user_material_id: u64,
    pub fraction: Real,
    pub triangle_index: i32,
    pub child_index: i32,
    pub node_visits: i32,
    pub leaf_visits: i32,
    pub hit: bool,
}

impl Default for RayResult {
    fn default() -> Self {
        RayResult {
            shape_id: crate::id::ShapeId::default(),
            point: crate::math_functions::POS_ZERO,
            normal: crate::math_functions::VEC3_ZERO,
            user_material_id: 0,
            fraction: fix!(0.0),
            triangle_index: 0,
            child_index: 0,
            node_visits: 0,
            leaf_visits: 0,
            hit: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counters {
    pub byte_count: i64,
    pub body_count: i32,
    pub shape_count: i32,
    pub contact_count: i32,
    pub joint_count: i32,
    pub island_count: i32,
    pub stack_used: i32,
    pub arena_capacity: i32,
    pub static_tree_height: i32,
    pub tree_height: i32,
    pub sat_call_count: i32,
    pub sat_cache_hit_count: i32,
    pub task_count: i32,
    pub color_counts: [i32; crate::constants::GRAPH_COLOR_COUNT as usize],
    pub manifold_counts: [i32; crate::constants::CONTACT_MANIFOLD_COUNT_BUCKETS],
    pub awake_contact_count: i32,
    pub recycled_contact_count: i32,
    pub distance_iterations: i32,

    pub push_back_iterations: i32,

    pub root_iterations: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExplosionDef {
    pub mask_bits: u64,
    pub position: crate::math_functions::Pos,
    pub radius: Real,
    pub falloff: Real,
    pub impulse_per_area: Real,
}

pub fn default_explosion_def() -> ExplosionDef {
    ExplosionDef {
        mask_bits: crate::dynamic_tree::DEFAULT_MASK_BITS,
        position: crate::math_functions::POS_ZERO,
        radius: fix!(0.0),
        falloff: fix!(0.0),
        impulse_per_area: fix!(0.0),
    }
}

impl Default for ExplosionDef {
    fn default() -> Self {
        default_explosion_def()
    }
}
