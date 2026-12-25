use crate::distance::ShapeProxy;
use crate::math_functions::{MAT3_ZERO, Matrix3, Plane, VEC3_ZERO, Vec3};
use crate::real::Real;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MassData {
    pub mass: Real,
    pub center: Vec3,
    pub inertia: Matrix3,
}

impl Default for MassData {
    fn default() -> Self {
        MassData {
            mass: fix!(0.0),
            center: VEC3_ZERO,
            inertia: MAT3_ZERO,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Sphere {
    pub center: Vec3,
    pub radius: Real,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Capsule {
    pub center1: Vec3,
    pub center2: Vec3,
    pub radius: Real,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RayCastInput {
    pub origin: Vec3,
    pub translation: Vec3,
    pub max_fraction: Real,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShapeCastInput {
    pub proxy: ShapeProxy,
    pub translation: Vec3,
    pub max_fraction: Real,
    pub can_encroach: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneResult {
    pub plane: Plane,
    pub point: Vec3,
    pub triangle_index: i32,
    pub child_index: i32,
    pub material_index: i32,
}

impl Default for PlaneResult {
    fn default() -> Self {
        PlaneResult {
            plane: Plane {
                normal: VEC3_ZERO,
                offset: fix!(0.0),
            },
            point: VEC3_ZERO,
            triangle_index: 0,
            child_index: 0,
            material_index: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionPlane {
    pub plane: Plane,
    pub push_limit: Real,
    pub push: Real,
    pub clip_velocity: bool,
}

impl Default for CollisionPlane {
    fn default() -> Self {
        CollisionPlane {
            plane: Plane {
                normal: VEC3_ZERO,
                offset: fix!(0.0),
            },
            push_limit: fix!(0.0),
            push: fix!(0.0),
            clip_velocity: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlaneSolverResult {
    pub delta: Vec3,
    pub iteration_count: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[repr(C)]
pub struct SurfaceMaterial {
    pub friction: Real,
    pub restitution: Real,
    pub rolling_resistance: Real,
    pub tangent_velocity: Vec3,
    pub user_material_id: u64,
    pub custom_color: u32,
}

impl Default for SurfaceMaterial {
    fn default() -> Self {
        default_surface_material()
    }
}

pub fn default_surface_material() -> SurfaceMaterial {
    SurfaceMaterial {
        friction: fix!(0.6),
        restitution: fix!(0.0),
        rolling_resistance: fix!(0.0),
        tangent_velocity: VEC3_ZERO,
        user_material_id: 0,
        custom_color: 0,
    }
}

pub const SURFACE_MATERIAL_SIZE: usize = 64;

impl SurfaceMaterial {
    pub fn to_bytes(self) -> [u8; SURFACE_MATERIAL_SIZE] {
        let mut buf = [0u8; SURFACE_MATERIAL_SIZE];
        buf[0..8].copy_from_slice(&self.friction.raw().to_le_bytes());
        buf[8..16].copy_from_slice(&self.restitution.raw().to_le_bytes());
        buf[16..24].copy_from_slice(&self.rolling_resistance.raw().to_le_bytes());
        buf[24..32].copy_from_slice(&self.tangent_velocity.x.raw().to_le_bytes());
        buf[32..40].copy_from_slice(&self.tangent_velocity.y.raw().to_le_bytes());
        buf[40..48].copy_from_slice(&self.tangent_velocity.z.raw().to_le_bytes());
        buf[48..56].copy_from_slice(&self.user_material_id.to_le_bytes());
        buf[56..60].copy_from_slice(&self.custom_color.to_le_bytes());
        buf
    }

    pub fn from_bytes(buf: &[u8]) -> Self {
        debug_assert!(buf.len() >= SURFACE_MATERIAL_SIZE);
        let read_real =
            |o: usize| Real::from_raw(i64::from_le_bytes(buf[o..o + 8].try_into().unwrap()));
        Self {
            friction: read_real(0),
            restitution: read_real(8),
            rolling_resistance: read_real(16),
            tangent_velocity: Vec3 {
                x: read_real(24),
                y: read_real(32),
                z: read_real(40),
            },
            user_material_id: u64::from_le_bytes(buf[48..56].try_into().unwrap()),
            custom_color: u32::from_le_bytes(buf[56..60].try_into().unwrap()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum ShapeType {
    #[default]
    Capsule = 0,
    Compound = 1,
    Height = 2,
    Hull = 3,
    Mesh = 4,
    Sphere = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShapeExtent {
    pub min_extent: Real,
    pub max_extent: Vec3,
}
