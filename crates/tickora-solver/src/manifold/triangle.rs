use super::types::{
    ClipVertex, FEATURE_PAIR_SINGLE, FeatureOwner, LocalManifold, SeparatingAxis,
    SeparatingFeature, TriangleFeature, make_feature_pair,
};
use crate::constants::speculative_distance;
use crate::core::NULL_INDEX;
use crate::distance::{DistanceInput, SimplexCache, make_proxy, shape_distance};
use crate::geometry::{Capsule, Sphere};
use crate::math_functions::{
    Plane, TRANSFORM_IDENTITY, VEC3_ZERO, Vec3, abs_float, add, closest_point_on_triangle, cross,
    distance_squared, dot, length_squared, lerp, make_plane_from_normal_and_point,
    make_plane_from_points, min_float, mul_sub, mul_sv, neg, normalize, plane_separation, sub,
};
use crate::real::Real;

const TRIANGLE_FEATURES: [TriangleFeature; 8] = [
    TriangleFeature::None,
    TriangleFeature::Vertex1,
    TriangleFeature::Vertex2,
    TriangleFeature::Edge1,
    TriangleFeature::Vertex3,
    TriangleFeature::Edge3,
    TriangleFeature::Edge2,
    TriangleFeature::TriangleFace,
];

pub(crate) fn get_triangle_feature(cache: &SimplexCache) -> TriangleFeature {
    let count = cache.count as i32;
    debug_assert!((0 < count) && (count < 4));

    let mut mask = 0i32;
    for i in 0..count {
        debug_assert!((cache.index_a[i as usize] as i32) < 3);
        mask |= 1 << cache.index_a[i as usize];
    }

    TRIANGLE_FEATURES[mask as usize]
}

fn clip_segment_to_triangle_face(
    segment: &mut [ClipVertex; 2],
    points: &[Vec3; 3],
    plane: Plane,
) -> bool {
    let mut vertex1 = points[2];
    for i in 0..3 {
        let vertex2 = points[i];
        let tangent = normalize(sub(vertex2, vertex1));
        let binormal = cross(tangent, plane.normal);
        let clip_plane = make_plane_from_normal_and_point(binormal, vertex1);

        let mut vertex_count = 0;
        let p1 = segment[0];
        let p2 = segment[1];

        let distance1 = plane_separation(clip_plane, p1.position);
        let distance2 = plane_separation(clip_plane, p2.position);

        if distance1 <= fix!(0.0) {
            segment[vertex_count] = p1;
            vertex_count += 1;
        }
        if distance2 <= fix!(0.0) {
            segment[vertex_count] = p2;
            vertex_count += 1;
        }

        if (distance1 > fix!(0.0)) != (distance2 > fix!(0.0)) {
            let t = distance1 / (distance1 - distance2);
            segment[vertex_count].position = lerp(p1.position, p2.position, t);
            segment[vertex_count].pair = if distance1 > fix!(0.0) {
                p1.pair
            } else {
                p2.pair
            };
            vertex_count += 1;
        }

        if vertex_count != 2 {
            return false;
        }

        vertex1 = vertex2;
    }

    true
}

fn query_triangle_face_and_capsule(plane: Plane, capsule: &Capsule) -> SeparatingAxis {
    let separation1 = plane_separation(plane, capsule.center1);
    let separation2 = plane_separation(plane, capsule.center2);

    if separation1 < separation2 {
        SeparatingAxis {
            normal: plane.normal,
            separation: separation1,
            index_a: 0,
            index_b: 0,
            type_: SeparatingFeature::InvalidAxis,
        }
    } else {
        SeparatingAxis {
            normal: plane.normal,
            separation: separation2,
            index_a: 0,
            index_b: 1,
            type_: SeparatingFeature::InvalidAxis,
        }
    }
}

