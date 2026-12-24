use super::{
    DynamicTree, LEAF_NODE, MOVED_NODE, ROOT_NODE, TreeNode, make_empty_node, union_pair_v, union_v,
};
use crate::aabb::{enlarge_aabb, perimeter};
use crate::constants::huge;
use crate::core::NULL_INDEX;
use crate::math_functions::{
    Aabb, aabb_center, aabb_contains, aabb_union, is_valid_aabb, length_squared, max_int,
    min_float, sub,
};
use crate::real::Real;

#[inline]
pub(crate) fn get_node_height(node: &TreeNode) -> i32 {
    if node.is_leaf() { 0 } else { node.height }
}

#[inline]
pub(crate) fn make_internal_node(nodes: &[TreeNode], pair: i32) -> TreeNode {
    let c1 = &nodes[pair as usize];
    let c2 = &nodes[pair as usize + 1];

    TreeNode {
        aabb: union_pair_v(nodes, pair),
        flag_index: pair as u32 | ((c1.flag_index | c2.flag_index) & MOVED_NODE),
        height: 1 + max_int(get_node_height(c1), get_node_height(c2)),
    }
}

#[inline]
fn make_leaf_node(aabb: Aabb, proxy_id: i32, user_data: u64, moved: bool) -> TreeNode {
    TreeNode {
        aabb,
        flag_index: proxy_id as u32 | LEAF_NODE | if moved { MOVED_NODE } else { 0 },
        height: user_data as u32 as i32,
    }
}

#[inline]
fn is_node_ordered(nodes: &[TreeNode], node_index: i32) -> bool {
    let node = &nodes[node_index as usize];
    node.is_leaf() || node_index < node.left_child()
}

impl DynamicTree {
    #[inline]
    fn link_children(&mut self, node_index: i32) {
        let node = self.nodes[node_index as usize];
        if node.is_leaf() {
            self.proxies[node.proxy_id() as usize].node = node_index;
        } else {
            let pair = node.left_child();
            self.parents[pair as usize] = node_index;
            self.parents[pair as usize + 1] = node_index;
        }
    }

    fn find_best_sibling(&self, box_d: Aabb) -> i32 {
        let center_d = aabb_center(box_d);
        let area_d = perimeter(box_d);

        let nodes = &self.nodes;
        let mut node_index = ROOT_NODE;

        if nodes[node_index as usize].is_leaf() {
            return node_index;
        }

        let root_box = nodes[node_index as usize].aabb;

        let mut area_base = perimeter(root_box);

        let mut direct_cost = perimeter(aabb_union(root_box, box_d));
        let mut inherited_cost = fix!(0.0);

        let mut best_sibling = node_index;
        let mut best_cost = direct_cost;

        loop {
            let child1 = nodes[node_index as usize].left_child();
            let child2 = child1 + 1;

            let cost = direct_cost + inherited_cost;

            if cost < best_cost {
                best_sibling = node_index;
                best_cost = cost;
            }

            inherited_cost += direct_cost - area_base;

            let leaf1 = nodes[child1 as usize].is_leaf();
            let leaf2 = nodes[child2 as usize].is_leaf();

            let mut lower_cost1 = Real::MAX;
            let box1 = nodes[child1 as usize].aabb;
            let direct_cost1 = perimeter(aabb_union(box1, box_d));
            let mut area1 = fix!(0.0);
            if leaf1 {
                let cost1 = direct_cost1 + inherited_cost;
                if cost1 < best_cost {
                    best_sibling = child1;
                    best_cost = cost1;
                }
            } else {
                area1 = perimeter(box1);

                lower_cost1 = inherited_cost + direct_cost1 + min_float(area_d - area1, fix!(0.0));
            }

            let mut lower_cost2 = Real::MAX;
            let box2 = nodes[child2 as usize].aabb;
            let direct_cost2 = perimeter(aabb_union(box2, box_d));
            let mut area2 = fix!(0.0);
            if leaf2 {
                let cost2 = direct_cost2 + inherited_cost;
                if cost2 < best_cost {
                    best_sibling = child2;
                    best_cost = cost2;
                }
            } else {
                area2 = perimeter(box2);
                lower_cost2 = inherited_cost + direct_cost2 + min_float(area_d - area2, fix!(0.0));
            }

            if leaf1 && leaf2 {
                break;
            }

            if best_cost <= lower_cost1 && best_cost <= lower_cost2 {
                break;
            }

            if lower_cost1 == lower_cost2 && !leaf1 {
                debug_assert!(lower_cost1 < Real::MAX);
                debug_assert!(lower_cost2 < Real::MAX);

                let d1 = sub(aabb_center(box1), center_d);
                let d2 = sub(aabb_center(box2), center_d);
                lower_cost1 = length_squared(d1);
                lower_cost2 = length_squared(d2);
            }

            if lower_cost1 < lower_cost2 && !leaf1 {
                node_index = child1;
                area_base = area1;
                direct_cost = direct_cost1;
            } else {
                node_index = child2;
                area_base = area2;
                direct_cost = direct_cost2;
            }
        }

        best_sibling
    }

