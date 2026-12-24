use crate::blocks::for_each_block;
use crate::constants::{CHILD_MASK, SHAPE_MASK, SHAPE_POWER};
use crate::core::NULL_INDEX;
use crate::dynamic_tree::{DynamicTree, MOVED_NODE, ROOT_NODE, TREE_STACK_SIZE, TreeNode};
use crate::id::ShapeId;
use crate::math_functions::{aabb_overlaps, max_int, min_int};
use crate::shape::shape_flags;
use crate::table::{key_hash, shape_pair_key};
use crate::types::BodyType;
use crate::world::World;

const CANDIDATE_BATCH: usize = 32;

const CROSS_SEED_COUNT: usize = 64;
const _: () = assert!(
    (CROSS_SEED_COUNT & (CROSS_SEED_COUNT - 1)) == 0,
    "must be power of 2"
);

#[derive(Clone, Copy, Default)]
struct CandidatePair {
    shape_id_a: i32,
    shape_id_b: i32,
}

struct PairContext<'a> {
    world: &'a World,
    pair_keys: &'a mut Vec<u64>,
    batch: [CandidatePair; CANDIDATE_BATCH],
    batch_count: usize,
}

impl<'a> PairContext<'a> {
    fn new(world: &'a World, pair_keys: &'a mut Vec<u64>) -> PairContext<'a> {
        PairContext {
            world,
            pair_keys,
            batch: [CandidatePair::default(); CANDIDATE_BATCH],
            batch_count: 0,
        }
    }
}

#[derive(Clone, Copy)]
struct NodePair {
    a: TreeNode,
    b: TreeNode,
}

#[derive(Clone, Copy, Default)]
struct IndexPair {
    a: i32,
    b: i32,
}

fn gather_moved_siblings(tree: &DynamicTree, pair_indices: &mut Vec<i32>) -> usize {
    let nodes = &tree.nodes;
    let node_end = tree.node_end;

    pair_indices.clear();

    let mut pair = 2;
    while pair < node_end {
        if (nodes[pair as usize].flag_index | nodes[pair as usize + 1].flag_index) & MOVED_NODE != 0
        {
            pair_indices.push(pair);
        }
        pair += 2;
    }

    pair_indices.len()
}

fn should_create_pair(world: &World, shape_id_a: i32, shape_id_b: i32) -> bool {
    let shape_a = &world.shapes[shape_id_a as usize];
    let shape_b = &world.shapes[shape_id_b as usize];

    let body_id_a = shape_a.body_id;
    let body_id_b = shape_b.body_id;

    if body_id_a == body_id_b {
        return false;
    }

    if shape_a.sensor_index != NULL_INDEX || shape_b.sensor_index != NULL_INDEX {
        return false;
    }

    if !crate::shape::should_shapes_collide(shape_a.filter, shape_b.filter) {
        return false;
    }

    if !crate::body::should_bodies_collide(world, body_id_a, body_id_b) {
        return false;
    }

    if (shape_a.flags & shape_flags::ENABLE_CUSTOM_FILTERING) != 0
        || (shape_b.flags & shape_flags::ENABLE_CUSTOM_FILTERING) != 0
    {
        if let Some(custom_filter_fcn) = world.custom_filter_fcn {
            let id_a = ShapeId {
                index1: shape_id_a + 1,
                world0: world.world_id,
                generation: shape_a.generation,
            };
            let id_b = ShapeId {
                index1: shape_id_b + 1,
                world0: world.world_id,
                generation: shape_b.generation,
            };
            if !custom_filter_fcn(world, id_a, id_b, world.custom_filter_context) {
                return false;
            }
        }
    }

    true
}

