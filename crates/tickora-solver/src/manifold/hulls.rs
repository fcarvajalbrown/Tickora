use super::clip::{build_polygon, clip_polygon, find_incident_face, flip_pair};
use super::sat::reduce_manifold_points;
use super::separating_axis::{
    EdgePairSide, edge_pair_axis, edge_pair_side, query_edge_directions, query_face_directions,
    query_face_directions_of_b,
};
use super::types::{
    ClipVertex, FeatureOwner, LocalManifold, LocalManifoldPoint, MAX_CLIP_POINTS, SatCache,
    SeparatingAxis, SeparatingFeature, make_feature_pair,
};
use crate::constants::{linear_slop, speculative_distance};
use crate::core::NULL_INDEX;
use crate::hull::{
    HullData, find_hull_support_vertex, get_hull_edges, get_hull_faces, get_hull_planes,
    get_hull_points,
};
use crate::math_functions::{
    Transform, abs_float, add, cross, dot, inv_rotate_vector, inv_transform_point,
    invert_transform, is_within_segments, line_distance, make_matrix_from_quat,
    make_plane_from_normal_and_point, min_float, min_int, mul_mv, mul_sub, mul_sv, neg, normalize,
    plane_separation, rotate_vector, sub, transform_point,
};
use crate::real::Real;

fn build_face_a_contact(
    manifold: &mut LocalManifold,
    capacity: i32,
    hull_a: &HullData,
    hull_b: &HullData,
    transform_b_to_a: Transform,
    query: SeparatingAxis,
    cache: &mut SatCache,
) -> bool {
    debug_assert!(capacity > 0);
    debug_assert!(query.type_ == SeparatingFeature::FaceAxisA);
    debug_assert!(0 <= query.index_a && query.index_a < hull_a.face_count);
    debug_assert!(0 <= query.index_b && query.index_b < hull_b.vertex_count);

    let faces_a = get_hull_faces(hull_a);
    let edges_a = get_hull_edges(hull_a);
    let planes_a = get_hull_planes(hull_a);
    let points_a = get_hull_points(hull_a);

    let ref_face = query.index_a;
    let ref_plane = planes_a[ref_face as usize];

    let ref_normal_in_b = inv_rotate_vector(transform_b_to_a.q, ref_plane.normal);
    let inc_face = find_incident_face(hull_b, ref_normal_in_b, query.index_b);

    let mut buffer1 = [ClipVertex::default(); MAX_CLIP_POINTS];
    let mut buffer2 = [ClipVertex::default(); MAX_CLIP_POINTS];
    let mut point_count =
        build_polygon(&mut buffer1, transform_b_to_a, hull_b, inc_face, ref_plane);

    let mut input_is_buffer1 = true;

    let face = &faces_a[ref_face as usize];
    let mut edge_index = face.edge as i32;

    loop {
        let edge = &edges_a[edge_index as usize];
        let next_edge_index = edge.next as i32;
        let next = &edges_a[next_edge_index as usize];
        let vertex1 = points_a[edge.origin as usize];
        let vertex2 = points_a[next.origin as usize];
        let tangent = normalize(sub(vertex2, vertex1));
        let binormal = cross(tangent, ref_plane.normal);
        let clip_plane = make_plane_from_normal_and_point(binormal, vertex1);

        point_count = if input_is_buffer1 {
            clip_polygon(
                &mut buffer2,
                &buffer1,
                point_count,
                clip_plane,
                edge_index,
                ref_plane,
            )
        } else {
            clip_polygon(
                &mut buffer1,
                &buffer2,
                point_count,
                clip_plane,
                edge_index,
                ref_plane,
            )
        };
        debug_assert!(point_count <= MAX_CLIP_POINTS as i32);

        input_is_buffer1 = !input_is_buffer1;

        if point_count < 3 {
            *cache = SatCache::default();
            return false;
        }

        edge_index = next_edge_index;
        if edge_index == face.edge as i32 {
            break;
        }
    }

    point_count = min_int(point_count, MAX_CLIP_POINTS as i32);

    let input = if input_is_buffer1 {
        &buffer1[..]
    } else {
        &buffer2[..]
    };

    let mut points = [LocalManifoldPoint::default(); MAX_CLIP_POINTS];
    let mut min_separation = Real::MAX;

    manifold.normal = ref_plane.normal;

    for i in 0..point_count {
        let clip_point = &input[i as usize];
        let pt = &mut points[i as usize];
        *pt = LocalManifoldPoint::default();

        let point = mul_sub(
            clip_point.position,
            fix!(0.5) * clip_point.separation,
            ref_plane.normal,
        );

        pt.point = point;
        pt.separation = clip_point.separation;
        pt.pair = clip_point.pair;

        min_separation = min_float(min_separation, clip_point.separation);
    }

    if min_separation >= speculative_distance() {
        *cache = SatCache::default();
        return false;
    }

    reduce_manifold_points(manifold, capacity, &mut points, point_count);

    cache.separation = min_separation;
    cache.type_ = SeparatingFeature::FaceAxisA as u8;
    cache.index_a = query.index_a as u8;
    cache.index_b = query.index_b as u8;

    true
}

