use crate::core::NULL_INDEX;
use crate::math_functions::{Plane, VEC3_ZERO, Vec3, max_int};
use crate::real::Real;

pub(super) const MARK_VISIBLE: i32 = 0;
pub(super) const MARK_DELETE: i32 = 1;
pub(super) const HULL_MAX_COUNT: i32 = u8::MAX as i32 + 1;

pub(super) const UNLINKED: i32 = -2;
pub(super) const SENTINEL: i32 = -1;

#[derive(Clone, Copy)]
pub(super) struct ListNode {
    pub prev: i32,
    pub next: i32,
}

impl ListNode {
    pub fn unlinked() -> Self {
        Self {
            prev: UNLINKED,
            next: UNLINKED,
        }
    }

    pub fn sentinel() -> Self {
        Self {
            prev: SENTINEL,
            next: SENTINEL,
        }
    }
}

#[derive(Clone)]
pub(super) struct QhVertex {
    pub link: ListNode,
    pub conflict_face: i32,
    pub position: Vec3,
    pub final_index: i32,
    pub reachable: bool,
}

#[derive(Clone)]
pub(super) struct QhHalfEdge {
    pub prev: i32,
    pub next: i32,
    pub origin: i32,
    pub face: i32,
    pub twin: i32,
    pub final_index: i32,
}

#[derive(Clone)]
pub(super) struct QhFace {
    pub link: ListNode,
    pub edge: i32,
    pub mark: i32,
    pub area: Real,
    pub plane: Plane,
    pub centroid: Vec3,
    pub max_conflict_distance: Real,
    pub conflict_list_head: ListNode,
    pub max_conflict: i32,
    pub final_index: i32,
    pub flipped: bool,
}

#[derive(Clone, Copy)]
pub(super) struct HorizonFrame {
    pub face: i32,
    pub start_edge: i32,
    pub edge: i32,
    pub started: bool,
}

pub(super) struct HullBuilder {
    pub tolerance: Real,
    pub min_radius: Real,
    pub min_outside: Real,
    pub interior_point: Vec3,

    pub orphaned_list: ListNode,
    pub vertex_list: ListNode,
    pub face_list: ListNode,

    pub vertices: Vec<QhVertex>,
    pub vertex_capacity: i32,

    pub edges: Vec<QhHalfEdge>,
    pub edge_capacity: i32,
    pub edge_count: i32,
    pub edge_free_head: i32,

    pub faces: Vec<QhFace>,
    pub face_capacity: i32,
    pub face_count: i32,
    pub face_free_head: i32,

    pub failed: bool,

    pub horizon: Vec<i32>,
    pub horizon_count: i32,

    pub cone: Vec<i32>,
    pub cone_count: i32,

    pub merged_faces: Vec<i32>,
    pub merged_faces_count: i32,

    pub horizon_stack: Vec<HorizonFrame>,

    pub final_vertex_count: i32,
    pub final_half_edge_count: i32,
    pub final_face_count: i32,
}

pub(super) struct HullWorkSizes {
    pub vertex_capacity: i32,
    pub edge_capacity: i32,
    pub face_capacity: i32,
    pub horizon_capacity: i32,
    pub cone_capacity: i32,
    pub merged_faces_capacity: i32,
    pub horizon_stack_capacity: i32,
}

pub(super) fn compute_hull_work_sizes(point_count: i32, clamped_max_count: i32) -> HullWorkSizes {
    let m = clamped_max_count;

    let edge_capacity = max_int(48, 24 * m - 48);

    let face_capacity = max_int(16, 5 * m - 10);

    let horizon_capacity = max_int(6, 3 * m - 6);
    let merged_faces_capacity = max_int(4, 2 * m - 4);

    let horizon_stack_capacity = max_int(4, 2 * m - 4);

    HullWorkSizes {
        vertex_capacity: point_count + 4,
        edge_capacity,
        face_capacity,
        horizon_capacity,
        cone_capacity: horizon_capacity,
        merged_faces_capacity,
        horizon_stack_capacity,
    }
}

impl HullBuilder {
    pub fn new(s: &HullWorkSizes) -> Self {
        Self {
            tolerance: fix!(0.0),
            min_radius: fix!(0.0),
            min_outside: fix!(0.0),
            interior_point: VEC3_ZERO,
            orphaned_list: ListNode::sentinel(),
            vertex_list: ListNode::sentinel(),
            face_list: ListNode::sentinel(),
            vertices: Vec::with_capacity(s.vertex_capacity as usize),
            vertex_capacity: s.vertex_capacity,
            edges: Vec::with_capacity(s.edge_capacity as usize),
            edge_capacity: s.edge_capacity,
            edge_count: 0,
            edge_free_head: NULL_INDEX,
            faces: Vec::with_capacity(s.face_capacity as usize),
            face_capacity: s.face_capacity,
            face_count: 0,
            face_free_head: NULL_INDEX,
            failed: false,
            horizon: vec![0; s.horizon_capacity as usize],
            horizon_count: 0,
            cone: vec![0; s.cone_capacity as usize],
            cone_count: 0,
            merged_faces: vec![0; s.merged_faces_capacity as usize],
            merged_faces_count: 0,
            horizon_stack: vec![
                HorizonFrame {
                    face: 0,
                    start_edge: 0,
                    edge: 0,
                    started: false,
                };
                s.horizon_stack_capacity as usize
            ],
            final_vertex_count: 0,
            final_half_edge_count: 0,
            final_face_count: 0,
        }
    }
}