fn flush_candidate_pairs(context: &mut PairContext<'_>) {
    let world = context.world;
    let bp = &world.broad_phase;

    let count1 = context.batch_count;
    context.batch_count = 0;

    let mut keys = [0u64; CANDIDATE_BATCH];
    let mut hashes = [0u32; CANDIDATE_BATCH];
    for i in 0..count1 {
        keys[i] = shape_pair_key(context.batch[i].shape_id_a, context.batch[i].shape_id_b, 0);
        hashes[i] = key_hash(keys[i]);
    }

    let mut candidates = [CandidatePair::default(); CANDIDATE_BATCH];
    let mut count2 = 0usize;
    for i in 0..count1 {
        if !bp.pair_set.contains_hashed_key(keys[i], hashes[i]) {
            candidates[count2] = context.batch[i];
            keys[count2] = keys[i];
            count2 += 1;
        }
    }

    for i in 0..count2 {
        if should_create_pair(world, candidates[i].shape_id_a, candidates[i].shape_id_b) {
            context.pair_keys.push(keys[i]);
        }
    }
}

#[inline]
fn add_candidate_pair(shape_id_a: i32, shape_id_b: i32, context: &mut PairContext<'_>) {
    let candidate = &mut context.batch[context.batch_count];
    candidate.shape_id_a = min_int(shape_id_a, shape_id_b);
    candidate.shape_id_b = max_int(shape_id_a, shape_id_b);
    context.batch_count += 1;
    if context.batch_count == CANDIDATE_BATCH {
        flush_candidate_pairs(context);
    }
}

#[inline]
fn test_pair(a: &TreeNode, b: &TreeNode) -> bool {
    if ((a.flag_index | b.flag_index) & MOVED_NODE) == 0 {
        return false;
    }

    aabb_overlaps(a.aabb, b.aabb)
}

fn collide_proxy_and_subtree(
    proxy: &TreeNode,
    nodes: &[TreeNode],
    mut pair: i32,
    context: &mut PairContext<'_>,
) {
    let proxy_mark = proxy.flag_index & MOVED_NODE;
    let boxv = proxy.aabb;
    let shape_id = proxy.shape_index();

    let mut stack = [0i32; TREE_STACK_SIZE];
    let mut stack_count = 0usize;
    stack[stack_count] = pair;
    stack_count += 1;

    while stack_count > 0 {
        stack_count -= 1;
        pair = stack[stack_count];
        for i in 0..2 {
            let node = &nodes[pair as usize + i];
            if ((node.flag_index | proxy_mark) & MOVED_NODE) == 0 {
                continue;
            }

            if !aabb_overlaps(boxv, node.aabb) {
                continue;
            }

            if node.is_leaf() {
                add_candidate_pair(shape_id, node.shape_index(), context);
            } else if stack_count < TREE_STACK_SIZE {
                stack[stack_count] = node.left_child();
                stack_count += 1;
            } else {
                debug_assert!(stack_count < TREE_STACK_SIZE);
            }
        }
    }
}

#[inline]
fn visit_pair(
    array_a: &[TreeNode],
    array_b: &[TreeNode],
    node_a: &TreeNode,
    node_b: &TreeNode,
    stack: &mut [IndexPair; TREE_STACK_SIZE],
    stack_count: &mut usize,
    context: &mut PairContext<'_>,
) {
    if !test_pair(node_a, node_b) {
        return;
    }

    let leaf_a = node_a.is_leaf();
    let leaf_b = node_b.is_leaf();
    if leaf_a && leaf_b {
        add_candidate_pair(node_a.shape_index(), node_b.shape_index(), context);
    } else if leaf_a {
        collide_proxy_and_subtree(node_a, array_b, node_b.left_child(), context);
    } else if leaf_b {
        collide_proxy_and_subtree(node_b, array_a, node_a.left_child(), context);
    } else if *stack_count < TREE_STACK_SIZE {
        stack[*stack_count] = IndexPair {
            a: node_a.left_child(),
            b: node_b.left_child(),
        };
        *stack_count += 1;
    } else {
        debug_assert!(*stack_count < TREE_STACK_SIZE);
    }
}

fn collide_cross_pairs(
    array_a: &[TreeNode],
    array_b: &[TreeNode],
    subtree_a: &TreeNode,
    subtree_b: &TreeNode,
    context: &mut PairContext<'_>,
) {
    let mut stack = [IndexPair::default(); TREE_STACK_SIZE];
    let mut stack_count = 0usize;

    visit_pair(
        array_a,
        array_b,
        subtree_a,
        subtree_b,
        &mut stack,
        &mut stack_count,
        context,
    );

    while stack_count > 0 {
        stack_count -= 1;
        let pair = stack[stack_count];
        for i in 0..2 {
            for j in 0..2 {
                visit_pair(
                    array_a,
                    array_b,
                    &array_a[pair.a as usize + i],
                    &array_b[pair.b as usize + j],
                    &mut stack,
                    &mut stack_count,
                    context,
                );
            }
        }
    }
}