fn build_face_b_contact(
    manifold: &mut LocalManifold,
    capacity: i32,
    hull_a: &HullData,
    hull_b: &HullData,
    transform_b_to_a: Transform,
    query: SeparatingAxis,
    cache: &mut SatCache,
) -> bool {
    debug_assert!(query.type_ == SeparatingFeature::FaceAxisB);

    let transform_a_to_b = invert_transform(transform_b_to_a);
    let flipped_query = SeparatingAxis {
        normal: neg(query.normal),
        separation: query.separation,
        index_a: query.index_b,
        index_b: query.index_a,
        type_: SeparatingFeature::FaceAxisA,
    };

    let touching = build_face_a_contact(
        manifold,
        capacity,
        hull_b,
        hull_a,
        transform_a_to_b,
        flipped_query,
        cache,
    );
    if !touching {
        *cache = SatCache::default();
        return false;
    }

    let matrix = make_matrix_from_quat(transform_b_to_a.q);

    manifold.normal = neg(mul_mv(matrix, manifold.normal));

    for i in 0..manifold.point_count {
        let pt = &mut manifold.points[i as usize];
        pt.point = add(mul_mv(matrix, pt.point), transform_b_to_a.p);
        pt.pair = flip_pair(pt.pair);
    }

    cache.type_ = SeparatingFeature::FaceAxisB as u8;
    cache.index_a = query.index_a as u8;
    cache.index_b = query.index_b as u8;

    true
}

fn build_edge_contact(
    manifold: &mut LocalManifold,
    hull_a: &HullData,
    hull_b: &HullData,
    transform_b_to_a: Transform,
    query: SeparatingAxis,
    cache: &mut SatCache,
) -> bool {
    debug_assert!(query.type_ == SeparatingFeature::EdgePairAxis);
    debug_assert!(0 <= query.index_a && query.index_a < hull_a.edge_count);
    debug_assert!(0 <= query.index_b && query.index_b < hull_b.edge_count);

    let edges_a = get_hull_edges(hull_a);
    let points_a = get_hull_points(hull_a);
    let edges_b = get_hull_edges(hull_b);
    let points_b = get_hull_points(hull_b);

    let edge_a = &edges_a[query.index_a as usize];
    let twin_a = &edges_a[edge_a.twin as usize];
    let p_a = points_a[edge_a.origin as usize];
    let q_a = points_a[twin_a.origin as usize];
    let e_a = sub(q_a, p_a);

    let edge_b = &edges_b[query.index_b as usize];
    let twin_b = &edges_b[edge_b.twin as usize];
    let p_b = transform_point(transform_b_to_a, points_b[edge_b.origin as usize]);
    let q_b = transform_point(transform_b_to_a, points_b[twin_b.origin as usize]);
    let e_b = sub(q_b, p_b);

    let normal = query.normal;
    let result = line_distance(p_a, e_a, p_b, e_b);

    if !is_within_segments(&result) {
        *cache = SatCache::default();
        return false;
    }

    let separation = dot(normal, sub(result.point2, result.point1));
    let point = mul_sv(fix!(0.5), add(result.point1, result.point2));

    manifold.normal = normal;
    manifold.point_count = 1;

    let pt = &mut manifold.points[0];
    pt.point = point;
    pt.separation = separation;
    pt.pair = make_feature_pair(
        FeatureOwner::ShapeA,
        query.index_a,
        FeatureOwner::ShapeB,
        query.index_b,
    );

    cache.separation = separation;
    cache.type_ = SeparatingFeature::EdgePairAxis as u8;
    cache.index_a = query.index_a as u8;
    cache.index_b = query.index_b as u8;

    true
}

