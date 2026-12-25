use crate::core::SECRET_COOKIE;
use crate::math_functions::{POS_ZERO, Pos, QUAT_IDENTITY, Quat, VEC3_ZERO, Vec3};
use crate::real::Real;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[repr(i32)]
pub enum BodyType {
    #[default]
    Static = 0,
    Kinematic = 1,
    Dynamic = 2,
}

pub const BODY_TYPE_COUNT: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MotionLocks {
    pub linear_x: bool,
    pub linear_y: bool,
    pub linear_z: bool,
    pub angular_x: bool,
    pub angular_y: bool,
    pub angular_z: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BodyDef {
    pub type_: BodyType,
    pub position: Pos,
    pub rotation: Quat,
    pub linear_velocity: Vec3,
    pub angular_velocity: Vec3,
    pub linear_damping: Real,
    pub angular_damping: Real,
    pub gravity_scale: Real,
    pub sleep_threshold: Real,
    pub safety_factor: Real,
    pub name: String,
    pub user_data: u64,
    pub motion_locks: MotionLocks,
    pub enable_sleep: bool,
    pub is_awake: bool,
    pub is_bullet: bool,
    pub is_enabled: bool,
    pub allow_fast_rotation: bool,
    pub enable_contact_recycling: bool,
    pub internal_value: i32,
}

pub fn default_body_def() -> BodyDef {
    BodyDef {
        type_: BodyType::Static,
        position: POS_ZERO,
        rotation: QUAT_IDENTITY,
        linear_velocity: VEC3_ZERO,
        angular_velocity: VEC3_ZERO,
        linear_damping: fix!(0.0),
        angular_damping: fix!(0.0),
        gravity_scale: fix!(1.0),
        sleep_threshold: fix!(0.05),
        safety_factor: fix!(0.5),
        name: String::new(),
        user_data: 0,
        motion_locks: MotionLocks::default(),
        enable_sleep: true,
        is_awake: true,
        is_bullet: false,
        is_enabled: true,
        allow_fast_rotation: false,
        enable_contact_recycling: true,
        internal_value: SECRET_COOKIE,
    }
}

impl Default for BodyDef {
    fn default() -> Self {
        default_body_def()
    }
}