fn query_triangle_and_capsule_edges(
    vertices: &[Vec3; 3],
    plane: Plane,
    capsule: &Capsule,
) -> SeparatingAxis {
    let p1 = capsule.center1;
    let p2 = capsule.center2;
    let capsule_edge = sub(p2, p1);

    let mut max_normal = VEC3_ZERO;
    let mut max_separation = -Real::MAX;
    let mut max_index1 = NULL_INDEX;
    let mut max_index2 = NULL_INDEX;
    let squared_tolerance = fix!(0.005) * fix!(0.005);

    let mut edge_index = 2;
    let a = dot(capsule_edge, plane.normal);
    let mut v1 = vertices[2];
    for index in 0..3 {
        let v2 = vertices[index];
        let triangle_edge = sub(v2, v1);
        let side_normal = normalize(cross(triangle_edge, plane.normal));

        let b = dot(capsule_edge, side_normal);

        if a * a + b * b < squared_tolerance * length_squared(capsule_edge) {
            v1 = v2;
            edge_index = index as i32;
            continue;
        }

        let same_sign = (a > fix!(0.0) && b > fix!(0.0)) || (a < fix!(0.0) && b < fix!(0.0));
        let axis = if !same_sign {
            let t = b / (b - a);
            lerp(side_normal, plane.normal, t)
        } else {
            let t = b / (a + b);
            lerp(side_normal, neg(plane.normal), t)
        };

        debug_assert!(length_squared(axis) > Real::ZERO);
        let axis = normalize(axis);
        let separation = dot(axis, sub(p1, v1));

        if separation > max_separation {
            max_normal = axis;
            max_separation = separation;
            max_index1 = edge_index;
            max_index2 = 0;
        }

        v1 = v2;
        edge_index = index as i32;
    }

    SeparatingAxis {
        normal: max_normal,
        separation: max_separation,
        index_a: max_index1,
        index_b: max_index2,
        type_: SeparatingFeature::InvalidAxis,
    }
}

fn build_triangle_and_capsule_face_contact(
    manifold: &mut LocalManifold,
    triangle: &[Vec3; 3],
    plane: Plane,
    capsule: &Capsule,
) {
    debug_assert!(manifold.point_count == 0);

    let mut segment = [
        ClipVertex {
            position: capsule.center1,
            separation: fix!(0.0),
            pair: make_feature_pair(FeatureOwner::ShapeA, 0, FeatureOwner::ShapeA, 0),
        },
        ClipVertex {
            position: capsule.center2,
            separation: fix!(0.0),
            pair: make_feature_pair(FeatureOwner::ShapeA, 1, FeatureOwner::ShapeA, 1),
        },
    ];

    if !clip_segment_to_triangle_face(&mut segment, triangle, plane) {
        return;
    }

    let radius = capsule.radius;
    let distance1 = plane_separation(plane, segment[0].position);
    let distance2 = plane_separation(plane, segment[1].position);

    let speculative = speculative_distance();
    if distance1 > speculative + radius && distance2 > speculative + radius {
        return;
    }

    let point1 = mul_sub(
        segment[0].position,
        fix!(0.5) * (distance1 + capsule.radius),
        plane.normal,
    );
    let point2 = mul_sub(
        segment[1].position,
        fix!(0.5) * (distance2 + capsule.radius),
        plane.normal,
    );

    manifold.normal = plane.normal;
    manifold.feature = TriangleFeature::TriangleFace;
    manifold.point_count = 2;

    let pt = &mut manifold.points[0];
    pt.point = point1;
    pt.separation = distance1 - capsule.radius;
    pt.pair = segment[0].pair;

    let pt = &mut manifold.points[1];
    pt.point = point2;
    pt.separation = distance2 - capsule.radius;
    pt.pair = segment[1].pair;
}

