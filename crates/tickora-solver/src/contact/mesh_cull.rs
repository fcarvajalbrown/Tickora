use crate::constants::{MAX_MANIFOLD_POINTS, linear_slop};
use crate::core::NULL_INDEX;
use crate::hull::{Point2D, hull_2d, simplify_hull_2d};
use crate::manifold::LocalManifoldPoint;
use crate::math_functions::{
    Vec2, Vec3, abs_float, cross, cross2, distance_squared2, dot, max_float, max_int, min_int,
    perp, sub, sub2,
};
use crate::real::Real;

const MAX_EDGE_COUNT: usize = 64;
const MAX_VERTEX_COUNT: usize = 64;

#[derive(Clone)]
pub(crate) struct FoundEdges {
    keys: [u64; MAX_EDGE_COUNT],
    count: i32,
}

impl FoundEdges {
    pub(crate) fn new() -> Self {
        Self {
            keys: [0; MAX_EDGE_COUNT],
            count: 0,
        }
    }

    pub(crate) fn add(&mut self, vertex1: i32, vertex2: i32) -> bool {
        let i1 = min_int(vertex1, vertex2) as u64;
        let i2 = max_int(vertex1, vertex2) as u64;
        let key = (i1 << 32) | i2;

        let count = self.count;
        for i in 0..count {
            if self.keys[i as usize] == key {
                return false;
            }
        }

        if count as usize == MAX_EDGE_COUNT {
            return true;
        }

        self.keys[count as usize] = key;
        self.count += 1;
        true
    }

    pub(crate) fn find(&self, vertex1: i32, vertex2: i32) -> bool {
        let i1 = min_int(vertex1, vertex2) as u64;
        let i2 = max_int(vertex1, vertex2) as u64;
        let key = (i1 << 32) | i2;

        for i in 0..self.count {
            if self.keys[i as usize] == key {
                return true;
            }
        }
        false
    }
}

#[derive(Clone)]
pub(crate) struct FoundVertices {
    keys: [i32; MAX_VERTEX_COUNT],
    count: i32,
}

impl FoundVertices {
    pub(crate) fn new() -> Self {
        Self {
            keys: [0; MAX_VERTEX_COUNT],
            count: 0,
        }
    }

    pub(crate) fn add(&mut self, vertex: i32) -> bool {
        let count = self.count;
        for i in 0..count {
            if self.keys[i as usize] == vertex {
                return false;
            }
        }

        if count as usize == MAX_VERTEX_COUNT {
            return true;
        }

        self.keys[count as usize] = vertex;
        self.count += 1;
        true
    }
}

fn is_better_cull_candidate(
    score: Real,
    separation: Real,
    best_score: Real,
    best_separation: Real,
    score_tol: Real,
    separation_tol: Real,
) -> bool {
    if score > best_score + score_tol {
        return true;
    }
    if score < best_score - score_tol {
        return false;
    }
    separation < best_separation - separation_tol
}

