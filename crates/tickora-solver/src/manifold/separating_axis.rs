use super::types::{AxisQuery, SeparatingAxis, SeparatingFeature};
use crate::constants::{PARALLEL_EDGE_TOL, linear_slop, speculative_distance};
use crate::core::NULL_INDEX;
use crate::hull::{HullData, get_hull_edges, get_hull_planes, get_hull_points};
use crate::math_functions::{
    Transform, VEC3_ZERO, Vec3, aabb_center, aabb_extents, abs, add, dot, length,
    make_matrix_from_quat, max_float, min_float, mul_add, mul_mv, mul_sv, neg, sub, transpose,
};
use crate::real::Real;

fn get_support(normal: Vec3, points: &[Vec3], bias: Real) -> (Real, i32) {
    let mut min_value = Real::MAX;
    let mut vertex_index = 0;
    for (index, &point) in points.iter().enumerate() {
        let value = bias - dot(normal, point);
        if value < min_value {
            min_value = value;
            vertex_index = index;
        }
    }
    (dot(normal, points[vertex_index]), vertex_index as i32)
}

fn get_face_separation(
    direction: Vec3,
    plane_separation: Real,
    points: &[Vec3],
    center: Vec3,
    extents: Vec3,
) -> (Real, i32) {
    let bias = dot(direction, center) + fix!(1.0625) * dot(abs(direction), extents);
    let (support, vertex_index) = get_support(direction, points, bias);
    (plane_separation - support, vertex_index)
}

fn get_face_dots(hull: &HullData, d: Vec3) -> [Real; NF] {
    let mut dots = [fix!(0.0); NF];
    for (value, plane) in dots.iter_mut().zip(get_hull_planes(hull)) {
        *value = dot(plane.normal, d);
    }
    dots
}

struct CandidateEdge {
    normal1: Vec3,
    normal2: Vec3,
    direction: Vec3,
    point: Vec3,
    squared_tolerance: Real,
    index: i32,
}

const PARALLEL_TOL: Real = fix!(1e-4);

pub(crate) fn test_edge_candidate(a1: Real, a2: Real, c: Real, bound: Real) -> usize {
    let s = fix!(1.0) - c * c;

    let t = a1 * a1 + a2 * a2 - fix!(2.0) * a1 * a2 * c;

    let exterior = (max_float(a1, a2) >= bound) as usize;

    let interior = ((a1 >= c * a2) as usize)
        & ((a2 >= c * a1) as usize)
        & (((bound <= fix!(0.0)) as usize)
            | ((s < PARALLEL_TOL) as usize)
            | ((t >= bound * bound * s) as usize));

    exterior | interior
}

const NF: usize = crate::constants::MAX_HULL_FACES as usize;
const NE: usize = crate::constants::MAX_HULL_EDGES as usize;

