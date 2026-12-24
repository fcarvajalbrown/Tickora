use super::types::{SeparatingAxis, SeparatingFeature};
use crate::constants::PARALLEL_EDGE_TOL;
use crate::core::NULL_INDEX;
use crate::hull::{
    HullData, HullHalfEdge, find_hull_support_vertex, get_hull_edges, get_hull_planes,
    get_hull_points,
};
use crate::math_functions::{
    Plane, Transform, VEC3_ZERO, Vec3, add, dot, dot_raw, invert_transform, length_squared, lerp,
    make_matrix_from_quat, max_float, mul_mv, neg, normalize, plane_separation, real_from_dot_raw,
    sub, transform_plane,
};
use crate::real::{FRACTION_BITS, Real};
use crate::wide::div_shifted;

pub(crate) fn query_face_directions(
    hull_a: &HullData,
    hull_b: &HullData,
    relative_transform: Transform,
) -> SeparatingAxis {
    let transform = invert_transform(relative_transform);
    let planes_a = get_hull_planes(hull_a);
    let points_b = get_hull_points(hull_b);

    let mut max_face_index = NULL_INDEX;
    let mut max_vertex_index = NULL_INDEX;
    let mut max_face_separation = -Real::MAX;

    for (face_index, &plane_a) in planes_a.iter().enumerate() {
        let plane = transform_plane(transform, plane_a);
        let vertex_index = find_hull_support_vertex(hull_b, neg(plane.normal));
        let separation = plane_separation(plane, points_b[vertex_index as usize]);
        if separation > max_face_separation {
            max_face_index = face_index as i32;
            max_vertex_index = vertex_index;
            max_face_separation = separation;
        }
    }

    SeparatingAxis {
        normal: planes_a[max_face_index as usize].normal,
        separation: max_face_separation,
        index_a: max_face_index,
        index_b: max_vertex_index,
        type_: SeparatingFeature::FaceAxisA,
    }
}

pub(crate) fn query_face_directions_of_b(
    hull_a: &HullData,
    hull_b: &HullData,
    transform_b_to_a: Transform,
) -> SeparatingAxis {
    let query = query_face_directions(hull_b, hull_a, invert_transform(transform_b_to_a));
    SeparatingAxis {
        normal: neg(query.normal),
        separation: query.separation,
        index_a: query.index_b,
        index_b: query.index_a,
        type_: SeparatingFeature::FaceAxisB,
    }
}

pub(crate) fn have_opposite_signs(a: i128, b: i128) -> bool {
    a != 0 && b != 0 && (a ^ b) < 0
}

pub(crate) fn arc_crossing_axis(
    normal1: Vec3,
    normal2: Vec3,
    dot1: i128,
    dot2: i128,
    edge: Vec3,
) -> Option<Vec3> {
    let rounded1 = real_from_dot_raw(dot1);
    let rounded2 = real_from_dot_raw(dot2);
    let squared_tolerance = PARALLEL_EDGE_TOL * PARALLEL_EDGE_TOL;
    if max_float(rounded1 * rounded1, rounded2 * rounded2)
        < squared_tolerance * length_squared(edge)
    {
        return None;
    }

    let t = Real::from_raw(div_shifted(dot1, FRACTION_BITS, dot1 - dot2));
    Some(normalize(lerp(normal1, normal2, t)))
}

pub(crate) struct EdgePairSide {
    pub tail: Vec3,
    pub head: Vec3,
    pub edge: Vec3,
    pub normal1: Vec3,
    pub normal2: Vec3,
}

pub(crate) fn edge_pair_side(
    edges: &[HullHalfEdge],
    points: &[Vec3],
    planes: &[Plane],
    index: i32,
) -> EdgePairSide {
    let edge = &edges[index as usize];
    let twin = &edges[(index + 1) as usize];
    debug_assert!(edge.twin as i32 == index + 1 && twin.twin as i32 == index);

    let tail = points[edge.origin as usize];
    let head = points[twin.origin as usize];
    EdgePairSide {
        tail,
        head,
        edge: sub(head, tail),
        normal1: planes[edge.face as usize].normal,
        normal2: planes[twin.face as usize].normal,
    }
}

pub(crate) fn edge_pair_sides(hull: &HullData) -> impl Iterator<Item = EdgePairSide> + '_ {
    let edges = get_hull_edges(hull);
    let points = get_hull_points(hull);
    let planes = get_hull_planes(hull);
    (0..hull.edge_count)
        .step_by(2)
        .map(move |index| edge_pair_side(edges, points, planes, index))
}

pub(crate) fn edge_pair_axis(a: &EdgePairSide, b: &EdgePairSide) -> Option<(Vec3, Real)> {
    let cba = dot_raw(b.normal1, a.edge);
    let dba = dot_raw(b.normal2, a.edge);
    if !have_opposite_signs(cba, dba) {
        return None;
    }

    let adc = -dot_raw(a.normal1, b.edge);
    let bdc = -dot_raw(a.normal2, b.edge);
    if !have_opposite_signs(adc, bdc) || (cba ^ bdc) < 0 {
        return None;
    }

    let axis = arc_crossing_axis(b.normal1, b.normal2, cba, dba, a.edge)?;
    Some((axis, dot(axis, sub(a.head, b.head))))
}

pub(crate) fn query_edge_directions(
    hull_a: &HullData,
    hull_b: &HullData,
    transform_b_to_a: Transform,
) -> SeparatingAxis {
    let mut best = SeparatingAxis {
        normal: VEC3_ZERO,
        separation: -Real::MAX,
        index_a: NULL_INDEX,
        index_b: NULL_INDEX,
        type_: SeparatingFeature::EdgePairAxis,
    };

    let sides_a: Vec<EdgePairSide> = edge_pair_sides(hull_a).collect();
    let matrix = make_matrix_from_quat(transform_b_to_a.q);

    for (pair_b, local) in edge_pair_sides(hull_b).enumerate() {
        let side_b = EdgePairSide {
            tail: add(mul_mv(matrix, local.tail), transform_b_to_a.p),
            head: add(mul_mv(matrix, local.head), transform_b_to_a.p),
            edge: mul_mv(matrix, local.edge),
            normal1: mul_mv(matrix, local.normal1),
            normal2: mul_mv(matrix, local.normal2),
        };

        for (pair_a, side_a) in sides_a.iter().enumerate() {
            let Some((axis, separation)) = edge_pair_axis(side_a, &side_b) else {
                continue;
            };
            if separation > best.separation {
                best.normal = neg(axis);
                best.separation = separation;
                best.index_a = 2 * pair_a as i32;
                best.index_b = 2 * pair_b as i32;
            }
        }
    }

    best
}
