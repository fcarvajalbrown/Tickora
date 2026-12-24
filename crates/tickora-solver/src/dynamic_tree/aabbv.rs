use super::TreeNode;
use crate::math_functions::{Aabb, aabb_union};

#[inline]
pub(crate) fn overlap_aabb_v(a: &Aabb, b: &Aabb) -> bool {
    a.lower_bound.x <= b.upper_bound.x
        && a.lower_bound.y <= b.upper_bound.y
        && a.lower_bound.z <= b.upper_bound.z
        && b.lower_bound.x <= a.upper_bound.x
        && b.lower_bound.y <= a.upper_bound.y
        && b.lower_bound.z <= a.upper_bound.z
}

#[inline]
pub(crate) fn overlap_node(av: &Aabb, node: &TreeNode) -> bool {
    overlap_aabb_v(av, &node.aabb)
}

#[inline]
pub(crate) fn union_pair_v(nodes: &[TreeNode], pair: i32) -> Aabb {
    aabb_union(nodes[pair as usize].aabb, nodes[pair as usize + 1].aabb)
}

#[inline]
pub(crate) fn union_v(a: Aabb, b: Aabb) -> Aabb {
    aabb_union(a, b)
}
