use super::types::{
    HULL_VERSION, HullData, get_hull_edges, get_hull_faces, get_hull_planes, get_hull_points,
    get_hull_vertices,
};
use crate::core::NULL_INDEX;
use crate::math_functions::{Vec3, dot_raw, plane_separation};

fn furthest_along(direction: Vec3, vectors: impl Iterator<Item = Vec3>) -> i32 {
    let mut best_index = NULL_INDEX;
    let mut best_dot = 0;
    for (index, vector) in vectors.enumerate() {
        let exact_dot = dot_raw(direction, vector);
        if best_index == NULL_INDEX || exact_dot > best_dot {
            best_dot = exact_dot;
            best_index = index as i32;
        }
    }
    best_index
}

pub fn find_hull_support_vertex(hull: &HullData, direction: Vec3) -> i32 {
    let best_index = furthest_along(direction, get_hull_points(hull).iter().copied());
    debug_assert!(0 <= best_index && best_index < hull.vertex_count);
    best_index
}

pub fn find_hull_support_face(hull: &HullData, direction: Vec3) -> i32 {
    let normals = get_hull_planes(hull).iter().map(|plane| plane.normal);
    let best_index = furthest_along(direction, normals);
    debug_assert!(best_index >= 0);
    best_index
}

pub fn is_valid_hull(hull: &HullData) -> bool {
    if hull.version != HULL_VERSION {
        return false;
    }

    let v = hull.vertex_count;
    let e = hull.edge_count / 2;
    let f = hull.face_count;

    if v - e + f != 2 {
        return false;
    }

    let vertices = get_hull_vertices(hull);
    let edges = get_hull_edges(hull);
    for (index, vertex) in vertices.iter().enumerate() {
        let edge = &edges[vertex.edge as usize];
        if edge.origin as usize != index {
            return false;
        }
    }

    let mut index = 0;
    while index < hull.edge_count {
        let edge = &edges[index as usize];
        let twin = &edges[(index + 1) as usize];
        if edge.twin as i32 != index + 1 {
            return false;
        }
        if twin.twin as i32 != index {
            return false;
        }
        index += 2;
    }

    let faces = get_hull_faces(hull);
    let planes = get_hull_planes(hull);
    for face_index in 0..hull.face_count {
        let face = &faces[face_index as usize];
        let base_edge_index = face.edge as i32;
        let plane = planes[face_index as usize];
        if plane_separation(plane, hull.center) >= fix!(0.0) {
            return false;
        }

        let mut edge_index = base_edge_index;
        loop {
            let edge = &edges[edge_index as usize];
            let next = &edges[edge.next as usize];
            let twin = &edges[edge.twin as usize];

            if edge.face as i32 != face_index {
                return false;
            }
            if twin.twin as i32 != edge_index {
                return false;
            }
            if next.origin != twin.origin {
                return false;
            }

            edge_index = edge.next as i32;
            if edge_index == base_edge_index {
                break;
            }
        }
    }

    if hull.volume <= fix!(0.0) {
        return false;
    }
    if hull.surface_area <= fix!(0.0) {
        return false;
    }
    if hull.inner_radius <= fix!(0.0) {
        return false;
    }

    true
}
