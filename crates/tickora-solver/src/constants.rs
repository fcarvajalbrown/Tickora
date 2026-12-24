use crate::math_functions::PI;
use crate::real::Real;

pub const MAX_ROTATION: Real = Real::from_raw(PI.raw() / 4);

pub const SOLVER_ITERATIONS: i32 = 1;

pub const RELAX_ITERATIONS: i32 = 1;

pub fn huge() -> Real {
    fix!(1.0e5)
}

pub const SHAPE_POWER: u32 = 22;

pub const CHILD_POWER: u32 = 64 - 2 * SHAPE_POWER;

pub const MAX_SHAPES: i32 = 1 << SHAPE_POWER;

pub const MAX_CHILD_SHAPES: i32 = 1 << CHILD_POWER;

pub const SHAPE_MASK: u64 = (MAX_SHAPES as u64) - 1;

pub const CHILD_MASK: u64 = (MAX_CHILD_SHAPES as u64) - 1;

const _: () = assert!(2 * SHAPE_POWER + CHILD_POWER == 64);
const _: () = assert!(CHILD_POWER > 8);

pub fn linear_slop() -> Real {
    fix!(0.005)
}

pub fn overlap_slop() -> Real {
    fix!(0.1) * linear_slop()
}

pub const GYROSCOPIC_ITERATIONS: i32 = 1;

pub const MAX_HULL_VERTICES: i32 = 128;

pub const MAX_HULL_FACES: i32 = 128;

pub const MAX_HULL_EDGES: i32 = 128;

pub const PARALLEL_EDGE_TOL: Real = fix!(0.005);

pub const MAX_SHAPE_CAST_POINTS: usize = MAX_HULL_VERTICES as usize;

pub const MAX_MANIFOLD_POINTS: usize = 4;

pub const MAX_POINTS_PER_TRIANGLE: usize = 32;

pub const MAX_MESH_CONTACT_TRIANGLES: usize = 256;

pub const GRAPH_COLOR_COUNT: i32 = 24;

pub const CONTACT_MANIFOLD_COUNT_BUCKETS: usize = 8;

pub const TIME_TO_SLEEP: Real = fix!(0.5);

pub const RESTITUTION_ITERATIONS: i32 = 2;

pub const MAX_RESTITUTION_ITERATIONS: i32 = 63;

pub const NULL_NAME: u32 = 0;

pub fn speculative_distance() -> Real {
    fix!(4.0) * linear_slop()
}

pub fn mesh_rest_offset() -> Real {
    fix!(1.0) * linear_slop()
}

pub const CONTACT_RECYCLE_ANGULAR_DISTANCE: Real = fix!(0.99240388);

pub fn contact_recycle_distance() -> Real {
    fix!(10.0) * linear_slop()
}

pub fn min_capsule_length() -> Real {
    linear_slop()
}

pub const MIN_FRICTION_WEIGHT: Real = Real::EPSILON;

pub fn max_aabb_margin() -> Real {
    fix!(0.05)
}

pub const AABB_MARGIN_FRACTION: Real = fix!(0.125);

pub const MAX_WORKERS: i32 = 32;