pub(crate) fn compute_separating_axis(
    hull_a: &HullData,
    hull_b: &HullData,
    xf_b: Transform,
    early_return: bool,
) -> AxisQuery {
    let r = make_matrix_from_quat(xf_b.q);
    let inv_r = transpose(r);

    let speculative = speculative_distance();

    let mut res = AxisQuery {
        face_a: SeparatingAxis {
            normal: VEC3_ZERO,
            separation: Real::MIN,
            index_a: NULL_INDEX,
            index_b: NULL_INDEX,
            type_: SeparatingFeature::FaceAxisA,
        },
        face_b: SeparatingAxis {
            normal: VEC3_ZERO,
            separation: Real::MIN,
            index_a: NULL_INDEX,
            index_b: NULL_INDEX,
            type_: SeparatingFeature::FaceAxisB,
        },
        edge: SeparatingAxis {
            normal: VEC3_ZERO,
            separation: Real::MIN,
            index_a: NULL_INDEX,
            index_b: NULL_INDEX,
            type_: SeparatingFeature::EdgePairAxis,
        },
        separated_feature: SeparatingFeature::InvalidAxis,
    };

    let face_count_a = hull_a.face_count;
    let planes_a = get_hull_planes(hull_a);

    let points_b = get_hull_points(hull_b);

    let c_b = aabb_center(hull_b.aabb);
    let h_b = aabb_extents(hull_b.aabb);

    let delta_center = sub(add(mul_mv(r, hull_b.center), xf_b.p), hull_a.center);
    let center_distance = length(delta_center);
    let radius = hull_a.inner_radius + hull_b.inner_radius;

    let radius_bound = radius - (linear_slop() + fix!(0.001) * (center_distance + radius));

    let dot_a = get_face_dots(hull_a, delta_center);

    let mut seed_index_a = 0usize;
    let mut max_dot_a = dot_a[0];
    for (i, &d) in dot_a.iter().enumerate().take(face_count_a as usize).skip(1) {
        if d > max_dot_a {
            max_dot_a = d;
            seed_index_a = i;
        }
    }

    let mut floor_a = Real::MIN;
    if early_return {
        let plane = planes_a[seed_index_a];
        let direction = neg(mul_mv(inv_r, plane.normal));
        let plane_separation = dot(plane.normal, xf_b.p) - plane.offset;
        let (separation, _vertex_index) =
            get_face_separation(direction, plane_separation, points_b, c_b, h_b);
        floor_a = min_float(separation, speculative);
    }

    for i in 0..face_count_a {
        if dot_a[i as usize] - radius_bound < max_float(floor_a, res.face_a.separation) {
            continue;
        }

        let plane = planes_a[i as usize];
        let direction = neg(mul_mv(inv_r, plane.normal));
        let plane_separation = dot(plane.normal, xf_b.p) - plane.offset;
        let (separation, vertex_index) =
            get_face_separation(direction, plane_separation, points_b, c_b, h_b);
        if separation > res.face_a.separation {
            res.face_a.normal = plane.normal;
            res.face_a.separation = separation;
            res.face_a.index_a = i;
            res.face_a.index_b = vertex_index;
            if separation > speculative && early_return {
                res.separated_feature = SeparatingFeature::FaceAxisA;
                return res;
            }
        }
    }

    debug_assert!(res.face_a.index_a != NULL_INDEX);

    let face_count_b = hull_b.face_count;
    let planes_b = get_hull_planes(hull_b);

    let points_a = get_hull_points(hull_a);

    let c_a = aabb_center(hull_a.aabb);
    let h_a = aabb_extents(hull_a.aabb);

    let dot_b = get_face_dots(hull_b, neg(mul_mv(inv_r, delta_center)));

    let mut seed_index_b = 0usize;
    let mut max_dot_b = dot_b[0];
    for (i, &d) in dot_b.iter().enumerate().take(face_count_b as usize).skip(1) {
        if d > max_dot_b {
            max_dot_b = d;
            seed_index_b = i;
        }
    }

    let mut floor_b = Real::MIN;
    if early_return {
        let plane = planes_b[seed_index_b];
        let direction = neg(mul_mv(r, plane.normal));
        let plane_separation = dot(direction, xf_b.p) - plane.offset;
        let (separation, _vertex_index) =
            get_face_separation(direction, plane_separation, points_a, c_a, h_a);

        floor_b = max_float(separation, res.face_a.separation);
        floor_b = min_float(floor_b, speculative);
    }

    for i in 0..face_count_b {
        if dot_b[i as usize] - radius_bound < max_float(floor_b, res.face_b.separation) {
            continue;
        }

        let plane = planes_b[i as usize];
        let direction = neg(mul_mv(r, plane.normal));
        let plane_separation = dot(direction, xf_b.p) - plane.offset;
        let (separation, vertex_index) =
            get_face_separation(direction, plane_separation, points_a, c_a, h_a);
        if separation > res.face_b.separation {
            res.face_b.normal = direction;
            res.face_b.separation = separation;
            res.face_b.index_a = vertex_index;
            res.face_b.index_b = i;
            if separation > speculative && early_return {
                res.separated_feature = SeparatingFeature::FaceAxisB;
                return res;
            }
        }
    }

    let edge_bound = if early_return {
        max_float(res.face_a.separation, res.face_b.separation) + radius_bound
    } else {
        Real::MIN
    };

    debug_assert!(!early_return || center_distance >= edge_bound);

    let half_edge_count_a = hull_a.edge_count;
    let half_edges_a = get_hull_edges(hull_a);
    let mut edge_indices_a = [0i32; NE];
    let mut na = 0usize;
    let mut i = 0;
    while i < half_edge_count_a {
        let i1 = half_edges_a[i as usize].face as usize;
        let i2 = half_edges_a[(i + 1) as usize].face as usize;
        let c = dot(planes_a[i1].normal, planes_a[i2].normal);
        edge_indices_a[na] = i;
        na += test_edge_candidate(dot_a[i1], dot_a[i2], c, edge_bound);
        i += 2;
    }

    let half_edge_count_b = hull_b.edge_count;
    let half_edges_b = get_hull_edges(hull_b);
    let mut edge_indices_b = [0i32; NE];
    let mut nb = 0usize;
    let mut i = 0;
    while i < half_edge_count_b {
        let i1 = half_edges_b[i as usize].face as usize;
        let i2 = half_edges_b[(i + 1) as usize].face as usize;
        let c = dot(planes_b[i1].normal, planes_b[i2].normal);
        edge_indices_b[nb] = i;
        nb += test_edge_candidate(dot_b[i1], dot_b[i2], c, edge_bound);
        i += 2;
    }

    if na == 0 || nb == 0 {
        return res;
    }

    let squared_tol = PARALLEL_EDGE_TOL * PARALLEL_EDGE_TOL;
    let edges_a: Vec<CandidateEdge> = edge_indices_a[..na]
        .iter()
        .map(|&index| {
            let edge = &half_edges_a[index as usize];
            let twin = &half_edges_a[(index + 1) as usize];
            let point = points_a[edge.origin as usize];
            let direction = sub(points_a[twin.origin as usize], point);
            CandidateEdge {
                normal1: planes_a[edge.face as usize].normal,
                normal2: planes_a[twin.face as usize].normal,
                direction,
                point,
                squared_tolerance: squared_tol * dot(direction, direction),
                index,
            }
        })
        .collect();

    let slop = linear_slop();

    let eps = -slop * slop;

    for j in 0..nb {
        let edge = &half_edges_b[edge_indices_b[j] as usize];
        let twin = &half_edges_b[(edge_indices_b[j] + 1) as usize];

        let c = neg(mul_mv(r, planes_b[edge.face as usize].normal));
        let d_n = neg(mul_mv(r, planes_b[twin.face as usize].normal));
        let bv0 = neg(add(mul_mv(r, points_b[edge.origin as usize]), xf_b.p));
        let bv1 = neg(add(mul_mv(r, points_b[twin.origin as usize]), xf_b.p));
        let dc = sub(bv1, bv0);

        for edge_a in &edges_a {
            let d = edge_a.direction;

            let cba = dot(c, d);
            let dba = dot(d_n, d);
            if cba * dba >= eps {
                continue;
            }

            let adc = dot(edge_a.normal1, dc);
            let bdc = dot(edge_a.normal2, dc);
            if adc * bdc >= eps || cba * bdc >= eps {
                continue;
            }

            let max_cd = max_float(cba * cba, dba * dba);
            if max_cd <= edge_a.squared_tolerance {
                continue;
            }

            let t = -cba / (dba - cba);

            let mut n = mul_add(c, t, sub(d_n, c));
            let len2 = dot(n, n);
            let inv = fix!(1.0) / len2.sqrt();
            n = mul_sv(inv, n);

            let separation = -dot(add(edge_a.point, bv0), n);
            if separation > res.edge.separation {
                res.edge.normal = n;
                res.edge.separation = separation;

                res.edge.index_a = edge_a.index;
                res.edge.index_b = edge_indices_b[j];

                if separation > speculative && early_return {
                    res.separated_feature = SeparatingFeature::EdgePairAxis;
                    return res;
                }
            }
        }
    }

    res
}