fn cull_points(points: &mut [Point2D], count: i32) -> i32 {
    if count <= 1 {
        return count;
    }

    let tol = fix!(0.25) * linear_slop();
    let tol_sqr = tol * tol;
    let separation_tol = linear_slop();

    let mut final_points = [Point2D::default(); 4];
    let mut count1 = count;

    let mut best_score = fix!(0.0);
    let mut best_separation = Real::MAX;
    let mut best_index1 = NULL_INDEX;
    let mut best_index2 = NULL_INDEX;

    for i in 0..count1 {
        let p1 = points[i as usize].p;
        for j in (i + 1)..count1 {
            let score = distance_squared2(p1, points[j as usize].p);
            let separation = points[i as usize].separation + points[j as usize].separation;

            if is_better_cull_candidate(
                score,
                separation,
                best_score,
                best_separation,
                tol_sqr,
                separation_tol,
            ) {
                best_index1 = i;
                best_index2 = j;
                best_score = score;
                best_separation = separation;
            }
        }
    }

    if best_score < tol_sqr {
        let mut deepest_index = 0;
        for i in 1..count1 {
            if points[i as usize].separation < points[deepest_index as usize].separation {
                deepest_index = i;
            }
        }

        if deepest_index != 0 {
            points[0] = points[deepest_index as usize];
        }
        return 1;
    }

    final_points[0] = points[best_index1 as usize];
    final_points[1] = points[best_index2 as usize];

    points[best_index2 as usize] = points[(count1 - 1) as usize];
    points[best_index1 as usize] = points[(count1 - 2) as usize];
    count1 -= 2;

    if count1 == 0 {
        points[0] = final_points[0];
        points[1] = final_points[1];
        return 2;
    }

    let a = final_points[0].p;
    let mut b = final_points[1].p;
    let mut ba = sub2(b, a);

    best_score = fix!(0.0);
    best_separation = Real::MAX;
    let mut best_index = NULL_INDEX;
    let mut best_signed_area = fix!(0.0);
    for i in 0..count1 {
        let p = points[i as usize].p;
        let signed_area = cross2(ba, sub2(p, a));
        let score = abs_float(signed_area);

        if is_better_cull_candidate(
            score,
            points[i as usize].separation,
            best_score,
            best_separation,
            tol_sqr,
            separation_tol,
        ) {
            best_signed_area = signed_area;
            best_score = score;
            best_separation = points[i as usize].separation;
            best_index = i;
        }
    }

    if best_index == NULL_INDEX {
        points[0] = final_points[0];
        points[1] = final_points[1];
        return 2;
    }

    final_points[2] = points[best_index as usize];

    if count1 == 1 {
        points[0] = final_points[0];
        points[1] = final_points[1];
        points[2] = final_points[2];
        return 3;
    }

    points[best_index as usize] = points[(count1 - 1) as usize];
    count1 -= 1;

    let mut c = final_points[2].p;

    if best_signed_area < fix!(0.0) {
        core::mem::swap(&mut b, &mut c);
        ba = sub2(b, a);
    }

    let cb = sub2(c, b);
    let ac = sub2(a, c);

    best_score = fix!(0.0);
    best_separation = Real::MAX;
    best_index = NULL_INDEX;
    for i in 0..count1 {
        let p = points[i as usize].p;
        let u1 = cross2(sub2(p, a), ba);
        let u2 = cross2(sub2(p, b), cb);
        let u3 = cross2(sub2(p, c), ac);
        let score = max_float(u1, max_float(u2, u3));

        if is_better_cull_candidate(
            score,
            points[i as usize].separation,
            best_score,
            best_separation,
            tol_sqr,
            separation_tol,
        ) {
            best_score = score;
            best_separation = points[i as usize].separation;
            best_index = i;
        }
    }

    if best_index == NULL_INDEX {
        points[0] = final_points[0];
        points[1] = final_points[1];
        points[2] = final_points[2];
        return 3;
    }

    final_points[3] = points[best_index as usize];

    points[0] = final_points[0];
    points[1] = final_points[1];
    points[2] = final_points[2];
    points[3] = final_points[3];
    4
}

pub(crate) fn reduce_cluster(points: &mut [LocalManifoldPoint], count1: i32, normal: Vec3) -> i32 {
    let target_count = 1;
    if count1 <= target_count {
        return count1;
    }

    let mut pts = vec![Point2D::default(); count1 as usize];
    let u = perp(normal);
    let v = cross(normal, u);
    let origin = points[0].point;

    for i in 0..count1 {
        let d = sub(points[i as usize].point, origin);
        pts[i as usize].p = Vec2 {
            x: dot(d, u),
            y: dot(d, v),
        };
        pts[i as usize].separation = points[i as usize].separation;
        pts[i as usize].original_index = i;
    }

    let mut hull_buffer;
    let (hull, count2): (&[Point2D], i32) = if MAX_MANIFOLD_POINTS == 4 {
        let count2 = cull_points(&mut pts, count1);
        (&pts, count2)
    } else {
        hull_buffer = vec![Point2D::default(); 2 * count1 as usize];
        let hull_count = hull_2d(&mut pts, count1, &mut hull_buffer);
        let count2 = simplify_hull_2d(&mut hull_buffer, hull_count, MAX_MANIFOLD_POINTS as i32);
        (&hull_buffer, count2)
    };
    debug_assert!(count2 as usize <= MAX_MANIFOLD_POINTS);

    let mut final_points = [LocalManifoldPoint::default(); MAX_MANIFOLD_POINTS];
    for i in 0..count2 {
        let index = hull[i as usize].original_index;
        debug_assert!(0 <= index && index < count1);
        final_points[i as usize] = points[index as usize];
    }

    for i in 0..count2 {
        points[i as usize] = final_points[i as usize];
    }
    count2
}

pub(crate) struct Cluster {
    pub manifold_normal: Vec3,
    pub triangle_normal: Vec3,
    pub point_start: usize,
    pub point_capacity: i32,
    pub point_count: i32,
}

impl Cluster {
    pub(crate) fn new(manifold_normal: Vec3, triangle_normal: Vec3, point_capacity: i32) -> Self {
        Self {
            manifold_normal,
            triangle_normal,
            point_start: 0,
            point_capacity,
            point_count: 0,
        }
    }
}

pub(crate) fn claim_triangle_features(
    edges: &mut FoundEdges,
    vertices: &mut FoundVertices,
    i1: i32,
    i2: i32,
    i3: i32,
) {
    let _ = edges.add(i1, i2);
    let _ = edges.add(i2, i3);
    let _ = edges.add(i3, i1);
    let _ = vertices.add(i1);
    let _ = vertices.add(i2);
    let _ = vertices.add(i3);
}
