use crate::real::Real;
mod aabbv;
mod alloc;
mod cast;
mod insert;
mod moved;
mod query;
mod rebuild;
mod serialize;
mod validate;

use crate::core::NULL_INDEX;
use crate::math_functions::{Aabb, VEC3_ZERO, Vec3};
pub(crate) use aabbv::{union_pair_v, union_v};
pub use serialize::{DYNAMIC_TREE_SIZE, TREE_NODE_SIZE, TREE_PROXY_SIZE};

pub const DEFAULT_CATEGORY_BITS: u64 = u64::MAX;
pub const DEFAULT_MASK_BITS: u64 = u64::MAX;

pub const DYNAMIC_TREE_VERSION: u64 = 0x1D6F4C2A73B80E91;

pub(crate) const TREE_STACK_SIZE: usize = 512;

pub const MOVED_NODE: u32 = 1 << 30;
pub const LEAF_NODE: u32 = 1 << 31;
pub const NODE_INDEX_MASK: u32 = !(MOVED_NODE | LEAF_NODE);

pub const EMPTY_NODE: u32 = NODE_INDEX_MASK | LEAF_NODE;

pub const ROOT_NODE: i32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TreeNode {
    pub aabb: Aabb,

    pub flag_index: u32,

    pub height: i32,
}

impl TreeNode {
    pub(crate) const fn zeroed() -> TreeNode {
        TreeNode {
            aabb: Aabb {
                lower_bound: VEC3_ZERO,
                upper_bound: VEC3_ZERO,
            },
            flag_index: 0,
            height: 0,
        }
    }

    #[inline]
    pub fn shape_index(&self) -> i32 {
        self.height
    }

    #[inline]
    pub fn is_leaf(&self) -> bool {
        (self.flag_index & LEAF_NODE) == LEAF_NODE
    }

    #[inline]
    pub fn is_moved(&self) -> bool {
        (self.flag_index & MOVED_NODE) == MOVED_NODE
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.flag_index == EMPTY_NODE
    }

    #[inline]
    pub fn left_child(&self) -> i32 {
        (self.flag_index & NODE_INDEX_MASK) as i32
    }

    #[inline]
    pub fn proxy_id(&self) -> i32 {
        (self.flag_index & NODE_INDEX_MASK) as i32
    }
}

#[inline]
pub(crate) fn make_empty_node() -> TreeNode {
    TreeNode {
        aabb: Aabb {
            lower_bound: Vec3 {
                x: Real::MAX,
                y: Real::MAX,
                z: Real::MAX,
            },
            upper_bound: Vec3 {
                x: -Real::MAX,
                y: -Real::MAX,
                z: -Real::MAX,
            },
        },
        flag_index: EMPTY_NODE,
        height: 0,
    }
}