fn self_pairs_task(
    world: &World,
    sibling_indices: &[i32],
    start_index: usize,
    end_index: usize,
    pair_keys: &mut Vec<u64>,
) {
    let tree = &world.broad_phase.trees[BodyType::Dynamic as usize];
    let nodes = &tree.nodes[..];

    let mut pair_context = PairContext::new(world, pair_keys);

    for &node_index in &sibling_indices[start_index..end_index] {
        collide_cross_pairs(
            nodes,
            nodes,
            &nodes[node_index as usize],
            &nodes[node_index as usize + 1],
            &mut pair_context,
        );
    }

    flush_candidate_pairs(&mut pair_context);
}

fn gather_cross_seeds(tree_a: &DynamicTree, tree_b: &DynamicTree, seeds: &mut [NodePair]) -> usize {
    let nodes_a = &tree_a.nodes;
    let nodes_b = &tree_b.nodes;

    let empty = NodePair {
        a: TreeNode::zeroed(),
        b: TreeNode::zeroed(),
    };
    let mut queue = [empty; 2 * CROSS_SEED_COUNT];
    let mask = 2 * CROSS_SEED_COUNT - 1;
    let mut head = 0usize;
    let mut tail = 0usize;

    let root_a = &nodes_a[ROOT_NODE as usize];
    let root_b = &nodes_b[ROOT_NODE as usize];
    if test_pair(root_a, root_b) {
        queue[tail & mask] = NodePair {
            a: *root_a,
            b: *root_b,
        };
        tail += 1;
    }

    let mut seed_count = 0usize;
    while head < tail && seed_count + (tail - head) + 3 < CROSS_SEED_COUNT {
        let pair = queue[head & mask];
        head += 1;

        if pair.a.is_leaf() || pair.b.is_leaf() {
            seeds[seed_count] = pair;
            seed_count += 1;
            continue;
        }

        let a = pair.a.left_child() as usize;
        let b = pair.b.left_child() as usize;

        for i in 0..2 {
            for j in 0..2 {
                if test_pair(&nodes_a[a + i], &nodes_b[b + j]) {
                    queue[tail & mask] = NodePair {
                        a: nodes_a[a + i],
                        b: nodes_b[b + j],
                    };
                    tail += 1;
                }
            }
        }
    }

    while head < tail {
        seeds[seed_count] = queue[head & mask];
        seed_count += 1;
        head += 1;
    }

    seed_count
}

struct CrossContext<'a> {
    world: &'a World,
    seeds: &'a [NodePair],
    static_seed_count: usize,
}

fn cross_pairs_task(
    cross_context: &CrossContext<'_>,
    start_index: usize,
    end_index: usize,
    pair_keys: &mut Vec<u64>,
) {
    let world = cross_context.world;
    let bp = &world.broad_phase;
    let static_nodes = &bp.trees[BodyType::Static as usize].nodes[..];
    let kinematic_nodes = &bp.trees[BodyType::Kinematic as usize].nodes[..];
    let dynamic_nodes = &bp.trees[BodyType::Dynamic as usize].nodes[..];

    let mut pair_context = PairContext::new(world, pair_keys);

    let static_end = end_index.min(cross_context.static_seed_count);

    for i in start_index..static_end {
        let seed = cross_context.seeds[i];
        collide_cross_pairs(
            dynamic_nodes,
            static_nodes,
            &seed.a,
            &seed.b,
            &mut pair_context,
        );
    }
    flush_candidate_pairs(&mut pair_context);

    for i in start_index.max(cross_context.static_seed_count)..end_index {
        let seed = cross_context.seeds[i];
        collide_cross_pairs(
            dynamic_nodes,
            kinematic_nodes,
            &seed.a,
            &seed.b,
            &mut pair_context,
        );
    }
    flush_candidate_pairs(&mut pair_context);
}

