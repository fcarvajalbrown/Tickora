mod pairs;

pub use pairs::update_broad_phase_pairs;

use crate::dynamic_tree::DynamicTree;
use crate::math_functions::{Aabb, aabb_overlaps, max_int};
use crate::table::HashSet;
use crate::types::{BODY_TYPE_COUNT, BodyType, Capacity};

pub fn proxy_type(key: i32) -> BodyType {
    match key & 3 {
        0 => BodyType::Static,
        1 => BodyType::Kinematic,
        _ => BodyType::Dynamic,
    }
}

pub fn proxy_id(key: i32) -> i32 {
    key >> 2
}

pub fn proxy_key(id: i32, type_: BodyType) -> i32 {
    (id << 2) | (type_ as i32)
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct BroadPhase {
    pub trees: [DynamicTree; BODY_TYPE_COUNT],

    pub moved_siblings: Vec<i32>,

    pub pair_set: HashSet,
}

impl BroadPhase {
    pub fn new(capacity: &Capacity) -> BroadPhase {
        const { assert!(BODY_TYPE_COUNT == 3) };

        let pair_set = HashSet::new(max_int(32, 2 * capacity.contact_count));

        let static_capacity = max_int(16, capacity.static_shape_count);
        let kinematic_capacity = 16;
        let dynamic_capacity = max_int(16, capacity.dynamic_shape_count);

        BroadPhase {
            trees: [
                DynamicTree::new(static_capacity),
                DynamicTree::new(kinematic_capacity),
                DynamicTree::new(dynamic_capacity),
            ],
            moved_siblings: Vec::new(),
            pair_set,
        }
    }

    pub fn destroy(&mut self) {
        for tree in &mut self.trees {
            tree.destroy();
        }

        *self = BroadPhase {
            trees: [
                DynamicTree::zeroed(),
                DynamicTree::zeroed(),
                DynamicTree::zeroed(),
            ],
            moved_siblings: Vec::new(),
            pair_set: HashSet::default(),
        };
    }

    pub fn create_proxy(
        &mut self,
        proxy_type_: BodyType,
        aabb: Aabb,
        category_bits: u64,
        shape_index: i32,
        force_pair_creation: bool,
    ) -> i32 {
        debug_assert!((proxy_type_ as usize) < BODY_TYPE_COUNT);

        let mark = proxy_type_ != BodyType::Static || force_pair_creation;

        let proxy_id_ = self.trees[proxy_type_ as usize].create_proxy_internal(
            aabb,
            category_bits,
            shape_index as u64,
            mark,
        );
        proxy_key(proxy_id_, proxy_type_)
    }

    pub fn destroy_proxy(&mut self, proxy_key_: i32) {
        let proxy_type_ = proxy_type(proxy_key_);
        let proxy_id_ = proxy_id(proxy_key_);

        debug_assert!((proxy_type_ as usize) < BODY_TYPE_COUNT);
        self.trees[proxy_type_ as usize].destroy_proxy(proxy_id_);
    }

    pub fn move_proxy(&mut self, proxy_key_: i32, aabb: Aabb) {
        let proxy_type_ = proxy_type(proxy_key_);
        let proxy_id_ = proxy_id(proxy_key_);

        let mark = true;
        self.trees[proxy_type_ as usize].move_proxy_internal(proxy_id_, aabb, mark);
    }

    pub fn mark_proxy_moved_serial(&mut self, proxy_key_: i32) {
        let proxy_type_ = proxy_type(proxy_key_);
        let proxy_id_ = proxy_id(proxy_key_);
        self.trees[proxy_type_ as usize].mark_proxy_moved_serial(proxy_id_);
    }

    pub fn mark_proxy_moved(&mut self, proxy_key_: i32, aabb: Aabb) {
        let proxy_type_ = proxy_type(proxy_key_);
        let proxy_id_ = proxy_id(proxy_key_);
        self.trees[proxy_type_ as usize].mark_proxy_moved(proxy_id_, aabb);
    }

    pub fn shape_index(&self, proxy_key_: i32) -> i32 {
        let proxy_type_ = proxy_type(proxy_key_);
        let proxy_id_ = proxy_id(proxy_key_);

        self.trees[proxy_type_ as usize].user_data(proxy_id_) as i32
    }

    pub fn test_overlap(&self, proxy_key_a: i32, proxy_key_b: i32) -> bool {
        let type_a = proxy_type(proxy_key_a);
        let id_a = proxy_id(proxy_key_a);
        let type_b = proxy_type(proxy_key_b);
        let id_b = proxy_id(proxy_key_b);

        let aabb_a = self.trees[type_a as usize].aabb(id_a);
        let aabb_b = self.trees[type_b as usize].aabb(id_b);
        aabb_overlaps(aabb_a, aabb_b)
    }

    pub fn validate(&self) {
        self.trees[BodyType::Dynamic as usize].validate();
        self.trees[BodyType::Kinematic as usize].validate();
    }

    pub fn validate_no_moved(&self) {
        if cfg!(debug_assertions) {
            for tree in &self.trees {
                tree.validate_no_moved();
            }
        }
    }
}