#[inline]
pub(super) fn list_empty(head: &ListNode) -> bool {
    head.next == SENTINEL
}

#[inline]
pub(super) fn list_contains(node: &ListNode) -> bool {
    node.prev != UNLINKED && node.next != UNLINKED
}

pub(super) fn list_insert_with<S>(
    store: &mut S,
    node_of: fn(&mut S, i32) -> &mut ListNode,
    node_idx: i32,
    where_link: i32,
) {
    debug_assert!(node_idx >= 0);
    debug_assert!(!list_contains(node_of(store, node_idx)));
    debug_assert!(list_contains(node_of(store, where_link)));

    let prev_link = node_of(store, where_link).prev;
    *node_of(store, node_idx) = ListNode {
        prev: prev_link,
        next: where_link,
    };
    node_of(store, prev_link).next = node_idx;
    node_of(store, where_link).prev = node_idx;
}

pub(super) fn list_remove_with<S>(
    store: &mut S,
    node_of: fn(&mut S, i32) -> &mut ListNode,
    node_idx: i32,
) {
    let node = *node_of(store, node_idx);
    debug_assert!(list_contains(&node));
    node_of(store, node.prev).next = node.next;
    node_of(store, node.next).prev = node.prev;
    *node_of(store, node_idx) = ListNode::unlinked();
}

pub(super) fn list_push_back_with<S>(
    store: &mut S,
    node_of: fn(&mut S, i32) -> &mut ListNode,
    head: i32,
    node_idx: i32,
) {
    let where_link = node_of(store, head).prev;
    list_insert_with(store, node_of, node_idx, where_link);
}

impl HullBuilder {
    pub fn new_vertex(&mut self, position: Vec3) -> i32 {
        debug_assert!(self.vertices.len() < self.vertex_capacity as usize);
        let idx = self.vertices.len() as i32;
        self.vertices.push(QhVertex {
            link: ListNode::unlinked(),
            conflict_face: NULL_INDEX,
            position,
            final_index: NULL_INDEX,
            reachable: false,
        });
        idx
    }

    pub fn new_edge(&mut self) -> i32 {
        let edge = if self.edge_free_head != NULL_INDEX {
            let e = self.edge_free_head;
            self.edge_free_head = self.edges[e as usize].next;
            e
        } else {
            if self.edge_count >= self.edge_capacity {
                self.failed = true;
                return self.edge_capacity - 1;
            }
            let e = self.edge_count;
            self.edge_count += 1;
            if self.edges.len() as i32 <= e {
                self.edges.push(QhHalfEdge {
                    prev: NULL_INDEX,
                    next: NULL_INDEX,
                    origin: NULL_INDEX,
                    face: NULL_INDEX,
                    twin: NULL_INDEX,
                    final_index: NULL_INDEX,
                });
            }
            e
        };
        self.edges[edge as usize].final_index = NULL_INDEX;
        edge
    }

    pub fn retire_edge(&mut self, edge: i32) {
        self.edges[edge as usize].next = self.edge_free_head;
        self.edge_free_head = edge;
    }