fn update_trees_task(world: &mut World) {
    world.broad_phase.trees[BodyType::Dynamic as usize].rebuild(false);
    world.broad_phase.trees[BodyType::Kinematic as usize].rebuild(false);
}

fn enqueue_tree_update(world: &mut World) {
    update_trees_task(world);
}

pub fn update_broad_phase_pairs(world: &mut World) {
    {
        let bp = &world.broad_phase;
        let mut need_update = bp.trees[BodyType::Static as usize].has_tree_moved();
        need_update = need_update || bp.trees[BodyType::Kinematic as usize].needs_rebuild();
        need_update = need_update || bp.trees[BodyType::Dynamic as usize].needs_rebuild();

        if !need_update {
            return;
        }
    }

    for task_context in &mut world.task_contexts {
        task_context.pair_keys.clear();
    }

    let mut found_keys = std::mem::take(&mut world.task_contexts[0].pair_keys);
    let mut moved_siblings = std::mem::take(&mut world.broad_phase.moved_siblings);

    {
        let world_ref: &World = world;
        let bp = &world_ref.broad_phase;

        let dynamic_tree = &bp.trees[BodyType::Dynamic as usize];
        let pair_capacity = max_int(dynamic_tree.node_end / 2, 1);
        moved_siblings.reserve(pair_capacity as usize);
        let dynamic_move_count = gather_moved_siblings(dynamic_tree, &mut moved_siblings);

        let mut cross_seeds = [NodePair {
            a: TreeNode::zeroed(),
            b: TreeNode::zeroed(),
        }; 2 * CROSS_SEED_COUNT];
        let static_seed_count = gather_cross_seeds(
            dynamic_tree,
            &bp.trees[BodyType::Static as usize],
            &mut cross_seeds,
        );
        debug_assert!(static_seed_count <= CROSS_SEED_COUNT);
        let kinematic_seed_count = gather_cross_seeds(
            dynamic_tree,
            &bp.trees[BodyType::Kinematic as usize],
            &mut cross_seeds[static_seed_count..],
        );
        debug_assert!(kinematic_seed_count <= CROSS_SEED_COUNT);
        let cross_move_count = static_seed_count + kinematic_seed_count;

        let cross_context = CrossContext {
            world: world_ref,
            seeds: &cross_seeds,
            static_seed_count,
        };
        for_each_block(cross_move_count as i32, 1, |start, end| {
            cross_pairs_task(
                &cross_context,
                start as usize,
                end as usize,
                &mut found_keys,
            );
        });

        for_each_block(dynamic_move_count as i32, 64, |start, end| {
            self_pairs_task(
                world_ref,
                &moved_siblings,
                start as usize,
                end as usize,
                &mut found_keys,
            );
        });
    }

    world.broad_phase.trees[BodyType::Static as usize].clear_moved();

    enqueue_tree_update(world);

    world.task_contexts[0].pair_keys = found_keys;

    let pair_count: usize = world
        .task_contexts
        .iter()
        .map(|task_context| task_context.pair_keys.len())
        .sum();

    let mut pair_keys: Vec<u64> = Vec::with_capacity(pair_count.max(1));
    for task_context in &world.task_contexts {
        pair_keys.extend_from_slice(&task_context.pair_keys);
    }

    debug_assert!(pair_keys.len() == pair_count);

    pair_keys.sort_unstable();

    for i in 0..pair_keys.len() {
        let key = pair_keys[i];

        let duplicate = i > 0 && key == pair_keys[i - 1];
        debug_assert!(!duplicate);
        if duplicate {
            continue;
        }

        let shape_id_a = ((key >> (64 - SHAPE_POWER)) & SHAPE_MASK) as i32;
        let shape_id_b = ((key >> (64 - 2 * SHAPE_POWER)) & SHAPE_MASK) as i32;
        let child_index = (key & CHILD_MASK) as i32;

        crate::contact::create_contact(world, shape_id_a, shape_id_b, child_index);
    }

    moved_siblings.clear();
    world.broad_phase.moved_siblings = moved_siblings;

    world.validate_solver_sets();
}