fn build_triangle_and_capsule_edge_contact(
    manifold: &mut LocalManifold,
    triangle: &[Vec3; 3],
    plane: Plane,
    capsule: &Capsule,
    query: SeparatingAxis,
) {
    debug_assert!((0..3).contains(&query.index_a));

    let p1 = capsule.center1;
    let p2 = capsule.center2;
    let capsule_edge = sub(p2, p1);

    let vs = triangle;

    let v1 = vs[query.index_a as usize];
    let v2 = vs[((query.index_a + 1) % 3) as usize];
    let triangle_edge = sub(v2, v1);

    let side_normal = normalize(cross(triangle_edge, plane.normal));

    let a = dot(capsule_edge, plane.normal);
    let b = dot(capsule_edge, side_normal);

    let squared_tolerance = fix!(0.005) * fix!(0.005);
    if a * a + b * b < squared_tolerance * length_squared(capsule_edge) {
        return;
    }

    let normal = query.normal;
    let result = crate::math_functions::line_distance(v1, triangle_edge, p1, capsule_edge);

    if result.fraction1 < fix!(0.0)
        || fix!(1.0) < result.fraction1
        || result.fraction2 < fix!(0.0)
        || fix!(1.0) < result.fraction2
    {
        return;
    }

    let point = lerp(
        mul_sub(result.point1, capsule.radius, normal),
        result.point2,
        fix!(0.5),
    );

    let separation = dot(normal, sub(p1, v1));

    manifold.normal = normal;
    manifold.point_count = 1;

    let edges_features = [
        TriangleFeature::Edge1,
        TriangleFeature::Edge2,
        TriangleFeature::Edge3,
    ];
    manifold.feature = edges_features[query.index_a as usize];

    let pt = &mut manifold.points[0];
    pt.point = point;
    pt.separation = separation - capsule.radius;
    pt.pair = make_feature_pair(
        FeatureOwner::ShapeA,
        query.index_a,
        FeatureOwner::ShapeB,
        query.index_b,
    );
}

pub fn collide_triangle_and_sphere(
    manifold: &mut LocalManifold,
    capacity: i32,
    triangle_a: &[Vec3; 3],
    sphere_b: &Sphere,
) {
    manifold.point_count = 0;

    if capacity == 0 {
        return;
    }

    let center = sphere_b.center;
    let v1 = triangle_a[0];
    let v2 = triangle_a[1];
    let v3 = triangle_a[2];
    let plane = make_plane_from_points(v1, v2, v3);

    let offset = plane_separation(plane, center);
    if offset < fix!(0.0) {
        return;
    }

    let radius = sphere_b.radius;

    let closest = closest_point_on_triangle(v1, v2, v3, center);

    let squared_distance = distance_squared(closest.point, center);
    let speculative = speculative_distance();
    let max_distance = radius + speculative;
    if squared_distance > max_distance * max_distance {
        return;
    }

    let distance = squared_distance.sqrt();

    let normal = if distance > Real::ZERO {
        mul_sv(fix!(1.0) / distance, sub(center, closest.point))
    } else {
        normalize(cross(sub(v2, v1), sub(v3, v1)))
    };

    let contact_point = mul_sv(
        fix!(0.5),
        add(sub(center, mul_sv(radius, normal)), closest.point),
    );

    manifold.normal = normal;
    manifold.point_count = 1;
    manifold.feature = closest.feature;
    manifold.squared_distance = squared_distance;

    let mp = &mut manifold.points[0];
    mp.point = contact_point;
    mp.separation = distance - radius;
    mp.pair = FEATURE_PAIR_SINGLE;
}