    pub fn new_face(&mut self, v1: i32, v2: i32, v3: i32) -> i32 {
        use crate::math_functions::{
            add, cross, dot, get_length_and_normalize, mul_sv, plane_separation, sub,
        };

        let face = if self.face_free_head != NULL_INDEX {
            let f = self.face_free_head;
            self.face_free_head = self.faces[f as usize].link.next;
            f
        } else {
            if self.face_count >= self.face_capacity {
                self.failed = true;
                return self.face_capacity - 1;
            }
            let f = self.face_count;
            self.face_count += 1;
            if self.faces.len() as i32 <= f {
                self.faces.push(QhFace {
                    link: ListNode::unlinked(),
                    edge: NULL_INDEX,
                    mark: MARK_VISIBLE,
                    area: fix!(0.0),
                    plane: Plane {
                        normal: VEC3_ZERO,
                        offset: fix!(0.0),
                    },
                    centroid: VEC3_ZERO,
                    max_conflict_distance: fix!(0.0),
                    conflict_list_head: ListNode::sentinel(),
                    max_conflict: NULL_INDEX,
                    final_index: NULL_INDEX,
                    flipped: false,
                });
            }
            f
        };

        {
            let f = &mut self.faces[face as usize];
            f.link = ListNode::unlinked();
            f.max_conflict = NULL_INDEX;
            f.max_conflict_distance = fix!(0.0);
            f.final_index = NULL_INDEX;
        }

        let edge1 = self.new_edge();
        let edge2 = self.new_edge();
        let edge3 = self.new_edge();

        let p1 = self.vertices[v1 as usize].position;
        let p2 = self.vertices[v2 as usize].position;
        let p3 = self.vertices[v3 as usize].position;

        let mut length = fix!(0.0);
        let normal = get_length_and_normalize(&mut length, cross(sub(p2, p1), sub(p3, p1)));
        let plane = Plane {
            normal,
            offset: dot(normal, p1),
        };
        let area = fix!(0.5) * length;
        let centroid = mul_sv(fix!(1.0) / fix!(3.0), add(p1, add(p2, p3)));
        let flipped = plane_separation(plane, self.interior_point) > fix!(0.0);

        {
            let f = &mut self.faces[face as usize];
            f.edge = edge1;
            f.mark = MARK_VISIBLE;
            f.area = area;
            f.centroid = centroid;
            f.plane = plane;
            f.flipped = flipped;
            f.conflict_list_head = ListNode::sentinel();
        }

        self.edges[edge1 as usize] = QhHalfEdge {
            prev: edge3,
            next: edge2,
            origin: v1,
            face,
            twin: NULL_INDEX,
            final_index: NULL_INDEX,
        };
        self.edges[edge2 as usize] = QhHalfEdge {
            prev: edge1,
            next: edge3,
            origin: v2,
            face,
            twin: NULL_INDEX,
            final_index: NULL_INDEX,
        };
        self.edges[edge3 as usize] = QhHalfEdge {
            prev: edge2,
            next: edge1,
            origin: v3,
            face,
            twin: NULL_INDEX,
            final_index: NULL_INDEX,
        };

        face
    }

    pub fn retire_face(&mut self, face: i32) {
        if list_contains(&self.faces[face as usize].link) {
            self.face_list_remove(face);
        }
        self.faces[face as usize].edge = NULL_INDEX;
        debug_assert!(self.faces[face as usize].link.prev == UNLINKED);
        self.faces[face as usize].link.next = self.face_free_head;
        self.face_free_head = face;
    }

    fn vertex_list_link(&mut self, link: i32) -> &mut ListNode {
        if link == SENTINEL {
            &mut self.vertex_list
        } else {
            &mut self.vertices[link as usize].link
        }
    }

    pub fn vertex_list_push_back(&mut self, idx: i32) {
        list_push_back_with(self, Self::vertex_list_link, SENTINEL, idx);
    }

    pub fn vertex_list_remove(&mut self, idx: i32) {
        list_remove_with(self, Self::vertex_list_link, idx);
    }

    fn orphaned_list_link(&mut self, link: i32) -> &mut ListNode {
        if link == SENTINEL {
            &mut self.orphaned_list
        } else {
            &mut self.vertices[link as usize].link
        }
    }

    pub fn orphaned_list_push_back(&mut self, idx: i32) {
        list_push_back_with(self, Self::orphaned_list_link, SENTINEL, idx);
    }

    pub fn orphaned_list_remove(&mut self, idx: i32) {
        list_remove_with(self, Self::orphaned_list_link, idx);
    }

    fn face_list_link(&mut self, link: i32) -> &mut ListNode {
        if link == SENTINEL {
            &mut self.face_list
        } else {
            &mut self.faces[link as usize].link
        }
    }

    pub fn face_list_push_back(&mut self, idx: i32) {
        list_push_back_with(self, Self::face_list_link, SENTINEL, idx);
    }

    pub fn face_list_remove(&mut self, idx: i32) {
        list_remove_with(self, Self::face_list_link, idx);
    }

    pub fn conflict_push_back(&mut self, face: i32, vertex: i32) {
        let mut list = self.conflict_list(face);
        list_push_back_with(&mut list, ConflictList::link, SENTINEL, vertex);
    }

    pub fn conflict_remove(&mut self, face: i32, vertex: i32) {
        let mut list = self.conflict_list(face);
        list_remove_with(&mut list, ConflictList::link, vertex);
    }

    fn conflict_list(&mut self, face: i32) -> ConflictList<'_> {
        ConflictList {
            head: &mut self.faces[face as usize].conflict_list_head,
            vertices: &mut self.vertices,
        }
    }
}

struct ConflictList<'a> {
    head: &'a mut ListNode,
    vertices: &'a mut [QhVertex],
}

impl ConflictList<'_> {
    fn link(&mut self, link: i32) -> &mut ListNode {
        if link == SENTINEL {
            self.head
        } else {
            &mut self.vertices[link as usize].link
        }
    }
}
