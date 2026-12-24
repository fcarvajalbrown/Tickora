#![allow(dead_code)]

use tickora_solver::body::{
    body_disable, body_enable, body_get_contact_capacity, body_get_joints, body_is_awake,
    body_set_angular_velocity, body_set_awake, body_set_linear_velocity, body_set_motion_locks,
    body_set_transform, body_set_type, create_body,
};
use tickora_solver::constants::{huge, linear_slop};
use tickora_solver::events::JointEvent;
use tickora_solver::hull::make_cube_hull;
use tickora_solver::id::{BodyId, JointId};
use tickora_solver::math_functions::{Pos, Quat, Vec3};
use tickora_solver::real::Real;
use tickora_solver::shape::create_hull_shape;
use tickora_solver::types::{BodyDef, BodyType, MotionLocks, ShapeDef};
use tickora_solver::world::{
    World, world_enable_warm_starting, world_get_counters, world_get_joint_events,
};

pub fn contacts_of(world: &World, body: BodyId) -> i32 {
    body_get_contact_capacity(world, body)
}

pub fn joints_of(world: &World, body: BodyId) -> Vec<JointId> {
    body_get_joints(world, body, 8)
}

pub fn joint_events(world: &World) -> &[JointEvent] {
    world_get_joint_events(world)
}

pub fn give_speed(world: &mut World, body: BodyId, speed: Vec3) {
    body_set_linear_velocity(world, body, speed);
}

pub fn give_turn(world: &mut World, body: BodyId, turning: Vec3) {
    body_set_angular_velocity(world, body, turning);
}

pub fn put_at(world: &mut World, body: BodyId, place: Pos, turn: Quat) {
    body_set_transform(world, body, place, turn);
}

pub fn put_to_sleep(world: &mut World, body: BodyId) {
    body_set_awake(world, body, false);
}

pub fn turn_into(world: &mut World, body: BodyId, type_: BodyType) {
    body_set_type(world, body, type_);
}

pub fn switch_off(world: &mut World, body: BodyId) {
    body_disable(world, body);
}

pub fn switch_on(world: &mut World, body: BodyId) {
    body_enable(world, body);
}

pub fn stop_from_turning(world: &mut World, body: BodyId) {
    let locks = MotionLocks {
        angular_x: true,
        angular_y: true,
        angular_z: true,
        ..MotionLocks::default()
    };
    body_set_motion_locks(world, body, locks);
}

pub fn forget_pushes_every_tick(world: &mut World) {
    world_enable_warm_starting(world, false);
}

pub fn remember_pushes(world: &mut World) {
    world_enable_warm_starting(world, true);
}

pub fn let_turn_again(world: &mut World, body: BodyId) {
    body_set_motion_locks(world, body, MotionLocks::default());
}

pub fn wake_up(world: &mut World, body: BodyId) {
    body_set_awake(world, body, true);
}

pub fn is_awake(world: &World, body: BodyId) -> bool {
    body_is_awake(world, body)
}

pub fn joints_in_each_color(world: &World) -> Vec<i32> {
    world_get_counters(world).color_counts.to_vec()
}

pub fn shortest_length() -> Real {
    linear_slop()
}

pub fn longest_length() -> Real {
    huge()
}

pub fn add_cube_with(world: &mut World, def: &BodyDef, shape: &ShapeDef, half: Real) -> BodyId {
    let body = create_body(world, def);
    create_hull_shape(world, body, shape, &make_cube_hull(half).base);
    body
}
