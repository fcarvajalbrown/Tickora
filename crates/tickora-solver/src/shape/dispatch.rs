use super::Shape;
use crate::aabb::farthest_point_on_aabb;
use crate::broad_phase::{BroadPhase, proxy_type};
use crate::constants::speculative_distance;
use crate::core::NULL_INDEX;
use crate::geometry::{
    MassData, ShapeExtent, compute_capsule_aabb, compute_capsule_mass, compute_sphere_aabb,
    compute_sphere_mass,
};
use crate::height_field::compute_height_field_aabb;
use crate::hull::{compute_hull_aabb, compute_hull_extent, compute_hull_mass};
use crate::math_functions::{
    Aabb, TRANSFORM_IDENTITY, Transform, VEC3_ZERO, Vec3, WorldTransform, aabb_center,
    aabb_inflate, abs, add, lerp, max, min_float, sub,
};
use crate::mesh::compute_mesh_aabb;
use crate::real::Real;
use crate::types::BodyType;
use crate::world::World;

use super::ShapeGeometry;

pub(crate) fn update_shape_aabbs(
    shape: &mut Shape,
    fat_aabb: &mut Aabb,
    transform: WorldTransform,
    proxy_type_: BodyType,
) {
    let speculative = speculative_distance();
    let aabb_margin = shape.aabb_margin;

    let aabb = compute_fat_shape_aabb(shape, transform, speculative);
    shape.aabb = aabb;

    let margin = if proxy_type_ == BodyType::Static {
        speculative
    } else {
        aabb_margin
    };
    *fat_aabb = aabb_inflate(aabb, margin);
}

pub fn create_shape_proxy(
    world: &mut World,
    shape_id: i32,
    type_: BodyType,
    transform: WorldTransform,
    force_pair_creation: bool,
) {
    let World {
        shapes,
        fat_aabbs,
        broad_phase,
        ..
    } = world;
    let shape = &mut shapes[shape_id as usize];
    debug_assert!(shape.proxy_key == NULL_INDEX);

    let fat_aabb = &mut fat_aabbs[shape.id as usize];
    update_shape_aabbs(shape, fat_aabb, transform, type_);

    shape.proxy_key = broad_phase.create_proxy(
        type_,
        *fat_aabb,
        shape.filter.category_bits,
        shape.id,
        force_pair_creation,
    );
    debug_assert!((proxy_type(shape.proxy_key) as usize) < crate::types::BODY_TYPE_COUNT);
}

pub fn destroy_shape_proxy(shape: &mut Shape, bp: &mut BroadPhase) {
    if shape.proxy_key != NULL_INDEX {
        bp.destroy_proxy(shape.proxy_key);
        shape.proxy_key = NULL_INDEX;
    }
}

pub fn compute_shape_aabb(shape: &Shape, transform: Transform) -> Aabb {
    match &shape.geometry {
        ShapeGeometry::Capsule(capsule) => compute_capsule_aabb(capsule, transform),
        ShapeGeometry::HeightField(hf) => compute_height_field_aabb(hf, transform),
        ShapeGeometry::Hull(hull) => compute_hull_aabb(hull, transform),
        ShapeGeometry::Mesh { data, scale } => compute_mesh_aabb(data, transform, *scale),
        ShapeGeometry::Sphere(sphere) => compute_sphere_aabb(sphere, transform),
    }
}

pub fn compute_fat_shape_aabb(shape: &Shape, transform: WorldTransform, extra: Real) -> Aabb {
    let r = Vec3 {
        x: extra,
        y: extra,
        z: extra,
    };

    let mut aabb = compute_shape_aabb(shape, transform);
    aabb.lower_bound = sub(aabb.lower_bound, r);
    aabb.upper_bound = add(aabb.upper_bound, r);
    aabb
}

pub fn get_shape_centroid(shape: &Shape) -> Vec3 {
    match &shape.geometry {
        ShapeGeometry::Capsule(capsule) => lerp(capsule.center1, capsule.center2, fix!(0.5)),
        ShapeGeometry::Sphere(sphere) => sphere.center,
        ShapeGeometry::Hull(hull) => hull.center,
        ShapeGeometry::Mesh { data, scale } => {
            let aabb = compute_mesh_aabb(data, TRANSFORM_IDENTITY, *scale);
            aabb_center(aabb)
        }
        ShapeGeometry::HeightField(hf) => {
            let aabb = compute_height_field_aabb(hf, TRANSFORM_IDENTITY);
            aabb_center(aabb)
        }
    }
}

pub fn compute_shape_mass(shape: &Shape) -> MassData {
    match &shape.geometry {
        ShapeGeometry::Capsule(capsule) => compute_capsule_mass(capsule, shape.density),
        ShapeGeometry::Hull(hull) => compute_hull_mass(hull, shape.density),
        ShapeGeometry::Sphere(sphere) => compute_sphere_mass(sphere, shape.density),
        _ => MassData::default(),
    }
}

pub fn make_shape_proxy(shape: &Shape) -> crate::distance::ShapeProxy {
    use crate::distance::make_proxy;
    use crate::hull::get_hull_points;

    match &shape.geometry {
        ShapeGeometry::Capsule(capsule) => {
            make_proxy(&[capsule.center1, capsule.center2], capsule.radius)
        }
        ShapeGeometry::Sphere(sphere) => make_proxy(&[sphere.center], sphere.radius),
        ShapeGeometry::Hull(hull) => make_proxy(get_hull_points(hull), fix!(0.0)),
        _ => {
            debug_assert!(false, "make_shape_proxy is for convex shapes only");
            make_proxy(&[VEC3_ZERO], fix!(0.0))
        }
    }
}

pub fn compute_shape_extent(shape: &Shape, local_center: Vec3) -> ShapeExtent {
    let mut extent = ShapeExtent::default();

    match &shape.geometry {
        ShapeGeometry::Capsule(capsule) => {
            let radius = capsule.radius;
            extent.min_extent = radius;
            let c1 = sub(capsule.center1, local_center);
            let c2 = sub(capsule.center2, local_center);
            let r = Vec3 {
                x: radius,
                y: radius,
                z: radius,
            };
            extent.max_extent = add(max(abs(c1), abs(c2)), r);
        }

        ShapeGeometry::Sphere(sphere) => {
            let radius = sphere.radius;
            extent.min_extent = radius;
            let h = abs(sub(sphere.center, local_center));
            let r = Vec3 {
                x: radius,
                y: radius,
                z: radius,
            };
            extent.max_extent = add(h, r);
        }

        ShapeGeometry::Hull(hull) => {
            extent = compute_hull_extent(hull, local_center);
        }

        ShapeGeometry::Mesh { data, scale } => {
            let aabb = compute_mesh_aabb(data, TRANSFORM_IDENTITY, *scale);
            let r1 = crate::math_functions::length(sub(aabb.lower_bound, local_center));
            let r2 = crate::math_functions::length(sub(aabb.upper_bound, local_center));
            extent.min_extent = min_float(r1, r2);
            let p = farthest_point_on_aabb(aabb, local_center);
            extent.max_extent = abs(sub(p, local_center));
        }

        ShapeGeometry::HeightField(_) => {}
    }

    extent
}