    fn swap_nodes(&mut self, i_down: i32, i_up: i32) {
        self.nodes.swap(i_down as usize, i_up as usize);
        self.link_children(i_down);
        self.link_children(i_up);

        if !is_node_ordered(&self.nodes, i_down) || !is_node_ordered(&self.nodes, i_up) {
            self.dfs_ordered = false;
        }

        let i_c = i_down ^ 1;
        let pair = self.nodes[i_c as usize].left_child();
        self.nodes[i_c as usize] = make_internal_node(&self.nodes, pair);
    }

    fn rotate_nodes(&mut self, i_a: i32) {
        let nodes = &self.nodes;
        let a = &nodes[i_a as usize];
        debug_assert!(!a.is_leaf());

        let i_b = a.left_child();
        let i_c = i_b + 1;
        let b = &nodes[i_b as usize];
        let c = &nodes[i_c as usize];

        let leaf_b = b.is_leaf();
        let leaf_c = c.is_leaf();
        if leaf_b && leaf_c {
            return;
        }

        let mut best_down = NULL_INDEX;
        let mut best_up = NULL_INDEX;
        let mut best_delta = fix!(0.0);

        if !leaf_c {
            let i_f = c.left_child();
            let i_g = i_f + 1;
            let area_c = perimeter(c.aabb);

            let delta_bf = perimeter(union_v(b.aabb, nodes[i_g as usize].aabb)) - area_c;
            if delta_bf < best_delta {
                best_down = i_b;
                best_up = i_f;
                best_delta = delta_bf;
            }

            let delta_bg = perimeter(union_v(b.aabb, nodes[i_f as usize].aabb)) - area_c;
            if delta_bg < best_delta {
                best_down = i_b;
                best_up = i_g;
                best_delta = delta_bg;
            }
        }

        if !leaf_b {
            let i_d = b.left_child();
            let i_e = i_d + 1;
            let area_b = perimeter(b.aabb);

            let delta_cd = perimeter(union_v(c.aabb, nodes[i_e as usize].aabb)) - area_b;
            if delta_cd < best_delta {
                best_down = i_c;
                best_up = i_d;
                best_delta = delta_cd;
            }

            let delta_ce = perimeter(union_v(c.aabb, nodes[i_d as usize].aabb)) - area_b;
            if delta_ce < best_delta {
                best_down = i_c;
                best_up = i_e;
                best_delta = delta_ce;
            }
        }

        let _ = best_delta;

        if best_down != NULL_INDEX {
            self.swap_nodes(best_down, best_up);
        }
    }

    fn insert_leaf(&mut self, aabb: Aabb, proxy_id: i32, moved: bool, should_rotate: bool) {
        let leaf = make_leaf_node(
            aabb,
            proxy_id,
            self.proxies[proxy_id as usize].user_data,
            moved,
        );

        if self.nodes[ROOT_NODE as usize].is_empty() {
            self.nodes[ROOT_NODE as usize] = leaf;
            self.proxies[proxy_id as usize].node = ROOT_NODE;
            return;
        }

        let sibling = self.find_best_sibling(aabb);

        let pair = self.allocate_sibling_pair();

        self.nodes[pair as usize] = self.nodes[sibling as usize];
        self.nodes[pair as usize + 1] = leaf;
        self.parents[pair as usize] = sibling;
        self.parents[pair as usize + 1] = sibling;
        self.link_children(pair);
        self.proxies[proxy_id as usize].node = pair + 1;

        self.nodes[sibling as usize] = make_internal_node(&self.nodes, pair);

        if !is_node_ordered(&self.nodes, sibling) || !is_node_ordered(&self.nodes, pair) {
            self.dfs_ordered = false;
        }

        let mut index = sibling;
        while index != NULL_INDEX {
            if should_rotate {
                self.rotate_nodes(index);
            }

            let left = self.nodes[index as usize].left_child();
            self.nodes[index as usize] = make_internal_node(&self.nodes, left);
            index = self.parents[index as usize];
        }
    }