#[inline]
pub(crate) fn get_root_pair(nodes: &[TreeNode]) -> i32 {
    let root = &nodes[ROOT_NODE as usize];
    if root.is_leaf() {
        ROOT_NODE
    } else {
        root.left_child()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct TreeProxy {
    pub user_data: u64,

    pub category_bits: u64,

    pub node: i32,

    pub next: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TreeStats {
    pub node_visits: i32,
    pub leaf_visits: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BoxCastInput {
    pub box_: Aabb,
    pub translation: Vec3,
    pub max_fraction: Real,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DynamicTree {
    pub(crate) version: u64,

    pub(crate) nodes: Vec<TreeNode>,

    pub(crate) parents: Vec<i32>,

    pub(crate) proxies: Vec<TreeProxy>,

    pub(crate) node_end: i32,

    pub(crate) pair_free_list: i32,

    pub(crate) proxy_count: i32,

    pub(crate) proxy_free_list: i32,

    pub(crate) swap_nodes: Vec<TreeNode>,

    pub(crate) leaf_indices: Vec<i32>,

    pub(crate) leaf_nodes: Vec<TreeNode>,

    pub(crate) leaf_centers: Vec<Vec3>,

    pub(crate) rebuild_capacity: i32,

    pub(crate) dfs_ordered: bool,
}

impl Default for DynamicTree {
    fn default() -> Self {
        Self::new(16)
    }
}

impl DynamicTree {
    pub fn new(proxy_capacity: i32) -> DynamicTree {
        let capacity = crate::math_functions::max_int(proxy_capacity, 16);

        let node_capacity = (2 * capacity) as usize;
        let mut nodes = vec![TreeNode::zeroed(); node_capacity];
        let mut parents = vec![0i32; node_capacity];

        nodes[ROOT_NODE as usize] = make_empty_node();
        nodes[ROOT_NODE as usize + 1] = make_empty_node();
        parents[ROOT_NODE as usize] = NULL_INDEX;
        parents[ROOT_NODE as usize + 1] = NULL_INDEX;

        let mut proxies = vec![TreeProxy::default(); capacity as usize];

        for (i, proxy) in proxies.iter_mut().enumerate().take(capacity as usize - 1) {
            proxy.node = NULL_INDEX;
            proxy.next = i as i32 + 1;
        }

        proxies[capacity as usize - 1].node = NULL_INDEX;
        proxies[capacity as usize - 1].next = NULL_INDEX;

        DynamicTree {
            version: DYNAMIC_TREE_VERSION,
            nodes,
            parents,
            proxies,
            node_end: 2,
            pair_free_list: NULL_INDEX,
            proxy_count: 0,
            proxy_free_list: 0,
            swap_nodes: Vec::new(),
            leaf_indices: Vec::new(),
            leaf_nodes: Vec::new(),
            leaf_centers: Vec::new(),
            rebuild_capacity: 0,
            dfs_ordered: true,
        }
    }

    pub(crate) fn zeroed() -> DynamicTree {
        DynamicTree {
            version: 0,
            nodes: Vec::new(),
            parents: Vec::new(),
            proxies: Vec::new(),
            node_end: 0,
            pair_free_list: 0,
            proxy_count: 0,
            proxy_free_list: 0,
            swap_nodes: Vec::new(),
            leaf_indices: Vec::new(),
            leaf_nodes: Vec::new(),
            leaf_centers: Vec::new(),
            rebuild_capacity: 0,
            dfs_ordered: false,
        }
    }

    pub fn destroy(&mut self) {
        *self = DynamicTree::zeroed();
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn node_capacity(&self) -> i32 {
        self.nodes.len() as i32
    }

    pub fn proxy_capacity(&self) -> i32 {
        self.proxies.len() as i32
    }

    pub fn node_end(&self) -> i32 {
        self.node_end
    }

    pub fn dfs_ordered(&self) -> bool {
        self.dfs_ordered
    }

    pub fn proxy_count(&self) -> i32 {
        self.proxy_count
    }

    pub fn user_data(&self, proxy_id: i32) -> u64 {
        self.proxies[proxy_id as usize].user_data
    }

    pub fn aabb(&self, proxy_id: i32) -> Aabb {
        self.nodes[self.proxies[proxy_id as usize].node as usize].aabb
    }

    #[inline]
    pub fn has_tree_moved(&self) -> bool {
        self.nodes[ROOT_NODE as usize].is_moved()
    }

    #[inline]
    pub fn needs_rebuild(&self) -> bool {
        self.nodes[ROOT_NODE as usize].is_moved() || !self.dfs_ordered
    }

    pub fn node_views(&self) -> Vec<TreeNodeView> {
        self.nodes[..self.node_end.max(0) as usize]
            .iter()
            .map(|n| {
                let is_leaf = n.is_leaf();
                let is_empty = n.is_empty();
                let user_data = if is_leaf && !is_empty {
                    self.proxies[n.proxy_id() as usize].user_data
                } else {
                    0
                };
                TreeNodeView {
                    aabb: n.aabb,
                    left_child: if is_leaf { NULL_INDEX } else { n.left_child() },
                    proxy_id: if is_leaf && !is_empty {
                        n.proxy_id()
                    } else {
                        NULL_INDEX
                    },
                    user_data,
                    is_leaf,
                    is_empty,
                    is_moved: n.is_moved(),
                }
            })
            .collect()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TreeNodeView {
    pub aabb: Aabb,
    pub left_child: i32,
    pub proxy_id: i32,
    pub user_data: u64,
    pub is_leaf: bool,
    pub is_empty: bool,
    pub is_moved: bool,
}

#[inline]
pub(crate) fn test_category(category_bits: u64, mask_bits: u64, require_all_bits: bool) -> bool {
    if require_all_bits {
        (category_bits & mask_bits) == mask_bits
    } else {
        (category_bits & mask_bits) != 0
    }
}
