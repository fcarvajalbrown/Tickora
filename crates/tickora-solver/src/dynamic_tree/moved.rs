use super::aabbv::{union_pair_v, union_v};
use super::{
    DynamicTree, LEAF_NODE, MOVED_NODE, NODE_INDEX_MASK, ROOT_NODE, TREE_STACK_SIZE, TreeNode,
};
use crate::core::NULL_INDEX;
use crate::math_functions::{Aabb, aabb_contains};

fn refit_subtree(nodes: &mut [TreeNode], root_index: i32) {
    let root = nodes[root_index as usize];
    if root.is_leaf() || !root.is_moved() {
        return;
    }

    let mut stack = [0i32; TREE_STACK_SIZE];
    let mut stack_count = 0usize;
    stack[stack_count] = !root_index;
    stack_count += 1;
    stack[stack_count] = root.left_child();
    stack_count += 1;
    stack[stack_count] = root.left_child() + 1;
    stack_count += 1;

    while stack_count > 0 {
        stack_count -= 1;
        let item = stack[stack_count];
        if item < 0 {
            let node_index = !item as usize;
            let pair = nodes[node_index].left_child() as usize;
            nodes[node_index].aabb = union_v(nodes[pair].aabb, nodes[pair + 1].aabb);
            continue;
        }

        let node = nodes[item as usize];
        if node.is_leaf() || !node.is_moved() {
            continue;
        }

        if stack_count + 3 <= TREE_STACK_SIZE {
            let pair = node.left_child();
            stack[stack_count] = !item;
            stack_count += 1;
            stack[stack_count] = pair;
            stack_count += 1;
            stack[stack_count] = pair + 1;
            stack_count += 1;
        } else {
            debug_assert!(stack_count + 3 <= TREE_STACK_SIZE);
        }
    }
}

impl DynamicTree {
    pub fn mark_proxy_moved_serial(&mut self, proxy_id: i32) {
        debug_assert!(0 <= proxy_id && proxy_id < self.proxy_capacity());

        let mut index = self.proxies[proxy_id as usize].node;
        debug_assert!(0 <= index && index < self.node_end);
        debug_assert!(self.nodes[index as usize].is_leaf());

        while index != NULL_INDEX {
            self.nodes[index as usize].flag_index |= MOVED_NODE;
            index = self.parents[index as usize];
        }
    }

    pub fn mark_proxy_moved(&mut self, proxy_id: i32, aabb: Aabb) {
        debug_assert!(0 <= proxy_id && proxy_id < self.proxy_capacity());

        let mut index = self.proxies[proxy_id as usize].node;
        debug_assert!(0 <= index && index < self.node_end);

        {
            let node = &mut self.nodes[index as usize];
            debug_assert!(node.is_leaf());
            debug_assert!(!aabb_contains(node.aabb, aabb));

            node.aabb = aabb;
            node.flag_index |= MOVED_NODE;
        }

        index = self.parents[index as usize];
        while index != NULL_INDEX {
            let node = &mut self.nodes[index as usize];

            if node.flag_index & MOVED_NODE != 0 {
                break;
            }

            node.flag_index |= MOVED_NODE;

            index = self.parents[index as usize];
        }
    }

    pub fn clear_moved(&mut self) {
        let nodes = &mut self.nodes;

        let root = &mut nodes[ROOT_NODE as usize];
        if !root.is_moved() {
            return;
        }

        root.flag_index &= !MOVED_NODE;
        if root.is_leaf() {
            return;
        }

        let mut stack = [0i32; TREE_STACK_SIZE];
        let mut stack_count = 0usize;
        stack[stack_count] = root.left_child();
        stack_count += 1;

        while stack_count > 0 {
            stack_count -= 1;
            let pair = stack[stack_count];
            for i in 0..2 {
                let node = &mut nodes[pair as usize + i];
                if node.flag_index & MOVED_NODE != 0 {
                    node.flag_index &= !MOVED_NODE;
                    if !node.is_leaf() {
                        if stack_count < TREE_STACK_SIZE {
                            stack[stack_count] = node.left_child();
                            stack_count += 1;
                        } else {
                            debug_assert!(stack_count < TREE_STACK_SIZE);
                        }
                    }
                }
            }
        }
    }

    pub fn gather_moved_proxies(&self, proxy_ids: &mut [i32]) -> i32 {
        let nodes = &self.nodes;
        let root = &nodes[ROOT_NODE as usize];
        if !root.is_moved() {
            return 0;
        }

        if root.is_leaf() {
            proxy_ids[0] = root.proxy_id();
            return 1;
        }

        let mut count = 0usize;
        let mut stack = [0i32; TREE_STACK_SIZE];
        let mut stack_count = 0usize;
        stack[stack_count] = root.left_child();
        stack_count += 1;

        while stack_count > 0 {
            stack_count -= 1;
            let pair = stack[stack_count];
            for i in 0..2 {
                let node = &nodes[pair as usize + i];
                if !node.is_moved() {
                    continue;
                }

                if node.is_leaf() {
                    proxy_ids[count] = node.proxy_id();
                    count += 1;
                } else if stack_count < TREE_STACK_SIZE {
                    stack[stack_count] = node.left_child();
                    stack_count += 1;
                } else {
                    debug_assert!(stack_count < TREE_STACK_SIZE);
                }
            }
        }

        count as i32
    }

    pub fn refit(&mut self) {
        if !self.has_tree_moved() {
            return;
        }

        let nodes = &mut self.nodes;

        if !self.dfs_ordered {
            refit_subtree(nodes, ROOT_NODE);
            return;
        }

        let mut pair = self.node_end - 2;
        while pair >= 0 {
            let p = pair as usize;
            let flags1 = nodes[p].flag_index;
            let flags2 = nodes[p + 1].flag_index;

            if ((flags1 | flags2) & MOVED_NODE) == 0 {
                pair -= 2;
                continue;
            }

            let refit1 = (flags1 & (LEAF_NODE | MOVED_NODE)) == MOVED_NODE;
            let refit2 = (flags2 & (LEAF_NODE | MOVED_NODE)) == MOVED_NODE;

            if refit1 {
                let children1 = (flags1 & NODE_INDEX_MASK) as i32;
                nodes[p].aabb = union_pair_v(nodes, children1);
            }
            if refit2 {
                let children2 = (flags2 & NODE_INDEX_MASK) as i32;
                nodes[p + 1].aabb = union_pair_v(nodes, children2);
            }

            pair -= 2;
        }
    }
}
