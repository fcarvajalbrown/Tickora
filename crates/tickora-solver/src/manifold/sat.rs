use super::types::{
    LocalManifold, LocalManifoldPoint, MAX_CLIP_POINTS, SeparatingAxis, SeparatingFeature,
};
use crate::constants::{MAX_MANIFOLD_POINTS, speculative_distance};
use crate::core::NULL_INDEX;
use crate::distance::get_point_support;
use crate::geometry::Capsule;
use crate::hull::{
    HullData, Point2D, get_hull_edges, get_hull_planes, get_hull_points, hull_2d, simplify_hull_2d,
};
use crate::math_functions::{
    Transform, VEC3_ZERO, Vec2, abs_float, arbitrary_perp, cross, dot, length_squared, lerp,
    max_float, min_int, mul_sub, neg, normalize, perp, plane_separation, sub, transform_point,
};
use crate::real::Real;

pub(crate) fn query_face_direction_hull_and_capsule(
    hull: &HullData,
    capsule: &Capsule,
    capsule_transform: Transform,
) -> SeparatingAxis {
    let mut max_face_index = -1;
    let mut max_vertex_index = -1;
    let mut max_face_separation = -Real::MAX;
    let planes = get_hull_planes(hull);

    let capsule_points = [
        transform_point(capsule_transform, capsule.center1),
        transform_point(capsule_transform, capsule.center2),
    ];

    for face_index in 0..hull.face_count {
        let plane = planes[face_index as usize];
        let vertex_index = get_point_support(&capsule_points, neg(plane.normal));
        let support = capsule_points[vertex_index as usize];
        let separation = plane_separation(plane, support);
        if separation > max_face_separation {
            max_vertex_index = vertex_index;
            max_face_index = face_index;
            max_face_separation = separation;
        }
    }

    SeparatingAxis {
        normal: planes[max_face_index as usize].normal,
        separation: max_face_separation,
        index_a: max_face_index as u8 as i32,
        index_b: max_vertex_index as u8 as i32,
        type_: SeparatingFeature::InvalidAxis,
    }
}

pub(crate) fn query_edge_direction_hull_and_capsule(
    hull: &HullData,
    capsule: &Capsule,
    capsule_transform: Transform,
) -> SeparatingAxis {
    let mut max_normal = VEC3_ZERO;
    let mut max_separation = -Real::MAX;
    let mut max_index_a = NULL_INDEX;
    let mut max_index_b = NULL_INDEX;

    let p_a = transform_point(capsule_transform, capsule.center1);
    let q_a = transform_point(capsule_transform, capsule.center2);
    let e_a = sub(q_a, p_a);

    let edges = get_hull_edges(hull);
    let points = get_hull_points(hull);
    let planes = get_hull_planes(hull);
    let squared_tolerance = fix!(0.005) * fix!(0.005);

    let mut index = 0;
    while index < hull.edge_count {
        let edge = &edges[index as usize];
        let twin = &edges[(index + 1) as usize];
        debug_assert!(edge.twin as i32 == index + 1 && twin.twin as i32 == index);

        let q_b = points[twin.origin as usize];
        let u_b = planes[edge.face as usize].normal;
        let v_b = planes[twin.face as usize].normal;

        let cba = dot(u_b, e_a);
        let dba = dot(v_b, e_a);

        if cba * dba < fix!(0.0) {
            if max_float(cba * cba, dba * dba) < squared_tolerance * length_squared(e_a) {
                index += 2;
                continue;
            }

            let t = cba / (cba - dba);
            let mut axis = lerp(u_b, v_b, t);
            debug_assert!(length_squared(axis) > Real::ZERO);
            axis = normalize(axis);
            let separation = dot(axis, sub(q_a, q_b));

            if separation > max_separation {
                max_normal = axis;
                max_separation = separation;
                max_index_a = 0;
                max_index_b = index;
            }
        }

        index += 2;
    }

    SeparatingAxis {
        normal: max_normal,
        separation: max_separation,
        index_a: max_index_a,
        index_b: max_index_b,
        type_: SeparatingFeature::InvalidAxis,
    }
}

const _: () = assert!(MAX_MANIFOLD_POINTS >= 4, "must be 4 or more");

pub(crate) fn reduce_manifold_points(
    manifold: &mut LocalManifold,
    capacity: i32,
    points: &mut [LocalManifoldPoint],
    count: i32,
) {
    if MAX_MANIFOLD_POINTS == 4 {
        reduce_manifold_points_4(manifold, capacity, points, count);
    } else {
        reduce_manifold_points_hull(manifold, capacity, points, count);
    }
}

