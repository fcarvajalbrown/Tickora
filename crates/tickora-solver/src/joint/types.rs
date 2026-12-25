use crate::core::NULL_INDEX;
use crate::inverse::{Inverse, InverseMatrix3};
use crate::math_functions::{
    MAT3_ZERO, Matrix3, QUAT_IDENTITY, Quat, TRANSFORM_IDENTITY, Transform, VEC2_ZERO, VEC3_ZERO,
    Vec2, Vec3,
};
use crate::real::Real;
use crate::solver::Softness;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[repr(i32)]
pub enum JointType {
    #[default]
    Parallel = 0,
    Distance = 1,
    Filter = 2,
    Motor = 3,
    Prismatic = 4,
    Revolute = 5,
    Spherical = 6,
    Weld = 7,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct JointEdge {
    pub body_id: i32,
    pub prev_key: i32,
    pub next_key: i32,
}

impl Default for JointEdge {
    fn default() -> Self {
        JointEdge {
            body_id: NULL_INDEX,
            prev_key: NULL_INDEX,
            next_key: NULL_INDEX,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Joint {
    pub user_data: u64,

    pub set_index: i32,

    pub color_index: i32,

    pub local_index: i32,

    pub edges: [JointEdge; 2],

    pub joint_id: i32,
    pub island_id: i32,

    pub island_index: i32,

    pub type_: JointType,

    pub generation: u16,

    pub collide_connected: bool,
}

impl Default for Joint {
    fn default() -> Self {
        Joint {
            user_data: 0,
            set_index: NULL_INDEX,
            color_index: NULL_INDEX,
            local_index: NULL_INDEX,
            edges: [JointEdge::default(); 2],
            joint_id: NULL_INDEX,
            island_id: NULL_INDEX,
            island_index: NULL_INDEX,
            type_: JointType::Distance,
            generation: 0,
            collide_connected: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct DistanceJoint {
    pub length: Real,
    pub hertz: Real,
    pub damping_ratio: Real,
    pub lower_spring_force: Real,
    pub upper_spring_force: Real,
    pub min_length: Real,
    pub max_length: Real,

    pub max_motor_force: Real,
    pub motor_speed: Real,

    pub impulse: Real,
    pub lower_impulse: Real,
    pub upper_impulse: Real,
    pub motor_impulse: Real,

    pub index_a: i32,
    pub index_b: i32,
    pub anchor_a: Vec3,
    pub anchor_b: Vec3,
    pub delta_center: Vec3,
    pub distance_softness: Softness,
    pub axial_mass: Real,

    pub enable_spring: bool,
    pub enable_limit: bool,
    pub enable_motor: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MotorJoint {
    pub linear_velocity: Vec3,
    pub angular_velocity: Vec3,
    pub max_velocity_force: Real,
    pub max_velocity_torque: Real,
    pub linear_hertz: Real,
    pub linear_damping_ratio: Real,
    pub max_spring_force: Real,
    pub angular_hertz: Real,
    pub angular_damping_ratio: Real,
    pub max_spring_torque: Real,

    pub linear_velocity_impulse: Vec3,
    pub angular_velocity_impulse: Vec3,
    pub linear_spring_impulse: Vec3,
    pub angular_spring_impulse: Vec3,

    pub linear_spring: Softness,
    pub angular_spring: Softness,

    pub index_a: i32,
    pub index_b: i32,
    pub frame_a: Transform,
    pub frame_b: Transform,
    pub delta_center: Vec3,
    pub angular_mass: Matrix3,
}

impl Default for MotorJoint {
    fn default() -> Self {
        MotorJoint {
            linear_velocity: VEC3_ZERO,
            angular_velocity: VEC3_ZERO,
            max_velocity_force: fix!(0.0),
            max_velocity_torque: fix!(0.0),
            linear_hertz: fix!(0.0),
            linear_damping_ratio: fix!(0.0),
            max_spring_force: fix!(0.0),
            angular_hertz: fix!(0.0),
            angular_damping_ratio: fix!(0.0),
            max_spring_torque: fix!(0.0),
            linear_velocity_impulse: VEC3_ZERO,
            angular_velocity_impulse: VEC3_ZERO,
            linear_spring_impulse: VEC3_ZERO,
            angular_spring_impulse: VEC3_ZERO,
            linear_spring: Softness::default(),
            angular_spring: Softness::default(),
            index_a: NULL_INDEX,
            index_b: NULL_INDEX,
            frame_a: TRANSFORM_IDENTITY,
            frame_b: TRANSFORM_IDENTITY,
            delta_center: VEC3_ZERO,
            angular_mass: MAT3_ZERO,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ParallelJoint {
    pub hertz: Real,
    pub damping_ratio: Real,
    pub max_torque: Real,

    pub perp_impulse: Vec2,
    pub perp_axis_x: Vec3,
    pub perp_axis_y: Vec3,

    pub quat_a: Quat,
    pub quat_b: Quat,
    pub index_a: i32,
    pub index_b: i32,
    pub softness: Softness,
}

impl Default for ParallelJoint {
    fn default() -> Self {
        ParallelJoint {
            hertz: fix!(0.0),
            damping_ratio: fix!(0.0),
            max_torque: fix!(0.0),
            perp_impulse: VEC2_ZERO,
            perp_axis_x: VEC3_ZERO,
            perp_axis_y: VEC3_ZERO,
            quat_a: QUAT_IDENTITY,
            quat_b: QUAT_IDENTITY,
            index_a: NULL_INDEX,
            index_b: NULL_INDEX,
            softness: Softness::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PrismaticJoint {
    pub perp_impulse: Vec2,
    pub angular_impulse: Vec3,
    pub spring_impulse: Real,
    pub motor_impulse: Real,
    pub lower_impulse: Real,
    pub upper_impulse: Real,
    pub hertz: Real,
    pub damping_ratio: Real,
    pub max_motor_force: Real,
    pub motor_speed: Real,
    pub target_translation: Real,
    pub lower_translation: Real,
    pub upper_translation: Real,

    pub index_a: i32,
    pub index_b: i32,
    pub frame_a: Transform,
    pub frame_b: Transform,
    pub joint_axis: Vec3,
    pub perp_axis_y: Vec3,
    pub perp_axis_z: Vec3,
    pub delta_center: Vec3,
    pub delta_angle: Real,
    pub rotation_mass: Matrix3,
    pub spring_softness: Softness,

    pub enable_spring: bool,
    pub enable_limit: bool,
    pub enable_motor: bool,
}

impl Default for PrismaticJoint {
    fn default() -> Self {
        PrismaticJoint {
            perp_impulse: VEC2_ZERO,
            angular_impulse: VEC3_ZERO,
            spring_impulse: fix!(0.0),
            motor_impulse: fix!(0.0),
            lower_impulse: fix!(0.0),
            upper_impulse: fix!(0.0),
            hertz: fix!(0.0),
            damping_ratio: fix!(0.0),
            max_motor_force: fix!(0.0),
            motor_speed: fix!(0.0),
            target_translation: fix!(0.0),
            lower_translation: fix!(0.0),
            upper_translation: fix!(0.0),
            index_a: NULL_INDEX,
            index_b: NULL_INDEX,
            frame_a: TRANSFORM_IDENTITY,
            frame_b: TRANSFORM_IDENTITY,
            joint_axis: VEC3_ZERO,
            perp_axis_y: VEC3_ZERO,
            perp_axis_z: VEC3_ZERO,
            delta_center: VEC3_ZERO,
            delta_angle: fix!(0.0),
            rotation_mass: MAT3_ZERO,
            spring_softness: Softness::default(),
            enable_spring: false,
            enable_limit: false,
            enable_motor: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RevoluteJoint {
    pub linear_impulse: Vec3,
    pub perp_impulse: Vec2,
    pub spring_impulse: Real,
    pub motor_impulse: Real,
    pub lower_impulse: Real,
    pub upper_impulse: Real,
    pub hertz: Real,
    pub damping_ratio: Real,
    pub max_motor_torque: Real,
    pub motor_speed: Real,
    pub target_angle: Real,
    pub lower_angle: Real,
    pub upper_angle: Real,

    pub index_a: i32,
    pub index_b: i32,
    pub frame_a: Transform,
    pub frame_b: Transform,
    pub rotation_axis_z: Vec3,
    pub perp_axis_x: Vec3,
    pub perp_axis_y: Vec3,
    pub delta_center: Vec3,
    pub delta_angle: Real,
    pub axial_mass: Real,
    pub spring_softness: Softness,

    pub enable_spring: bool,
    pub enable_motor: bool,
    pub enable_limit: bool,
}

impl Default for RevoluteJoint {
    fn default() -> Self {
        RevoluteJoint {
            linear_impulse: VEC3_ZERO,
            perp_impulse: VEC2_ZERO,
            spring_impulse: fix!(0.0),
            motor_impulse: fix!(0.0),
            lower_impulse: fix!(0.0),
            upper_impulse: fix!(0.0),
            hertz: fix!(0.0),
            damping_ratio: fix!(0.0),
            max_motor_torque: fix!(0.0),
            motor_speed: fix!(0.0),
            target_angle: fix!(0.0),
            lower_angle: fix!(0.0),
            upper_angle: fix!(0.0),
            index_a: NULL_INDEX,
            index_b: NULL_INDEX,
            frame_a: TRANSFORM_IDENTITY,
            frame_b: TRANSFORM_IDENTITY,
            rotation_axis_z: VEC3_ZERO,
            perp_axis_x: VEC3_ZERO,
            perp_axis_y: VEC3_ZERO,
            delta_center: VEC3_ZERO,
            delta_angle: fix!(0.0),
            axial_mass: fix!(0.0),
            spring_softness: Softness::default(),
            enable_spring: false,
            enable_motor: false,
            enable_limit: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SphericalJoint {
    pub linear_impulse: Vec3,
    pub spring_impulse: Vec3,
    pub motor_impulse: Vec3,
    pub lower_twist_impulse: Real,
    pub upper_twist_impulse: Real,
    pub swing_impulse: Real,
    pub hertz: Real,
    pub damping_ratio: Real,
    pub max_motor_torque: Real,
    pub motor_velocity: Vec3,
    pub lower_twist_angle: Real,
    pub upper_twist_angle: Real,
    pub cone_angle: Real,
    pub target_rotation: Quat,

    pub index_a: i32,
    pub index_b: i32,
    pub frame_a: Transform,
    pub frame_b: Transform,
    pub delta_center: Vec3,
    pub swing_axis: Vec3,
    pub twist_jacobian: Vec3,

    pub rotation_mass: Matrix3,
    pub swing_mass: Real,
    pub twist_mass: Real,
    pub spring_softness: Softness,

    pub cached_anchor_a: Vec3,
    pub cached_anchor_b: Vec3,
    pub geometry_generation: i32,

    pub enable_spring: bool,
    pub enable_motor: bool,
    pub enable_cone_limit: bool,
    pub enable_twist_limit: bool,
}

impl Default for SphericalJoint {
    fn default() -> Self {
        SphericalJoint {
            linear_impulse: VEC3_ZERO,
            spring_impulse: VEC3_ZERO,
            motor_impulse: VEC3_ZERO,
            lower_twist_impulse: fix!(0.0),
            upper_twist_impulse: fix!(0.0),
            swing_impulse: fix!(0.0),
            hertz: fix!(0.0),
            damping_ratio: fix!(0.0),
            max_motor_torque: fix!(0.0),
            motor_velocity: VEC3_ZERO,
            lower_twist_angle: fix!(0.0),
            upper_twist_angle: fix!(0.0),
            cone_angle: fix!(0.0),
            target_rotation: QUAT_IDENTITY,
            index_a: NULL_INDEX,
            index_b: NULL_INDEX,
            frame_a: TRANSFORM_IDENTITY,
            frame_b: TRANSFORM_IDENTITY,
            delta_center: VEC3_ZERO,
            swing_axis: VEC3_ZERO,
            twist_jacobian: VEC3_ZERO,
            rotation_mass: MAT3_ZERO,
            swing_mass: fix!(0.0),
            twist_mass: fix!(0.0),
            spring_softness: Softness::default(),
            cached_anchor_a: VEC3_ZERO,
            cached_anchor_b: VEC3_ZERO,
            geometry_generation: 0,
            enable_spring: false,
            enable_motor: false,
            enable_cone_limit: false,
            enable_twist_limit: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WeldJoint {
    pub linear_hertz: Real,
    pub linear_damping_ratio: Real,
    pub angular_hertz: Real,
    pub angular_damping_ratio: Real,

    pub linear_spring: Softness,
    pub angular_spring: Softness,
    pub linear_impulse: Vec3,
    pub angular_impulse: Vec3,

    pub index_a: i32,
    pub index_b: i32,
    pub frame_a: Transform,
    pub frame_b: Transform,
    pub delta_center: Vec3,

    pub angular_mass: Matrix3,
}

impl Default for WeldJoint {
    fn default() -> Self {
        WeldJoint {
            linear_hertz: fix!(0.0),
            linear_damping_ratio: fix!(0.0),
            angular_hertz: fix!(0.0),
            angular_damping_ratio: fix!(0.0),
            linear_spring: Softness::default(),
            angular_spring: Softness::default(),
            linear_impulse: VEC3_ZERO,
            angular_impulse: VEC3_ZERO,
            index_a: NULL_INDEX,
            index_b: NULL_INDEX,
            frame_a: TRANSFORM_IDENTITY,
            frame_b: TRANSFORM_IDENTITY,
            delta_center: VEC3_ZERO,
            angular_mass: MAT3_ZERO,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum JointUnion {
    Distance(DistanceJoint),
    Filter,
    Motor(MotorJoint),
    Parallel(ParallelJoint),
    Revolute(RevoluteJoint),
    Spherical(SphericalJoint),
    Prismatic(PrismaticJoint),
    Weld(WeldJoint),
}

impl JointUnion {
    pub fn empty(joint_type: JointType) -> Self {
        match joint_type {
            JointType::Distance => JointUnion::Distance(DistanceJoint::default()),
            JointType::Filter => JointUnion::Filter,
            JointType::Motor => JointUnion::Motor(MotorJoint::default()),
            JointType::Parallel => JointUnion::Parallel(ParallelJoint::default()),
            JointType::Prismatic => JointUnion::Prismatic(PrismaticJoint::default()),
            JointType::Revolute => JointUnion::Revolute(RevoluteJoint::default()),
            JointType::Spherical => JointUnion::Spherical(SphericalJoint::default()),
            JointType::Weld => JointUnion::Weld(WeldJoint::default()),
        }
    }
}

impl Default for JointUnion {
    fn default() -> Self {
        JointUnion::Distance(DistanceJoint::default())
    }
}

impl JointSim {
    pub fn distance(&self) -> &DistanceJoint {
        match &self.union_ {
            JointUnion::Distance(joint) => joint,
            _ => unreachable!("joint union is not a distance joint"),
        }
    }

    pub fn distance_mut(&mut self) -> &mut DistanceJoint {
        match &mut self.union_ {
            JointUnion::Distance(joint) => joint,
            _ => unreachable!("joint union is not a distance joint"),
        }
    }

    pub fn parallel(&self) -> &ParallelJoint {
        match &self.union_ {
            JointUnion::Parallel(joint) => joint,
            _ => unreachable!("joint union is not a parallel joint"),
        }
    }

    pub fn parallel_mut(&mut self) -> &mut ParallelJoint {
        match &mut self.union_ {
            JointUnion::Parallel(joint) => joint,
            _ => unreachable!("joint union is not a parallel joint"),
        }
    }

    pub fn weld(&self) -> &WeldJoint {
        match &self.union_ {
            JointUnion::Weld(joint) => joint,
            _ => unreachable!("joint union is not a weld joint"),
        }
    }

    pub fn weld_mut(&mut self) -> &mut WeldJoint {
        match &mut self.union_ {
            JointUnion::Weld(joint) => joint,
            _ => unreachable!("joint union is not a weld joint"),
        }
    }

    pub fn revolute(&self) -> &RevoluteJoint {
        match &self.union_ {
            JointUnion::Revolute(joint) => joint,
            _ => unreachable!("joint union is not a revolute joint"),
        }
    }

    pub fn revolute_mut(&mut self) -> &mut RevoluteJoint {
        match &mut self.union_ {
            JointUnion::Revolute(joint) => joint,
            _ => unreachable!("joint union is not a revolute joint"),
        }
    }

    pub fn prismatic(&self) -> &PrismaticJoint {
        match &self.union_ {
            JointUnion::Prismatic(joint) => joint,
            _ => unreachable!("joint union is not a prismatic joint"),
        }
    }

    pub fn prismatic_mut(&mut self) -> &mut PrismaticJoint {
        match &mut self.union_ {
            JointUnion::Prismatic(joint) => joint,
            _ => unreachable!("joint union is not a prismatic joint"),
        }
    }

    pub fn motor(&self) -> &MotorJoint {
        match &self.union_ {
            JointUnion::Motor(joint) => joint,
            _ => unreachable!("joint union is not a motor joint"),
        }
    }

    pub fn motor_mut(&mut self) -> &mut MotorJoint {
        match &mut self.union_ {
            JointUnion::Motor(joint) => joint,
            _ => unreachable!("joint union is not a motor joint"),
        }
    }

    pub fn spherical(&self) -> &SphericalJoint {
        match &self.union_ {
            JointUnion::Spherical(joint) => joint,
            _ => unreachable!("joint union is not a spherical joint"),
        }
    }

    pub fn spherical_mut(&mut self) -> &mut SphericalJoint {
        match &mut self.union_ {
            JointUnion::Spherical(joint) => joint,
            _ => unreachable!("joint union is not a spherical joint"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct JointSim {
    pub joint_id: i32,

    pub body_id_a: i32,
    pub body_id_b: i32,

    pub type_: JointType,

    pub local_frame_a: Transform,
    pub local_frame_b: Transform,

    pub inv_mass_a: Inverse,
    pub inv_mass_b: Inverse,
    pub inv_i_a: InverseMatrix3,
    pub inv_i_b: InverseMatrix3,

    pub constraint_hertz: Real,
    pub constraint_damping_ratio: Real,

    pub constraint_softness: Softness,

    pub force_threshold: Real,
    pub torque_threshold: Real,

    pub fixed_rotation: bool,

    pub union_: JointUnion,
}

impl Default for JointSim {
    fn default() -> Self {
        JointSim {
            joint_id: NULL_INDEX,
            body_id_a: NULL_INDEX,
            body_id_b: NULL_INDEX,
            type_: JointType::Distance,
            local_frame_a: TRANSFORM_IDENTITY,
            local_frame_b: TRANSFORM_IDENTITY,
            inv_mass_a: Inverse::ZERO,
            inv_mass_b: Inverse::ZERO,
            inv_i_a: InverseMatrix3::ZERO,
            inv_i_b: InverseMatrix3::ZERO,
            constraint_hertz: fix!(0.0),
            constraint_damping_ratio: fix!(0.0),
            constraint_softness: Softness::default(),
            force_threshold: fix!(0.0),
            torque_threshold: fix!(0.0),
            fixed_rotation: false,
            union_: JointUnion::default(),
        }
    }
}