fn cache_of(query: &SeparatingAxis) -> SatCache {
    SatCache {
        separation: query.separation,
        type_: query.type_ as u8,
        index_a: query.index_a as u8,
        index_b: query.index_b as u8,
        ..SatCache::default()
    }
}

pub fn collide_hulls(
    manifold: &mut LocalManifold,
    capacity: i32,
    hull_a: &HullData,
    hull_b: &HullData,
    transform_b_to_a: Transform,
    cache: &mut SatCache,
) {
    manifold.point_count = 0;

    if capacity < 4 {
        return;
    }

    let speculative = speculative_distance();
    let slop = linear_slop();
    let edges_a = get_hull_edges(hull_a);
    let planes_a = get_hull_planes(hull_a);
    let points_a = get_hull_points(hull_a);
    let edges_b = get_hull_edges(hull_b);
    let planes_b = get_hull_planes(hull_b);
    let points_b = get_hull_points(hull_b);

    match cache.type_ {
        t if t == SeparatingFeature::InvalidAxis as u8 => *cache = SatCache::default(),
        t if t == SeparatingFeature::FaceAxisA as u8 => {
            debug_assert!((cache.index_a as i32) < hull_a.face_count);

            let plane = planes_a[cache.index_a as usize];
            let search_direction_in_b = neg(inv_rotate_vector(transform_b_to_a.q, plane.normal));
            let vertex_index = find_hull_support_vertex(hull_b, search_direction_in_b);
            let support = transform_point(transform_b_to_a, points_b[vertex_index as usize]);
            let separation = plane_separation(plane, support);

            if separation >= speculative {
                return;
            }

            let face_query = SeparatingAxis {
                normal: plane.normal,
                separation: fix!(0.0),
                index_a: cache.index_a as i32,
                index_b: vertex_index,
                type_: SeparatingFeature::FaceAxisA,
            };

            let mut local_cache = SatCache::default();
            let touching = build_face_a_contact(
                manifold,
                capacity,
                hull_a,
                hull_b,
                transform_b_to_a,
                face_query,
                &mut local_cache,
            );
            if touching && abs_float(cache.separation - local_cache.separation) < slop {
                return;
            }
        }
        t if t == SeparatingFeature::FaceAxisB as u8 => {
            debug_assert!((cache.index_b as i32) < hull_b.face_count);

            let plane = planes_b[cache.index_b as usize];
            let search_direction_in_a = neg(rotate_vector(transform_b_to_a.q, plane.normal));
            let vertex_index = find_hull_support_vertex(hull_a, search_direction_in_a);
            let support = inv_transform_point(transform_b_to_a, points_a[vertex_index as usize]);
            let separation = plane_separation(plane, support);

            if separation >= speculative {
                return;
            }

            let face_query = SeparatingAxis {
                normal: neg(plane.normal),
                separation: fix!(0.0),
                index_a: vertex_index,
                index_b: cache.index_b as i32,
                type_: SeparatingFeature::FaceAxisB,
            };

            let mut local_cache = SatCache::default();
            let touching = build_face_b_contact(
                manifold,
                capacity,
                hull_a,
                hull_b,
                transform_b_to_a,
                face_query,
                &mut local_cache,
            );
            if touching && abs_float(cache.separation - local_cache.separation) < slop {
                return;
            }
        }
        t if t == SeparatingFeature::EdgePairAxis as u8 => {
            let side_a = edge_pair_side(edges_a, points_a, planes_a, cache.index_a as i32);
            let local_b = edge_pair_side(edges_b, points_b, planes_b, cache.index_b as i32);
            let tail = transform_point(transform_b_to_a, local_b.tail);
            let head = transform_point(transform_b_to_a, local_b.head);
            let side_b = EdgePairSide {
                tail,
                head,
                edge: sub(head, tail),
                normal1: rotate_vector(transform_b_to_a.q, local_b.normal1),
                normal2: rotate_vector(transform_b_to_a.q, local_b.normal2),
            };

            if let Some((axis, separation)) = edge_pair_axis(&side_a, &side_b) {
                if separation > speculative {
                    return;
                }

                let edge_query = SeparatingAxis {
                    normal: neg(axis),
                    separation: fix!(0.0),
                    index_a: cache.index_a as i32,
                    index_b: cache.index_b as i32,
                    type_: SeparatingFeature::EdgePairAxis,
                };

                let mut local_cache = SatCache::default();
                let touching = build_edge_contact(
                    manifold,
                    hull_a,
                    hull_b,
                    transform_b_to_a,
                    edge_query,
                    &mut local_cache,
                );
                if touching && abs_float(cache.separation - local_cache.separation) < slop {
                    return;
                }
            }
        }
        t if t == SeparatingFeature::ManualFaceAxisA as u8 => {
            let face_query = query_face_directions(hull_a, hull_b, transform_b_to_a);
            build_face_a_contact(
                manifold,
                capacity,
                hull_a,
                hull_b,
                transform_b_to_a,
                face_query,
                cache,
            );
            return;
        }
        t if t == SeparatingFeature::ManualFaceAxisB as u8 => {
            let face_query = query_face_directions_of_b(hull_a, hull_b, transform_b_to_a);
            build_face_b_contact(
                manifold,
                capacity,
                hull_a,
                hull_b,
                transform_b_to_a,
                face_query,
                cache,
            );
            return;
        }
        t if t == SeparatingFeature::ManualEdgePairAxis as u8 => {
            let edge_query = query_edge_directions(hull_a, hull_b, transform_b_to_a);

            if edge_query.index_a != NULL_INDEX {
                build_edge_contact(
                    manifold,
                    hull_a,
                    hull_b,
                    transform_b_to_a,
                    edge_query,
                    cache,
                );
            }
            return;
        }
        _ => {
            debug_assert!(false, "unexpected SAT cache type");
        }
    }

    manifold.point_count = 0;
    *cache = SatCache::default();

    let face_query_a = query_face_directions(hull_a, hull_b, transform_b_to_a);
    if face_query_a.separation > speculative {
        *cache = cache_of(&face_query_a);
        return;
    }

    let face_query_b = query_face_directions_of_b(hull_a, hull_b, transform_b_to_a);
    if face_query_b.separation > speculative {
        *cache = cache_of(&face_query_b);
        return;
    }

    let edge_query = query_edge_directions(hull_a, hull_b, transform_b_to_a);
    if edge_query.separation > speculative {
        *cache = cache_of(&edge_query);
        return;
    }

    if face_query_a.separation > face_query_b.separation {
        build_face_a_contact(
            manifold,
            capacity,
            hull_a,
            hull_b,
            transform_b_to_a,
            face_query_a,
            cache,
        );
    } else {
        build_face_b_contact(
            manifold,
            capacity,
            hull_a,
            hull_b,
            transform_b_to_a,
            face_query_b,
            cache,
        );
    }

    if edge_query.index_a == NULL_INDEX {
        return;
    }

    let clip_separation = cache.separation;
    if manifold.point_count == 0 || edge_query.separation > clip_separation + slop {
        let mut edge_manifold = LocalManifold::default();
        let mut edge_cache = SatCache::default();
        build_edge_contact(
            &mut edge_manifold,
            hull_a,
            hull_b,
            transform_b_to_a,
            edge_query,
            &mut edge_cache,
        );

        if edge_manifold.point_count == 1 {
            *manifold = edge_manifold;
            *cache = edge_cache;
        }
    }
}