    fn remove_leaf(&mut self, proxy_id: i32) {
        let leaf = self.proxies[proxy_id as usize].node;
        debug_assert!(0 <= leaf && leaf < self.node_end);
        debug_assert!(
            self.nodes[leaf as usize].is_leaf() && self.nodes[leaf as usize].proxy_id() == proxy_id
        );

        if leaf == ROOT_NODE {
            self.nodes[ROOT_NODE as usize] = make_empty_node();
            return;
        }

        let parent = self.parents[leaf as usize];
        self.nodes[parent as usize] = self.nodes[(leaf ^ 1) as usize];
        self.link_children(parent);
        self.free_pair(leaf & !1);

        let mut index = self.parents[parent as usize];
        while index != NULL_INDEX {
            let left = self.nodes[index as usize].left_child();
            self.nodes[index as usize] = make_internal_node(&self.nodes, left);
            index = self.parents[index as usize];
        }
    }

    pub fn create_proxy_internal(
        &mut self,
        aabb: Aabb,
        category_bits: u64,
        user_data: u64,
        mark_moved: bool,
    ) -> i32 {
        debug_assert!(is_valid_aabb(aabb));

        let proxy_id = self.allocate_proxy();

        let proxy = &mut self.proxies[proxy_id as usize];
        proxy.category_bits = category_bits;
        proxy.user_data = user_data;

        let should_rotate = true;
        self.insert_leaf(aabb, proxy_id, mark_moved, should_rotate);

        proxy_id
    }

    pub fn create_proxy(&mut self, aabb: Aabb, category_bits: u64, user_data: u64) -> i32 {
        self.create_proxy_internal(aabb, category_bits, user_data, false)
    }

    pub fn destroy_proxy(&mut self, proxy_id: i32) {
        debug_assert!(0 <= proxy_id && proxy_id < self.proxy_capacity());

        self.remove_leaf(proxy_id);
        self.free_proxy(proxy_id);
    }

    pub fn move_proxy_internal(&mut self, proxy_id: i32, aabb: Aabb, mark_moved: bool) {
        debug_assert!(is_valid_aabb(aabb));
        debug_assert!(aabb.upper_bound.x - aabb.lower_bound.x < huge());
        debug_assert!(aabb.upper_bound.y - aabb.lower_bound.y < huge());
        debug_assert!(aabb.upper_bound.z - aabb.lower_bound.z < huge());
        debug_assert!(0 <= proxy_id && proxy_id < self.proxy_capacity());

        self.remove_leaf(proxy_id);

        let should_rotate = false;
        self.insert_leaf(aabb, proxy_id, mark_moved, should_rotate);
    }

    pub fn move_proxy(&mut self, proxy_id: i32, aabb: Aabb) {
        self.move_proxy_internal(proxy_id, aabb, false);
    }

    pub fn enlarge_proxy(&mut self, proxy_id: i32, aabb: Aabb) {
        debug_assert!(is_valid_aabb(aabb));
        debug_assert!(aabb.upper_bound.x - aabb.lower_bound.x < huge());
        debug_assert!(aabb.upper_bound.y - aabb.lower_bound.y < huge());
        debug_assert!(aabb.upper_bound.z - aabb.lower_bound.z < huge());
        debug_assert!(0 <= proxy_id && proxy_id < self.proxy_capacity());

        let mut index = self.proxies[proxy_id as usize].node;
        debug_assert!(self.nodes[index as usize].is_leaf());

        debug_assert!(!aabb_contains(self.nodes[index as usize].aabb, aabb));

        {
            let node = &mut self.nodes[index as usize];
            node.aabb = aabb;
            node.flag_index |= MOVED_NODE;
        }

        index = self.parents[index as usize];
        while index != NULL_INDEX {
            let node = &mut self.nodes[index as usize];
            let changed = enlarge_aabb(&mut node.aabb, aabb);

            node.flag_index |= MOVED_NODE;

            index = self.parents[index as usize];

            if !changed {
                break;
            }
        }

        while index != NULL_INDEX {
            let node = &mut self.nodes[index as usize];
            if node.flag_index & MOVED_NODE != 0 {
                break;
            }

            node.flag_index |= MOVED_NODE;
            index = self.parents[index as usize];
        }
    }

    pub fn set_category_bits(&mut self, proxy_id: i32, category_bits: u64) {
        debug_assert!(0 <= proxy_id && proxy_id < self.proxy_capacity());
        self.proxies[proxy_id as usize].category_bits = category_bits;
    }

    pub fn category_bits(&self, proxy_id: i32) -> u64 {
        debug_assert!(0 <= proxy_id && proxy_id < self.proxy_capacity());
        self.proxies[proxy_id as usize].category_bits
    }

    pub fn height(&self) -> i32 {
        get_node_height(&self.nodes[ROOT_NODE as usize])
    }
}