pub fn collide_triangle_and_capsule(
    manifold: &mut LocalManifold,
    capacity: i32,
    triangle_a: &[Vec3; 3],
    capsule_b: &Capsule,
    cache: &mut SimplexCache,
) {
    manifold.point_count = 0;

    if capacity < 2 {
        return;
    }

    let v1 = triangle_a[0];
    let v2 = triangle_a[1];
    let v3 = triangle_a[2];
    let plane = make_plane_from_points(v1, v2, v3);
    let capsule_center = lerp(capsule_b.center1, capsule_b.center2, fix!(0.5));

    let offset = plane_separation(plane, capsule_center);
    if offset < fix!(0.0) {
        return;
    }

    let distance_input = DistanceInput {
        proxy_a: make_proxy(triangle_a, fix!(0.0)),
        proxy_b: make_proxy(&[capsule_b.center1, capsule_b.center2], fix!(0.0)),
        transform: TRANSFORM_IDENTITY,
        use_radii: false,
    };

    let distance_output = shape_distance(&distance_input, cache, None);

    let speculative_distance = speculative_distance();
    let radius = capsule_b.radius;
    if distance_output.distance > radius + speculative_distance {
        return;
    }

    if distance_output.distance > fix!(100.0) * Real::EPSILON {
        let delta = normalize(sub(distance_output.point_b, distance_output.point_a));

        const K_TOLERANCE: Real = fix!(0.2);
        let cos_angle = abs_float(dot(plane.normal, delta));
        if cos_angle > K_TOLERANCE {
            let mut segment = [
                ClipVertex {
                    position: capsule_b.center1,
                    separation: fix!(0.0),
                    pair: make_feature_pair(FeatureOwner::ShapeA, 0, FeatureOwner::ShapeA, 0),
                },
                ClipVertex {
                    position: capsule_b.center2,
                    separation: fix!(0.0),
                    pair: make_feature_pair(FeatureOwner::ShapeA, 1, FeatureOwner::ShapeA, 1),
                },
            ];

            if clip_segment_to_triangle_face(&mut segment, triangle_a, plane) {
                let distance1 = plane_separation(plane, segment[0].position);
                let distance2 = plane_separation(plane, segment[1].position);

                let normal = plane.normal;
                let point1 = mul_sub(
                    segment[0].position,
                    fix!(0.5) * (radius + distance1),
                    normal,
                );
                let point2 = mul_sub(
                    segment[1].position,
                    fix!(0.5) * (radius + distance2),
                    normal,
                );

                manifold.normal = normal;
                manifold.feature = TriangleFeature::TriangleFace;
                manifold.point_count = 2;

                let mp = &mut manifold.points[0];
                mp.point = point1;
                mp.separation = distance1 - radius;
                mp.pair = segment[0].pair;

                let mp = &mut manifold.points[1];
                mp.point = point2;
                mp.separation = distance2 - radius;
                mp.pair = segment[1].pair;

                return;
            }
        }

        let point = mul_sv(
            fix!(0.5),
            add(
                sub(distance_output.point_a, mul_sv(radius, delta)),
                distance_output.point_b,
            ),
        );

        manifold.normal = delta;
        manifold.point_count = 1;
        manifold.feature = get_triangle_feature(cache);

        let mp = &mut manifold.points[0];
        mp.point = point;
        mp.separation = distance_output.distance - radius;
        mp.pair = FEATURE_PAIR_SINGLE;

        return;
    }

    let face_query = query_triangle_face_and_capsule(plane, capsule_b);
    if face_query.separation > radius {
        return;
    }

    let edge_query = query_triangle_and_capsule_edges(triangle_a, plane, capsule_b);
    if edge_query.separation > radius {
        return;
    }

    let mut face_separation = face_query.separation - radius;
    build_triangle_and_capsule_face_contact(manifold, triangle_a, plane, capsule_b);
    debug_assert!(manifold.point_count == 0 || manifold.point_count == 2);
    if manifold.point_count == 2 {
        face_separation = min_float(manifold.points[0].separation, manifold.points[1].separation);
    }

    if edge_query.index_a == NULL_INDEX {
        return;
    }

    let linear_slop = crate::constants::linear_slop();
    let edge_separation = edge_query.separation - radius;
    if manifold.point_count == 0 || edge_separation > face_separation + linear_slop {
        build_triangle_and_capsule_edge_contact(manifold, triangle_a, plane, capsule_b, edge_query);
    }
}