fn reduce_manifold_points_hull(
    manifold: &mut LocalManifold,
    capacity: i32,
    points: &mut [LocalManifoldPoint],
    count: i32,
) {
    if capacity < 4 {
        return;
    }

    debug_assert!(count as usize <= MAX_CLIP_POINTS);

    let target = min_int(capacity, MAX_MANIFOLD_POINTS as i32);

    if count <= target {
        for i in 0..count {
            manifold.points[i as usize] = points[i as usize];
        }

        manifold.point_count = count;
        return;
    }

    let normal = manifold.normal;
    let u = perp(normal);
    let v = cross(normal, u);
    let origin = points[0].point;

    let mut pts = [Point2D::default(); MAX_CLIP_POINTS];
    for i in 0..count {
        let d = sub(points[i as usize].point, origin);
        pts[i as usize].p = Vec2 {
            x: dot(d, u),
            y: dot(d, v),
        };
        pts[i as usize].separation = points[i as usize].separation;
        pts[i as usize].original_index = i;
    }

    let mut hull = [Point2D::default(); 2 * MAX_CLIP_POINTS];
    let hull_count = hull_2d(&mut pts, count, &mut hull);
    let final_count = simplify_hull_2d(&mut hull, hull_count, target);
    debug_assert!(0 < final_count && final_count <= target);

    for i in 0..final_count {
        let index = hull[i as usize].original_index;
        debug_assert!(0 <= index && index < count);
        manifold.points[i as usize] = points[index as usize];
    }

    manifold.point_count = final_count;
}

fn reduce_manifold_points_4(
    manifold: &mut LocalManifold,
    capacity: i32,
    points: &mut [LocalManifoldPoint],
    mut count: i32,
) {
    if capacity < 4 {
        return;
    }

    if count <= 4 {
        for i in 0..count {
            manifold.points[i as usize] = points[i as usize];
        }
        manifold.point_count = count;
        return;
    }

    let normal = manifold.normal;
    let speculative = speculative_distance();
    let tol_sqr = speculative * speculative;
    let bias = fix!(0.95);

    let mut best_index = NULL_INDEX;
    let mut best_score = -Real::MAX;
    let search_direction = arbitrary_perp(normal);

    for index in 0..count {
        let pt = &points[index as usize];
        if pt.separation > speculative {
            continue;
        }
        let score = -pt.separation + dot(search_direction, pt.point);
        if bias * score > best_score {
            best_index = index;
            best_score = score;
        }
    }

    debug_assert!(best_index == NULL_INDEX || (0 <= best_index && best_index < count));
    if best_index == NULL_INDEX {
        manifold.point_count = 0;
        return;
    }

    manifold.points[0] = points[best_index as usize];
    manifold.point_count = 1;
    points[best_index as usize] = points[(count - 1) as usize];
    count -= 1;

    let a = manifold.points[0].point;

    best_score = fix!(0.0);
    best_index = NULL_INDEX;

    for index in 0..count {
        let p = points[index as usize].point;
        let d = crate::math_functions::sub(p, a);
        let v = mul_sub(d, dot(d, normal), normal);
        let distance_squared = length_squared(v);
        let separation = max_float(fix!(0.0), -points[index as usize].separation);
        let score = distance_squared + fix!(4.0) * separation * separation;
        if bias * score > best_score {
            best_score = score;
            best_index = index;
        }
    }

    if best_score < tol_sqr {
        return;
    }

    debug_assert!(0 <= best_index && best_index < count);
    manifold.points[1] = points[best_index as usize];
    manifold.point_count = 2;
    points[best_index as usize] = points[(count - 1) as usize];
    count -= 1;

    let b = manifold.points[1].point;

    best_score = tol_sqr;
    best_index = NULL_INDEX;
    let mut best_signed_area = fix!(0.0);
    let ba = crate::math_functions::sub(b, a);
    for index in 0..count {
        let p = points[index as usize].point;
        let signed_area = dot(normal, cross(ba, crate::math_functions::sub(p, a)));
        let score = abs_float(signed_area);
        if bias * score >= best_score {
            best_score = score;
            best_index = index;
            best_signed_area = signed_area;
        }
    }

    if best_index == NULL_INDEX {
        return;
    }

    manifold.points[2] = points[best_index as usize];
    manifold.point_count = 3;
    points[best_index as usize] = points[(count - 1) as usize];
    count -= 1;

    let c = manifold.points[2].point;

    best_score = tol_sqr;
    best_index = NULL_INDEX;
    let sign = if best_signed_area < fix!(0.0) {
        -fix!(1.0)
    } else {
        fix!(1.0)
    };
    for index in 0..count {
        let p = points[index as usize].point;
        let u1 = sign * dot(normal, cross(crate::math_functions::sub(p, a), ba));
        let u2 = sign
            * dot(
                normal,
                cross(
                    crate::math_functions::sub(p, b),
                    crate::math_functions::sub(c, b),
                ),
            );
        let u3 = sign
            * dot(
                normal,
                cross(
                    crate::math_functions::sub(p, c),
                    crate::math_functions::sub(a, c),
                ),
            );
        let score = max_float(u1, max_float(u2, u3));

        if bias * score > best_score {
            best_score = score;
            best_index = index;
        }
    }

    if best_index != NULL_INDEX {
        manifold.points[manifold.point_count as usize] = points[best_index as usize];
        manifold.point_count += 1;
    }
}
