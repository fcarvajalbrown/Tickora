use crate::constants::huge;
use crate::core::SECRET_COOKIE;
use crate::id::BodyId;
use crate::math_functions::{QUAT_IDENTITY, Quat, TRANSFORM_IDENTITY, Transform, VEC3_ZERO, Vec3};
use crate::real::Real;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JointDef {
    pub user_data: u64,

    pub body_id_a: BodyId,

    pub body_id_b: BodyId,

    pub local_frame_a: Transform,

    pub local_frame_b: Transform,

    pub force_threshold: Real,

    pub torque_threshold: Real,

    pub constraint_hertz: Real,

    pub constraint_damping_ratio: Real,

    pub collide_connected: bool,

    pub internal_value: i32,
}

pub(crate) fn default_joint_def() -> JointDef {
    JointDef {
        user_data: 0,
        body_id_a: BodyId::default(),
        body_id_b: BodyId::default(),
        local_frame_a: Transform {
            q: QUAT_IDENTITY,
            ..TRANSFORM_IDENTITY
        },
        local_frame_b: Transform {
            q: QUAT_IDENTITY,
            ..TRANSFORM_IDENTITY
        },
        force_threshold: Real::MAX,
        torque_threshold: Real::MAX,
        constraint_hertz: fix!(60.0),
        constraint_damping_ratio: fix!(2.0),
        collide_connected: false,
        internal_value: SECRET_COOKIE,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceJointDef {
    pub base: JointDef,
    pub length: Real,
    pub enable_spring: bool,
    pub lower_spring_force: Real,
    pub upper_spring_force: Real,
    pub hertz: Real,
    pub damping_ratio: Real,
    pub enable_limit: bool,
    pub min_length: Real,
    pub max_length: Real,
    pub enable_motor: bool,
    pub max_motor_force: Real,
    pub motor_speed: Real,
}

pub fn default_distance_joint_def() -> DistanceJointDef {
    DistanceJointDef {
        base: default_joint_def(),
        length: fix!(1.0),
        enable_spring: false,
        lower_spring_force: -Real::MAX,
        upper_spring_force: Real::MAX,
        hertz: fix!(0.0),
        damping_ratio: fix!(0.0),
        enable_limit: false,
        min_length: fix!(0.0),
        max_length: huge(),
        enable_motor: false,
        max_motor_force: fix!(0.0),
        motor_speed: fix!(0.0),
    }
}

impl Default for DistanceJointDef {
    fn default() -> Self {
        default_distance_joint_def()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorJointDef {
    pub base: JointDef,
    pub linear_velocity: Vec3,
    pub max_velocity_force: Real,
    pub angular_velocity: Vec3,
    pub max_velocity_torque: Real,
    pub linear_hertz: Real,
    pub linear_damping_ratio: Real,
    pub max_spring_force: Real,
    pub angular_hertz: Real,
    pub angular_damping_ratio: Real,
    pub max_spring_torque: Real,
}

pub fn default_motor_joint_def() -> MotorJointDef {
    MotorJointDef {
        base: default_joint_def(),
        linear_velocity: VEC3_ZERO,
        max_velocity_force: fix!(0.0),
        angular_velocity: VEC3_ZERO,
        max_velocity_torque: fix!(0.0),
        linear_hertz: fix!(0.0),
        linear_damping_ratio: fix!(0.0),
        max_spring_force: fix!(0.0),
        angular_hertz: fix!(0.0),
        angular_damping_ratio: fix!(0.0),
        max_spring_torque: fix!(0.0),
    }
}

impl Default for MotorJointDef {
    fn default() -> Self {
        default_motor_joint_def()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterJointDef {
    pub base: JointDef,
}

pub fn default_filter_joint_def() -> FilterJointDef {
    FilterJointDef {
        base: default_joint_def(),
    }
}

impl Default for FilterJointDef {
    fn default() -> Self {
        default_filter_joint_def()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParallelJointDef {
    pub base: JointDef,
    pub hertz: Real,
    pub damping_ratio: Real,
    pub max_torque: Real,
}

pub fn default_parallel_joint_def() -> ParallelJointDef {
    ParallelJointDef {
        base: default_joint_def(),
        hertz: fix!(1.0),
        damping_ratio: fix!(1.0),
        max_torque: Real::MAX,
    }
}

impl Default for ParallelJointDef {
    fn default() -> Self {
        default_parallel_joint_def()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrismaticJointDef {
    pub base: JointDef,
    pub enable_spring: bool,
    pub hertz: Real,
    pub damping_ratio: Real,
    pub target_translation: Real,
    pub enable_limit: bool,
    pub lower_translation: Real,
    pub upper_translation: Real,
    pub enable_motor: bool,
    pub max_motor_force: Real,
    pub motor_speed: Real,
}

pub fn default_prismatic_joint_def() -> PrismaticJointDef {
    PrismaticJointDef {
        base: default_joint_def(),
        enable_spring: false,
        hertz: fix!(0.0),
        damping_ratio: fix!(0.0),
        target_translation: fix!(0.0),
        enable_limit: false,
        lower_translation: fix!(0.0),
        upper_translation: fix!(0.0),
        enable_motor: false,
        max_motor_force: fix!(0.0),
        motor_speed: fix!(0.0),
    }
}

impl Default for PrismaticJointDef {
    fn default() -> Self {
        default_prismatic_joint_def()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RevoluteJointDef {
    pub base: JointDef,
    pub target_angle: Real,
    pub enable_spring: bool,
    pub hertz: Real,
    pub damping_ratio: Real,
    pub enable_limit: bool,
    pub lower_angle: Real,
    pub upper_angle: Real,
    pub enable_motor: bool,
    pub max_motor_torque: Real,
    pub motor_speed: Real,
}

pub fn default_revolute_joint_def() -> RevoluteJointDef {
    RevoluteJointDef {
        base: default_joint_def(),
        target_angle: fix!(0.0),
        enable_spring: false,
        hertz: fix!(0.0),
        damping_ratio: fix!(0.0),
        enable_limit: false,
        lower_angle: fix!(0.0),
        upper_angle: fix!(0.0),
        enable_motor: false,
        max_motor_torque: fix!(0.0),
        motor_speed: fix!(0.0),
    }
}

impl Default for RevoluteJointDef {
    fn default() -> Self {
        default_revolute_joint_def()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalJointDef {
    pub base: JointDef,
    pub enable_spring: bool,
    pub hertz: Real,
    pub damping_ratio: Real,
    pub target_rotation: Quat,
    pub enable_cone_limit: bool,
    pub cone_angle: Real,
    pub enable_twist_limit: bool,
    pub lower_twist_angle: Real,
    pub upper_twist_angle: Real,
    pub enable_motor: bool,
    pub max_motor_torque: Real,
    pub motor_velocity: Vec3,
}

pub fn default_spherical_joint_def() -> SphericalJointDef {
    SphericalJointDef {
        base: default_joint_def(),
        enable_spring: false,
        hertz: fix!(0.0),
        damping_ratio: fix!(0.0),
        target_rotation: QUAT_IDENTITY,
        enable_cone_limit: false,
        cone_angle: fix!(0.0),
        enable_twist_limit: false,
        lower_twist_angle: fix!(0.0),
        upper_twist_angle: fix!(0.0),
        enable_motor: false,
        max_motor_torque: fix!(0.0),
        motor_velocity: VEC3_ZERO,
    }
}

impl Default for SphericalJointDef {
    fn default() -> Self {
        default_spherical_joint_def()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeldJointDef {
    pub base: JointDef,
    pub linear_hertz: Real,
    pub angular_hertz: Real,
    pub linear_damping_ratio: Real,
    pub angular_damping_ratio: Real,
}

pub fn default_weld_joint_def() -> WeldJointDef {
    WeldJointDef {
        base: default_joint_def(),
        linear_hertz: fix!(0.0),
        angular_hertz: fix!(0.0),
        linear_damping_ratio: fix!(0.0),
        angular_damping_ratio: fix!(0.0),
    }
}

impl Default for WeldJointDef {
    fn default() -> Self {
        default_weld_joint_def()
    }
}
