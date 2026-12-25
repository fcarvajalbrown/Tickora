use crate::id::{BodyId, ContactId, JointId, ShapeId};
use crate::manifold::Manifold;
use crate::math_functions::{Pos, Vec3, WorldTransform};
use crate::real::Real;

#[derive(Debug, Clone, PartialEq)]
pub struct ContactData {
    pub contact_id: ContactId,
    pub shape_id_a: ShapeId,
    pub shape_id_b: ShapeId,
    pub manifolds: Vec<Manifold>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SensorBeginTouchEvent {
    pub sensor_shape_id: ShapeId,
    pub visitor_shape_id: ShapeId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SensorEndTouchEvent {
    pub sensor_shape_id: ShapeId,
    pub visitor_shape_id: ShapeId,
}

#[derive(Debug, Clone, Copy)]
pub struct SensorEvents<'a> {
    pub begin_events: &'a [SensorBeginTouchEvent],
    pub end_events: &'a [SensorEndTouchEvent],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ContactBeginTouchEvent {
    pub shape_id_a: ShapeId,
    pub shape_id_b: ShapeId,
    pub contact_id: ContactId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ContactEndTouchEvent {
    pub shape_id_a: ShapeId,
    pub shape_id_b: ShapeId,
    pub contact_id: ContactId,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ContactHitEvent {
    pub shape_id_a: ShapeId,
    pub shape_id_b: ShapeId,
    pub contact_id: ContactId,
    pub point: Pos,
    pub normal: Vec3,
    pub approach_speed: Real,
    pub user_material_id_a: u64,
    pub user_material_id_b: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BodyMoveEvent {
    pub user_data: u64,
    pub transform: WorldTransform,
    pub body_id: BodyId,
    pub fell_asleep: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct JointEvent {
    pub joint_id: JointId,
    pub user_data: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct ContactEvents<'a> {
    pub begin_events: &'a [ContactBeginTouchEvent],
    pub end_events: &'a [ContactEndTouchEvent],
    pub hit_events: &'a [ContactHitEvent],
}
