#![allow(dead_code)]

use super::common::from_f64;
use tickora_solver::body::create_body;
use tickora_solver::fix;
use tickora_solver::geometry::{Capsule, Sphere, SurfaceMaterial};
use tickora_solver::id::BodyId;
use tickora_solver::math_functions::{QUAT_IDENTITY, Quat, Transform, VEC3_ZERO, Vec3};
use tickora_solver::math_functions::{distance, make_quat_from_axis_angle};
use tickora_solver::mesh::{MeshData, MeshDef, create_mesh};
use tickora_solver::real::Real;
use tickora_solver::trig::PI;
use tickora_solver::types::{BodyDef, ShapeDef, WorldDef};
use tickora_solver::world::World;

pub const EIGHT_STEPS: Real = Real::from_raw(8);

pub fn r(value: f64) -> Real {
    from_f64(value)
}

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(r(x), r(y), r(z))
}

pub fn ball(center: Vec3, radius: f64) -> Sphere {
    Sphere {
        center,
        radius: r(radius),
    }
}

pub fn pill(center1: Vec3, center2: Vec3, radius: f64) -> Capsule {
    Capsule {
        center1,
        center2,
        radius: r(radius),
    }
}

pub fn placed(position: Vec3) -> Transform {
    Transform {
        p: position,
        q: QUAT_IDENTITY,
    }
}

pub fn quarter_turn(axis: Vec3) -> Quat {
    make_quat_from_axis_angle(axis, fix!(0.5) * PI)
}

pub fn small(value: Real, tolerance: Real) {
    near(value, Real::ZERO, tolerance);
}

pub fn near(value: Real, wanted: Real, tolerance: Real) {
    assert!(
        (value - wanted).abs() <= tolerance,
        "{} is not near {}, tolerance {}",
        value.raw(),
        wanted.raw(),
        tolerance.raw()
    );
}

pub fn near_vec(value: Vec3, wanted: Vec3, tolerance: Real) {
    near(value.x, wanted.x, tolerance);
    near(value.y, wanted.y, tolerance);
    near(value.z, wanted.z, tolerance);
}

pub fn near_distance(value: Vec3, wanted: Vec3, tolerance: Real) {
    small(distance(value, wanted), tolerance);
}

pub fn world_without_gravity() -> World {
    World::new(&WorldDef {
        gravity: VEC3_ZERO,
        ..WorldDef::default()
    })
}

pub fn world_with_body() -> (World, BodyId) {
    let mut world = World::new(&WorldDef::default());
    let body = create_body(&mut world, &BodyDef::default());
    (world, body)
}

pub fn material(friction: f64, user_material_id: u64) -> SurfaceMaterial {
    SurfaceMaterial {
        friction: r(friction),
        user_material_id,
        ..SurfaceMaterial::default()
    }
}

pub fn made_of(materials: &[SurfaceMaterial]) -> ShapeDef {
    ShapeDef {
        materials: materials.to_vec(),
        ..ShapeDef::default()
    }
}

pub fn two_material_mesh() -> MeshData {
    let mesh = create_mesh(
        &MeshDef {
            vertices: vec![
                v(-3.0, 0.0, -1.0),
                v(-2.0, 0.0, 1.0),
                v(-1.0, 0.0, -1.0),
                v(1.0, 0.0, -1.0),
                v(2.0, 0.0, 1.0),
                v(3.0, 0.0, -1.0),
            ],
            indices: vec![0, 1, 2, 3, 4, 5],
            material_indices: vec![0, 1],
            ..MeshDef::default()
        },
        None,
    )
    .unwrap();
    assert_eq!(mesh.material_count, 2);
    mesh
}
