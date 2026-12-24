use super::{Shape, ShapeGeometry};
use crate::constants::MAX_SHAPE_CAST_POINTS;
use crate::distance::{CastOutput, ShapeProxy};
use crate::geometry::{
    Capsule, PlaneResult, RayCastInput, ShapeCastInput, collide_mover_and_capsule,
    collide_mover_and_sphere, overlap_capsule, overlap_sphere, ray_cast_capsule, ray_cast_sphere,
    shape_cast_capsule, shape_cast_sphere,
};
use crate::height_field::{
    collide_mover_and_height_field, overlap_height_field, ray_cast_height_field,
    shape_cast_height_field,
};
use crate::hull::{
    collide_mover_and_hull, compute_hull_projected_area, overlap_hull, ray_cast_hull,
    shape_cast_hull,
};
use crate::math_functions::{
    PI, Transform, Vec3, clamp_int, cross, inv_rotate_vector, inv_transform_point, length, min_int,
    rotate_vector, sub, transform_point,
};
use crate::mesh::{Mesh, collide_mover_and_mesh, overlap_mesh, ray_cast_mesh, shape_cast_mesh};
use crate::real::Real;

pub fn get_shape_projected_area(shape: &Shape, plane_normal: Vec3) -> Real {
    match &shape.geometry {
        ShapeGeometry::Capsule(capsule) => {
            let radius = capsule.radius;
            let axis = sub(capsule.center2, capsule.center1);
            let projected_length = length(cross(axis, plane_normal));
            let cylinder_area = fix!(2.0) * radius * projected_length;
            let sphere_area = PI * radius * radius;
            sphere_area + cylinder_area
        }
        ShapeGeometry::Hull(hull) => compute_hull_projected_area(hull, plane_normal),
        ShapeGeometry::Sphere(sphere) => PI * sphere.radius * sphere.radius,
        _ => fix!(0.0),
    }
}

pub fn ray_cast_shape(shape: &Shape, transform: Transform, input: &RayCastInput) -> CastOutput {
    let local_input = RayCastInput {
        origin: inv_transform_point(transform, input.origin),
        translation: inv_rotate_vector(transform.q, input.translation),
        max_fraction: input.max_fraction,
    };

    let mut output = match &shape.geometry {
        ShapeGeometry::Capsule(capsule) => ray_cast_capsule(capsule, &local_input),
        ShapeGeometry::Sphere(sphere) => ray_cast_sphere(sphere, &local_input),
        ShapeGeometry::Hull(hull) => ray_cast_hull(hull, &local_input),
        ShapeGeometry::Mesh { data, scale } => {
            let mesh = Mesh::new(data, *scale);
            ray_cast_mesh(&mesh, &local_input)
        }
        ShapeGeometry::HeightField(height_field) => {
            ray_cast_height_field(height_field, &local_input)
        }
    };

    output.point = transform_point(transform, output.point);
    output.normal = rotate_vector(transform.q, output.normal);
    output
}

pub fn shape_cast_shape(shape: &Shape, transform: Transform, input: &ShapeCastInput) -> CastOutput {
    let mut local_points = [Vec3::default(); MAX_SHAPE_CAST_POINTS];
    let count = min_int(input.proxy.count, MAX_SHAPE_CAST_POINTS as i32);
    for i in 0..count {
        local_points[i as usize] = inv_transform_point(transform, input.proxy.points[i as usize]);
    }

    let mut local_input = *input;
    local_input.proxy.count = count;
    local_input.proxy.points = local_points;
    local_input.translation = inv_rotate_vector(transform.q, input.translation);

    let mut output = match &shape.geometry {
        ShapeGeometry::Capsule(capsule) => shape_cast_capsule(capsule, &local_input),
        ShapeGeometry::HeightField(height_field) => {
            shape_cast_height_field(height_field, &local_input)
        }
        ShapeGeometry::Hull(hull) => shape_cast_hull(hull, &local_input),
        ShapeGeometry::Mesh { data, scale } => {
            let mesh = Mesh::new(data, *scale);
            shape_cast_mesh(&mesh, &local_input)
        }
        ShapeGeometry::Sphere(sphere) => shape_cast_sphere(sphere, &local_input),
    };

    output.point = transform_point(transform, output.point);
    output.normal = rotate_vector(transform.q, output.normal);
    output
}

pub fn overlap_shape(shape: &Shape, transform: Transform, proxy: &ShapeProxy) -> bool {
    match &shape.geometry {
        ShapeGeometry::Capsule(capsule) => overlap_capsule(capsule, transform, proxy),
        ShapeGeometry::HeightField(height_field) => {
            overlap_height_field(height_field, transform, proxy)
        }
        ShapeGeometry::Hull(hull) => overlap_hull(hull, transform, proxy),
        ShapeGeometry::Mesh { data, scale } => {
            let mesh = Mesh::new(data, *scale);
            overlap_mesh(&mesh, transform, proxy)
        }
        ShapeGeometry::Sphere(sphere) => overlap_sphere(sphere, transform, proxy),
    }
}

pub fn collide_mover(
    planes: &mut [PlaneResult],
    shape: &Shape,
    transform: Transform,
    mover: &Capsule,
) -> i32 {
    let plane_capacity = planes.len() as i32;
    if plane_capacity == 0 {
        return 0;
    }

    let local_mover = Capsule {
        center1: inv_transform_point(transform, mover.center1),
        center2: inv_transform_point(transform, mover.center2),
        radius: mover.radius,
    };

    let plane_count = match &shape.geometry {
        ShapeGeometry::Capsule(capsule) => {
            collide_mover_and_capsule(&mut planes[0], capsule, &local_mover)
        }
        ShapeGeometry::Sphere(sphere) => {
            collide_mover_and_sphere(&mut planes[0], sphere, &local_mover)
        }
        ShapeGeometry::Hull(hull) => collide_mover_and_hull(&mut planes[0], hull, &local_mover),
        ShapeGeometry::Mesh { data, scale } => {
            let mesh = Mesh::new(data, *scale);
            collide_mover_and_mesh(planes, &mesh, &local_mover)
        }
        ShapeGeometry::HeightField(height_field) => {
            collide_mover_and_height_field(planes, height_field, &local_mover)
        }
    };

    for i in 0..plane_count {
        planes[i as usize].plane.normal =
            rotate_vector(transform.q, planes[i as usize].plane.normal);
        planes[i as usize].point = transform_point(transform, planes[i as usize].point);
        planes[i as usize].material_index = clamp_int(
            planes[i as usize].material_index,
            0,
            shape.material_count() - 1,
        );
    }

    plane_count
}
