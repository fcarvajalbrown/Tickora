use super::ShapeGeometry;
use super::lifecycle::{
    compute_shape_margin, destroy_shape_allocation_for_shape_change, get_shape,
};
use super::mutators::reset_proxy;
use crate::geometry::{Capsule, Sphere};
use crate::height_field::HeightFieldData;
use crate::hull::{HullData, is_valid_hull};
use crate::id::ShapeId;
use crate::math_functions::{Vec3, is_valid_vec3, safe_scale};
use crate::mesh::{Mesh, MeshData, is_valid_mesh};
use crate::world::World;
use std::sync::Arc;

pub fn shape_get_sphere(world: &World, shape_id: ShapeId) -> Sphere {
    let index = get_shape(world, shape_id);
    match &world.shapes[index as usize].geometry {
        ShapeGeometry::Sphere(sphere) => *sphere,
        _ => {
            debug_assert!(false, "shape is not a sphere");
            Sphere::default()
        }
    }
}

pub fn shape_get_capsule(world: &World, shape_id: ShapeId) -> Capsule {
    let index = get_shape(world, shape_id);
    match &world.shapes[index as usize].geometry {
        ShapeGeometry::Capsule(capsule) => *capsule,
        _ => {
            debug_assert!(false, "shape is not a capsule");
            Capsule::default()
        }
    }
}

pub fn shape_get_mesh(world: &World, shape_id: ShapeId) -> Option<Mesh<'_>> {
    let index = get_shape(world, shape_id);
    match &world.shapes[index as usize].geometry {
        ShapeGeometry::Mesh { data, scale } => Some(Mesh::new(data, *scale)),
        _ => {
            debug_assert!(false, "shape is not a mesh");
            None
        }
    }
}

pub fn shape_get_height_field(world: &World, shape_id: ShapeId) -> Option<&HeightFieldData> {
    let index = get_shape(world, shape_id);
    match &world.shapes[index as usize].geometry {
        ShapeGeometry::HeightField(height_field) => Some(height_field),
        _ => {
            debug_assert!(false, "shape is not a height field");
            None
        }
    }
}

pub fn shape_set_sphere(world: &mut World, shape_id: ShapeId, sphere: &Sphere) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.locked = true;

    let index = get_shape(world, shape_id);
    destroy_shape_allocation_for_shape_change(world, index);

    {
        let shape = &mut world.shapes[index as usize];
        shape.geometry = ShapeGeometry::Sphere(*sphere);
        shape.aabb_margin = compute_shape_margin(shape);
    }

    let wake_bodies = true;
    let destroy_proxy = true;
    reset_proxy(world, index, wake_bodies, destroy_proxy);

    world.locked = false;
}

pub fn shape_set_capsule(world: &mut World, shape_id: ShapeId, capsule: &Capsule) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.locked = true;

    let index = get_shape(world, shape_id);
    destroy_shape_allocation_for_shape_change(world, index);

    {
        let shape = &mut world.shapes[index as usize];
        shape.geometry = ShapeGeometry::Capsule(*capsule);
        shape.aabb_margin = compute_shape_margin(shape);
    }

    let wake_bodies = true;
    let destroy_proxy = true;
    reset_proxy(world, index, wake_bodies, destroy_proxy);

    world.locked = false;
}

pub fn shape_set_mesh(world: &mut World, shape_id: ShapeId, mesh: &MeshData, scale: Vec3) {
    debug_assert!(is_valid_vec3(scale));
    debug_assert!(is_valid_mesh(Some(mesh)));
    debug_assert!(mesh.hash != 0);

    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.locked = true;

    let index = get_shape(world, shape_id);
    destroy_shape_allocation_for_shape_change(world, index);

    {
        let shape = &mut world.shapes[index as usize];
        shape.geometry = ShapeGeometry::Mesh {
            data: Arc::new(mesh.clone()),
            scale: safe_scale(scale),
        };
        shape.aabb_margin = compute_shape_margin(shape);
    }

    let wake_bodies = true;
    let destroy_proxy = true;
    reset_proxy(world, index, wake_bodies, destroy_proxy);

    world.locked = false;
}

pub fn shape_set_hull(world: &mut World, shape_id: ShapeId, hull: &HullData) {
    debug_assert!(is_valid_hull(hull));
    debug_assert!(hull.hash != 0);

    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.locked = true;

    let index = get_shape(world, shape_id);

    let data = world.hull_database.add(hull);

    if let ShapeGeometry::Hull(existing) = &world.shapes[index as usize].geometry {
        if Arc::ptr_eq(existing, &data) {
            world.locked = false;
            return;
        }
    }

    destroy_shape_allocation_for_shape_change(world, index);

    {
        let shape = &mut world.shapes[index as usize];
        shape.geometry = ShapeGeometry::Hull(data);
        shape.aabb_margin = compute_shape_margin(shape);
    }

    let wake_bodies = true;
    let destroy_proxy = true;
    reset_proxy(world, index, wake_bodies, destroy_proxy);

    world.locked = false;
}
