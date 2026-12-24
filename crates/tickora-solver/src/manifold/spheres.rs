use super::types::{FEATURE_PAIR_SINGLE, LocalManifold};
use crate::constants::speculative_distance;
use crate::distance::{DistanceInput, SimplexCache, make_proxy, shape_distance};
use crate::geometry::{Capsule, Sphere};
use crate::hull::{HullData, get_hull_planes, get_hull_points};
use crate::math_functions::{
    Plane, TRANSFORM_IDENTITY, Transform, Vec3, add, dot, dot_raw, length, lerp, mul_add, mul_sub,
    mul_sv, normalize, plane_separation, point_to_segment_distance, sub, transform_point,
};
use crate::real::Real;

fn is_longer_than(offset: Vec3, distance: Real) -> bool {
    let distance = distance.raw() as i128;
    dot_raw(offset, offset) > distance * distance
}

fn most_separating_face(planes: &[Plane], center: Vec3) -> (usize, Real) {
    let mut best_index = 0;
    let mut best_distance = -Real::MAX;
    for (index, &plane) in planes.iter().enumerate() {
        let distance = plane_separation(plane, center);
        if distance > best_distance {
            best_index = index;
            best_distance = distance;
        }
    }
    (best_index, best_distance)
}

pub fn collide_spheres(
    manifold: &mut LocalManifold,
    capacity: i32,
    sphere_a: &Sphere,
    sphere_b: &Sphere,
    transform_b_to_a: Transform,
) {
    if capacity == 0 {
        return;
    }

    let center1 = sphere_a.center;
    let center2 = transform_point(transform_b_to_a, sphere_b.center);

    let total_radius = sphere_a.radius + sphere_b.radius;
    let max_distance = total_radius + speculative_distance();
    let offset = sub(center2, center1);
    if is_longer_than(offset, max_distance) {
        return;
    }

    let mut normal = Vec3 {
        x: fix!(0.0),
        y: fix!(1.0),
        z: fix!(0.0),
    };
    let distance = length(offset);
    if distance > Real::ZERO {
        normal = mul_sv(fix!(1.0) / distance, offset);
    }

    let point = mul_sv(
        fix!(0.5),
        mul_sub(
            add(mul_add(center1, sphere_a.radius, normal), center2),
            sphere_b.radius,
            normal,
        ),
    );

    manifold.normal = normal;
    manifold.point_count = 1;

    let pt = &mut manifold.points[0];
    pt.point = point;
    pt.separation = distance - total_radius;
    pt.pair = FEATURE_PAIR_SINGLE;
}

pub fn collide_capsule_and_sphere(
    manifold: &mut LocalManifold,
    capacity: i32,
    capsule_a: &Capsule,
    sphere_b: &Sphere,
    transform_b_to_a: Transform,
) {
    manifold.point_count = 0;

    if capacity < 1 {
        return;
    }

    let center = transform_point(transform_b_to_a, sphere_b.center);
    let center1 = capsule_a.center1;
    let center2 = capsule_a.center2;

    let total_radius = sphere_b.radius + capsule_a.radius;
    let max_distance = total_radius + speculative_distance();

    let closest_point = point_to_segment_distance(center1, center2, center);
    let offset = sub(center, closest_point);
    if is_longer_than(offset, max_distance) {
        return;
    }

    let mut normal = Vec3 {
        x: fix!(0.0),
        y: fix!(1.0),
        z: fix!(0.0),
    };
    let distance = length(offset);
    if distance > Real::ZERO {
        normal = mul_sv(fix!(1.0) / distance, offset);
    }

    let point = mul_sv(
        fix!(0.5),
        mul_add(
            add(mul_sub(center, sphere_b.radius, normal), closest_point),
            capsule_a.radius,
            normal,
        ),
    );

    manifold.normal = normal;
    manifold.point_count = 1;

    let pt = &mut manifold.points[0];
    pt.point = point;
    pt.separation = distance - total_radius;
    pt.pair = FEATURE_PAIR_SINGLE;
}

pub fn collide_hull_and_sphere(
    manifold: &mut LocalManifold,
    capacity: i32,
    hull_a: &HullData,
    sphere_b: &Sphere,
    transform_b_to_a: Transform,
    cache: &mut SimplexCache,
) {
    manifold.point_count = 0;

    if capacity == 0 {
        return;
    }

    let center = transform_point(transform_b_to_a, sphere_b.center);

    let speculative = speculative_distance();

    let distance_input = DistanceInput {
        proxy_a: make_proxy(get_hull_points(hull_a), fix!(0.0)),
        proxy_b: make_proxy(&[center], fix!(0.0)),
        transform: TRANSFORM_IDENTITY,
        use_radii: false,
    };

    let radius_a = fix!(0.0);
    let radius_b = sphere_b.radius;
    let radius = radius_a + radius_b;

    let distance_output = shape_distance(&distance_input, cache, None);

    if distance_output.distance > radius + speculative {
        *cache = SimplexCache::default();
        return;
    }

    let planes = get_hull_planes(hull_a);
    let (best_index, best_distance) = most_separating_face(planes, center);
    let face_normal = planes[best_index].normal;

    let is_shallow = distance_output.distance > fix!(100.0) * Real::EPSILON;
    let mut normal = if is_shallow {
        normalize(sub(distance_output.point_b, distance_output.point_a))
    } else {
        face_normal
    };
    let mut c_a = mul_add(
        center,
        radius_a - dot(sub(center, distance_output.point_a), normal),
        normal,
    );
    let mut separation = if is_shallow {
        distance_output.distance - radius
    } else {
        best_distance - radius
    };

    if is_shallow {
        let projected = mul_sub(center, best_distance, face_normal);
        let is_on_face = planes.iter().enumerate().all(|(index, &plane)| {
            index == best_index || plane_separation(plane, projected) <= fix!(2.0) * Real::EPSILON
        });
        if is_on_face {
            normal = face_normal;
            c_a = projected;
            separation = best_distance - radius;
        }
    }

    let c_b = mul_sub(center, radius_b, normal);

    manifold.normal = normal;
    manifold.point_count = 1;

    let pt = &mut manifold.points[0];
    pt.point = lerp(c_a, c_b, fix!(0.5));
    pt.separation = separation;
    pt.pair = FEATURE_PAIR_SINGLE;
}
