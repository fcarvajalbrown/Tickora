mod common;

use tickora_solver::aabb::{enlarge_aabb, farthest_point_on_aabb, perimeter, ray_cast_aabb};
use tickora_solver::bitset::BitSet;
use tickora_solver::broad_phase::{BroadPhase, proxy_id, proxy_key, proxy_type};
use tickora_solver::constants::{CHILD_MASK, SHAPE_MASK};
use tickora_solver::dynamic_tree::{
    BoxCastInput, DEFAULT_CATEGORY_BITS, DEFAULT_MASK_BITS, DynamicTree,
};
use tickora_solver::fix;
use tickora_solver::geometry::{RayCastInput, Sphere};
use tickora_solver::hull::BoxHull;
use tickora_solver::id::{BodyId, JointId, ShapeId};
use tickora_solver::math_functions::{
    Aabb, POS_ZERO, Pos, QUAT_IDENTITY, VEC3_ZERO, Vec3, aabb_contains, aabb_inflate,
    aabb_overlaps, add, clamp, dot, max, min, offset_pos, sub, sub_pos,
};
use tickora_solver::real::Real;
use tickora_solver::table::{HashSet, key_hash, shape_pair_key};
use tickora_solver::types::{BodyDef, BodyType, Capacity, ShapeDef, WeldJointDef, WorldDef};
use tickora_solver::world::World;
use tickora_solver::{body, height_field, hull, joint, shape, world};

const PROXY_COUNT: usize = 300;
const EMPTY_FLAGS: u32 = 0xBFFF_FFFF;
const NODE_BYTES: usize = 112;

struct Linear(u32);

impl Linear {
    fn between(&mut self, low: Real, high: Real) -> Real {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        scaled(low, high, i64::from(self.0 >> 8))
    }

    fn point(&mut self, extent: Real) -> Vec3 {
        let x = self.between(-extent, extent);
        let y = self.between(-extent, extent);
        let z = self.between(-extent, extent);
        Vec3 { x, y, z }
    }

    fn bounds(&mut self, extent: Real, size: Real) -> Aabb {
        let center = self.point(extent);
        let x = self.between(fix!(0.1), size);
        let y = self.between(fix!(0.1), size);
        let z = self.between(fix!(0.1), size);
        let half = Vec3 { x, y, z };
        Aabb {
            lower_bound: sub(center, half),
            upper_bound: add(center, half),
        }
    }
}

fn scaled(low: Real, high: Real, bits: i64) -> Real {
    low + Real::from_raw(((high - low).raw() * bits) >> 24)
}

fn cube(low: Real, high: Real) -> Aabb {
    Aabb {
        lower_bound: Vec3::new(low, low, low),
        upper_bound: Vec3::new(high, high, high),
    }
}

fn unit_box_at(x: Real) -> Aabb {
    let center = Vec3::new(x, fix!(0.0), fix!(0.0));
    let half = Vec3::new(fix!(0.5), fix!(0.5), fix!(0.5));
    Aabb {
        lower_bound: sub(center, half),
        upper_bound: add(center, half),
    }
}

fn add_random_boxes(
    tree: &mut DynamicTree,
    random: &mut Linear,
    extent: Real,
    size: Real,
) -> Vec<Aabb> {
    (0..PROXY_COUNT)
        .map(|index| {
            let bounds = random.bounds(extent, size);
            let proxy = tree.create_proxy(bounds, DEFAULT_CATEGORY_BITS, index as u64);
            assert_eq!(proxy, index as i32);
            bounds
        })
        .collect()
}

fn found(tree: &DynamicTree, area: Aabb, mask: u64, all_bits: bool) -> Vec<usize> {
    let mut hits = Vec::new();
    tree.query(area, mask, all_bits, |_, user_data| {
        hits.push(user_data as usize);
        true
    });
    hits.sort_unstable();
    hits
}

fn scanned(boxes: &[Aabb], area: Aabb) -> Vec<usize> {
    (0..boxes.len())
        .filter(|&index| aabb_overlaps(boxes[index], area))
        .collect()
}

#[test]
fn a_tree_of_one_proxy_is_a_leaf_beside_an_empty_node() {
    let mut tree = DynamicTree::new(16);
    let bounds = cube(fix!(-1.0), fix!(1.0));
    let proxy = tree.create_proxy(bounds, DEFAULT_CATEGORY_BITS, 7);
    tree.validate();
    assert_eq!(tree.proxy_count(), 1);
    assert_eq!(tree.height(), 0);
    assert_eq!(tree.area_ratio(), fix!(0.0));
    assert_eq!(tree.user_data(proxy), 7);

    let mut hits = Vec::new();
    let near = cube(fix!(0.5), fix!(2.0));
    let stats = tree.query(near, DEFAULT_MASK_BITS, false, |id, user_data| {
        hits.push((id, user_data));
        true
    });
    assert_eq!(hits, [(proxy, 7)]);
    assert_eq!((stats.node_visits, stats.leaf_visits), (1, 1));
    let far = cube(fix!(4.0), fix!(5.0));
    assert!(found(&tree, far, DEFAULT_MASK_BITS, false).is_empty());

    assert_eq!(tree.rebuild(true), 1);
    tree.validate();
    tree.refit();
    tree.validate();
    assert_eq!(tree.proxy_count(), 1);

    let grown = aabb_inflate(bounds, fix!(1.0));
    tree.enlarge_proxy(proxy, grown);
    assert_eq!(tree.aabb(proxy), grown);
}

#[test]
fn an_empty_node_holds_the_whole_range_turned_inside_out() {
    let mut tree = DynamicTree::new(16);
    let bytes = tree.save_to_bytes().unwrap();
    let mut wanted = Vec::new();
    for bound in [Real::MAX, Real::MIN] {
        for _ in 0..3 {
            wanted.extend_from_slice(&bound.raw().to_le_bytes());
        }
    }
    wanted.extend_from_slice(&EMPTY_FLAGS.to_le_bytes());
    wanted.extend_from_slice(&0i32.to_le_bytes());
    assert_eq!(bytes[NODE_BYTES..NODE_BYTES + 56], wanted[..]);
    assert_eq!(bytes[NODE_BYTES + 56..NODE_BYTES + 112], wanted[..]);

    let everything = cube(Real::MIN, Real::MAX);
    assert!(found(&tree, everything, DEFAULT_MASK_BITS, false).is_empty());
    tree.create_proxy(cube(fix!(0.0), fix!(1.0)), DEFAULT_CATEGORY_BITS, 3);
    assert_eq!(found(&tree, everything, DEFAULT_MASK_BITS, false), [3]);
}

#[test]
fn queries_find_what_a_scan_of_all_boxes_finds() {
    let mut random = Linear(12345);
    let mut tree = DynamicTree::new(16);
    let boxes = add_random_boxes(&mut tree, &mut random, fix!(6.0), fix!(1.5));
    tree.validate();
    assert_eq!(tree.proxy_count(), PROXY_COUNT as i32);

    let mut total = 0;
    for _ in 0..200 {
        let area = random.bounds(fix!(7.0), fix!(3.0));
        let hits = found(&tree, area, DEFAULT_MASK_BITS, false);
        assert_eq!(hits, scanned(&boxes, area));
        total += hits.len();
    }
    assert!(total > 1000);

    let area = cube(fix!(-7.0), fix!(7.0));
    let stats = tree.query(area, DEFAULT_MASK_BITS, false, |_, _| false);
    assert_eq!(stats.leaf_visits, 1);
}

#[test]
fn categories_choose_which_proxies_are_found() {
    let mut random = Linear(99);
    let mut tree = DynamicTree::new(16);
    let mut boxes = Vec::new();
    for index in 0..PROXY_COUNT {
        let bounds = random.bounds(fix!(8.0), fix!(0.6));
        let bits = 1u64 << (index % 3);
        let proxy = tree.create_proxy(bounds, bits, index as u64);
        assert_eq!(tree.category_bits(proxy), bits);
        boxes.push(bounds);
    }

    let area = cube(fix!(-8.0), fix!(8.0));
    for (mask, all_bits) in [(0x1, false), (0x3, false), (0x2, true)] {
        let hits = found(&tree, area, mask, all_bits);
        let mut wanted = scanned(&boxes, area);
        wanted.retain(|index| mask & (1u64 << (index % 3)) != 0);
        assert_eq!(hits, wanted);
        assert!(hits.len() > PROXY_COUNT / 4);
    }
    assert!(found(&tree, area, 0x5, true).is_empty());

    tree.set_category_bits(0, 0x8);
    assert_eq!(tree.category_bits(0), 0x8);
    tree.validate();
    assert_eq!(found(&tree, area, 0x8, false), [0]);
}

#[test]
fn moved_and_grown_proxies_stay_findable() {
    let mut random = Linear(777);
    let mut tree = DynamicTree::new(16);
    let mut boxes = add_random_boxes(&mut tree, &mut random, fix!(6.0), fix!(1.0));
    assert_eq!(tree.rebuild(true), PROXY_COUNT as i32);
    tree.validate();
    assert!(tree.dfs_ordered());

    let mut total = 0;
    for _ in 0..8 {
        for (index, bounds) in boxes.iter_mut().enumerate() {
            if index % 2 == 0 {
                *bounds = random.bounds(fix!(6.0), fix!(1.0));
                tree.move_proxy(index as i32, *bounds);
            } else {
                *bounds = aabb_inflate(*bounds, fix!(0.35));
                tree.enlarge_proxy(index as i32, *bounds);
            }
        }
        assert!(tree.needs_rebuild());
        tree.refit();
        tree.validate();
        tree.rebuild(false);
        tree.validate();
        tree.validate_no_moved();
        assert!(tree.dfs_ordered());
        assert!(!tree.has_tree_moved());

        let root = tree.root_bounds();
        for (index, &bounds) in boxes.iter().enumerate() {
            assert_eq!(tree.aabb(index as i32), bounds);
            assert!(aabb_contains(root, bounds));
            assert_eq!(tree.user_data(index as i32), index as u64);
        }
        let area = random.bounds(fix!(7.0), fix!(3.0));
        let hits = found(&tree, area, DEFAULT_MASK_BITS, false);
        assert_eq!(hits, scanned(&boxes, area));
        total += hits.len();
    }
    assert!(total > 50);
}

#[test]
fn destroyed_proxies_leave_places_for_new_ones() {
    let mut random = Linear(4242);
    let mut tree = DynamicTree::new(16);
    let mut boxes = add_random_boxes(&mut tree, &mut random, fix!(10.0), fix!(0.8));
    let mut proxies: Vec<i32> = (0..PROXY_COUNT as i32).collect();
    for index in (0..PROXY_COUNT).step_by(3) {
        tree.destroy_proxy(proxies[index]);
    }
    tree.validate();
    let nodes = tree.node_end();
    for index in (0..PROXY_COUNT).step_by(3) {
        boxes[index] = random.bounds(fix!(10.0), fix!(0.8));
        proxies[index] = tree.create_proxy(boxes[index], DEFAULT_CATEGORY_BITS, index as u64);
    }
    tree.validate();
    assert_eq!(tree.node_end(), nodes);
    assert_eq!(tree.proxy_count(), PROXY_COUNT as i32);
    for index in 0..PROXY_COUNT {
        assert_eq!(tree.user_data(proxies[index]), index as u64);
        assert_eq!(tree.aabb(proxies[index]), boxes[index]);
    }

    let area = cube(fix!(-10.0), fix!(10.0));
    let hits = found(&tree, area, DEFAULT_MASK_BITS, false);
    assert_eq!(hits, scanned(&boxes, area));
    assert_eq!(hits.len(), PROXY_COUNT);

    for &proxy in &proxies {
        tree.destroy_proxy(proxy);
    }
    tree.validate();
    assert_eq!((tree.proxy_count(), tree.height()), (0, 0));
    assert!(found(&tree, area, DEFAULT_MASK_BITS, false).is_empty());
}

#[test]
fn casts_reach_every_box_they_cross() {
    let mut random = Linear(31337);
    let mut tree = DynamicTree::new(16);
    let boxes = add_random_boxes(&mut tree, &mut random, fix!(6.0), fix!(1.0));
    tree.rebuild(true);
    tree.validate();

    let mut crossings = 0;
    for _ in 0..100 {
        let origin = random.point(fix!(8.0));
        let translation = random.point(fix!(16.0));
        let end = add(origin, translation);

        let ray = RayCastInput {
            origin,
            translation,
            max_fraction: fix!(1.0),
        };
        let mut ray_hits = Vec::new();
        tree.ray_cast(&ray, DEFAULT_MASK_BITS, false, |_, _, user_data| {
            ray_hits.push(user_data as usize);
            fix!(-1.0)
        });
        for (index, &bounds) in boxes.iter().enumerate() {
            let (mut near, mut far) = (fix!(0.0), fix!(1.0));
            if ray_cast_aabb(bounds, origin, end, &mut near, &mut far) {
                assert!(ray_hits.contains(&index));
                crossings += 1;
            }
        }
        let segment = Aabb {
            lower_bound: min(origin, end),
            upper_bound: max(origin, end),
        };
        for &index in &ray_hits {
            assert!(aabb_overlaps(boxes[index], segment));
        }

        let cast = BoxCastInput {
            box_: Aabb {
                lower_bound: origin,
                upper_bound: origin,
            },
            translation,
            max_fraction: fix!(1.0),
        };
        let mut box_hits = Vec::new();
        tree.box_cast(&cast, DEFAULT_MASK_BITS, false, |_, _, user_data| {
            box_hits.push(user_data as usize);
            fix!(-1.0)
        });
        for index in &ray_hits {
            assert!(box_hits.contains(index));
        }
    }
    assert!(crossings > 100);
}

fn row_of_four() -> DynamicTree {
    let mut tree = DynamicTree::new(16);
    for index in 0..4 {
        let bounds = unit_box_at(Real::from_int(10 * index));
        tree.create_proxy(bounds, 1 << index, index as u64);
    }
    tree.rebuild(true);
    tree
}

fn sweep(from: Real, to: Real) -> (Vec3, Vec3) {
    let origin = Vec3::new(from, fix!(0.0), fix!(0.0));
    (origin, Vec3::new(to - from, fix!(0.0), fix!(0.0)))
}

#[test]
fn casts_go_to_the_near_half_of_the_tree_first() {
    let tree = row_of_four();
    for (from, to, first) in [
        (fix!(-8.0), fix!(40.0), [0, 1]),
        (fix!(38.0), fix!(-10.0), [2, 3]),
    ] {
        let (origin, translation) = sweep(from, to);
        let ray = RayCastInput {
            origin,
            translation,
            max_fraction: fix!(1.0),
        };
        let mut order = Vec::new();
        tree.ray_cast(&ray, DEFAULT_MASK_BITS, false, |_, _, user_data| {
            order.push(user_data);
            fix!(-1.0)
        });
        assert_eq!(order.len(), 4);
        assert!(first.iter().all(|index| order[..2].contains(index)));

        let cast = BoxCastInput {
            box_: Aabb {
                lower_bound: origin,
                upper_bound: origin,
            },
            translation,
            max_fraction: fix!(1.0),
        };
        let mut box_order = Vec::new();
        tree.box_cast(&cast, DEFAULT_MASK_BITS, false, |_, _, user_data| {
            box_order.push(user_data);
            fix!(-1.0)
        });
        assert_eq!(box_order, order);
    }
}

#[test]
fn a_hit_shortens_a_cast_and_zero_ends_it() {
    let tree = row_of_four();
    let (origin, translation) = sweep(fix!(-10.0), fix!(30.0));
    let ray = RayCastInput {
        origin,
        translation,
        max_fraction: fix!(1.0),
    };
    let cast = BoxCastInput {
        box_: Aabb {
            lower_bound: origin,
            upper_bound: origin,
        },
        translation,
        max_fraction: fix!(1.0),
    };

    let mut lengths = Vec::new();
    let stats = tree.ray_cast(&ray, DEFAULT_MASK_BITS, false, |input, _, _| {
        lengths.push(input.max_fraction);
        fix!(0.5)
    });
    assert_eq!(lengths, [fix!(1.0), fix!(0.5)]);
    assert_eq!((stats.node_visits, stats.leaf_visits), (3, 2));

    lengths.clear();
    let stats = tree.box_cast(&cast, DEFAULT_MASK_BITS, false, |input, _, _| {
        lengths.push(input.max_fraction);
        fix!(0.5)
    });
    assert_eq!(lengths, [fix!(1.0), fix!(0.5)]);
    assert_eq!((stats.node_visits, stats.leaf_visits), (3, 2));

    let ended = tree.ray_cast(&ray, DEFAULT_MASK_BITS, false, |_, _, _| fix!(0.0));
    assert_eq!(ended.leaf_visits, 1);
    let ended = tree.box_cast(&cast, DEFAULT_MASK_BITS, false, |_, _, _| fix!(0.0));
    assert_eq!(ended.leaf_visits, 1);

    let mut chosen = Vec::new();
    tree.ray_cast(&ray, 0x4, false, |_, id, _| {
        chosen.push(id);
        fix!(1.0)
    });
    tree.box_cast(&cast, 0x2, false, |_, id, _| {
        chosen.push(id);
        fix!(1.0)
    });
    assert_eq!(chosen, [2, 1]);
}

#[test]
fn a_box_cast_counts_the_size_of_the_box() {
    let tree = row_of_four();
    let hits_of = |height: Real, half: Real| {
        let center = Vec3::new(fix!(-5.0), height, fix!(0.0));
        let half = Vec3::new(half, half, half);
        let cast = BoxCastInput {
            box_: Aabb {
                lower_bound: sub(center, half),
                upper_bound: add(center, half),
            },
            translation: Vec3::new(fix!(20.0), fix!(0.0), fix!(0.0)),
            max_fraction: fix!(1.0),
        };
        let mut hits = Vec::new();
        tree.box_cast(&cast, DEFAULT_MASK_BITS, false, |_, id, _| {
            hits.push(id);
            fix!(-1.0)
        });
        hits.sort_unstable();
        hits
    };
    for height in [fix!(1.5), fix!(-1.5)] {
        assert!(hits_of(height, fix!(0.5)).is_empty());
        assert_eq!(hits_of(height, fix!(1.25)), [0, 1]);
    }
}

fn square_distance_to_box(point: Vec3, bounds: Aabb) -> Real {
    let away = sub(point, clamp(point, bounds.lower_bound, bounds.upper_bound));
    dot(away, away)
}

#[test]
fn the_closest_query_finds_the_least_distance() {
    let mut random = Linear(5150);
    let mut tree = DynamicTree::new(16);
    let boxes = add_random_boxes(&mut tree, &mut random, fix!(6.0), fix!(0.9));
    let mut visits = 0;
    for _ in 0..100 {
        let point = random.point(fix!(8.0));
        let least = boxes
            .iter()
            .map(|&bounds| square_distance_to_box(point, bounds))
            .min()
            .unwrap();
        let mut distance = Real::MAX;
        let stats = tree.query_closest(
            point,
            DEFAULT_MASK_BITS,
            false,
            |best, id, user_data| {
                assert_eq!(user_data, id as u64);
                square_distance_to_box(point, boxes[id as usize]).min(best)
            },
            &mut distance,
        );
        assert_eq!(distance, least);
        visits += stats.leaf_visits;
    }
    assert!(visits < 100 * PROXY_COUNT as i32 / 10);

    let mut distance = Real::MAX;
    let stats = tree.query_closest(VEC3_ZERO, 0, false, |_, _, _| fix!(0.0), &mut distance);
    assert_eq!((distance, stats.leaf_visits), (Real::MAX, 0));
}

#[test]
fn the_closest_query_starts_at_the_nearest_box() {
    let tree = row_of_four();
    for index in 0..4 {
        let point = Vec3::new(Real::from_int(10 * index), fix!(0.0), fix!(0.0));
        let mut called = Vec::new();
        let mut distance = Real::MAX;
        tree.query_closest(
            point,
            DEFAULT_MASK_BITS,
            false,
            |_, id, _| {
                called.push(i64::from(id));
                fix!(0.0)
            },
            &mut distance,
        );
        assert_eq!(called, [index]);
    }
}

#[test]
fn a_saved_tree_comes_back_whole() {
    let mut random = Linear(4242);
    let mut tree = DynamicTree::new(16);
    add_random_boxes(&mut tree, &mut random, fix!(6.0), fix!(1.0));
    for proxy in (0..PROXY_COUNT as i32).step_by(37) {
        tree.destroy_proxy(proxy);
    }
    tree.rebuild(true);
    tree.validate();

    let path = std::env::temp_dir().join(format!("tickora_tree_{}.dat", std::process::id()));
    let path = path.to_str().unwrap();
    tree.save(path);
    let mut loaded = DynamicTree::load(path, fix!(1.0));
    let mut doubled = DynamicTree::load(path, fix!(2.0));
    std::fs::remove_file(path).unwrap();

    assert_eq!(loaded.node_end(), tree.node_end());
    assert_eq!(loaded.node_capacity(), tree.node_end());
    assert_eq!(loaded.proxy_count(), tree.proxy_count());
    assert_eq!(loaded.save_to_bytes(), tree.save_to_bytes());
    loaded.validate();
    doubled.validate();
    let bounds = tree.aabb(1);
    let wanted = Aabb {
        lower_bound: add(bounds.lower_bound, bounds.lower_bound),
        upper_bound: add(bounds.upper_bound, bounds.upper_bound),
    };
    assert_eq!(doubled.aabb(1), wanted);

    let area = random.bounds(fix!(6.0), fix!(1.0));
    assert_eq!(loaded.create_proxy(area, DEFAULT_CATEGORY_BITS, 900), 296);
    loaded.validate();

    doubled.destroy();
    doubled.save(path);
    assert!(!std::path::Path::new(path).exists());
    let missing = DynamicTree::load(path, fix!(1.0));
    assert_eq!((missing.version(), missing.node_capacity()), (0, 0));

    let mut bytes = tree.save_to_bytes().unwrap();
    let cut = DynamicTree::load_from_bytes(&bytes[..bytes.len() - 1], fix!(1.0));
    assert_eq!(cut.node_capacity(), 0);
    bytes[0] ^= 1;
    let other_version = DynamicTree::load_from_bytes(&bytes, fix!(1.0));
    assert_eq!(other_version.node_capacity(), 0);
}

#[test]
fn a_tree_grows_by_half_and_counts_its_bytes() {
    let mut tree = DynamicTree::new(1);
    assert_eq!((tree.node_capacity(), tree.proxy_capacity()), (32, 16));
    assert_eq!(tree.byte_count(), 2416);
    assert_eq!(tree.rebuild(true), 0);
    tree.create_proxy(unit_box_at(fix!(0.0)), DEFAULT_CATEGORY_BITS, 0);
    tree.rebuild(true);
    assert_eq!(tree.byte_count(), 2416 + 1792 + 136);
    for index in 1..17 {
        let bounds = unit_box_at(Real::from_int(index));
        tree.create_proxy(bounds, DEFAULT_CATEGORY_BITS, index as u64);
    }
    tree.validate();
    assert_eq!((tree.node_capacity(), tree.proxy_capacity()), (48, 24));
}

#[test]
fn a_rebuild_visits_only_what_moved() {
    let mut tree = DynamicTree::new(16);
    for index in 0..64 {
        let bounds = unit_box_at(Real::from_int(4 * index));
        tree.create_proxy_internal(bounds, DEFAULT_CATEGORY_BITS, index as u64, true);
    }
    assert_eq!(tree.rebuild(true), 64);
    assert!(tree.has_tree_moved());
    tree.clear_moved();
    tree.validate_no_moved();
    assert_eq!(tree.rebuild(false), 0);
    assert_eq!(tree.height(), 6);

    let grown = aabb_inflate(unit_box_at(fix!(0.0)), fix!(0.25));
    tree.mark_proxy_moved(0, grown);
    let mut moved = [0; 4];
    assert_eq!(tree.gather_moved_proxies(&mut moved), 1);
    assert_eq!(moved[0], 0);
    assert_eq!(tree.root_bounds().lower_bound.x, fix!(-0.5));
    tree.refit();
    assert_eq!(tree.root_bounds().lower_bound.x, fix!(-0.75));
    assert_eq!(tree.rebuild(false), 7);
    tree.validate_no_moved();

    tree.mark_proxy_moved_serial(5);
    assert!(tree.has_tree_moved());
    assert_eq!(tree.rebuild(false), 7);
    assert_eq!(found(&tree, cube(fix!(-1.0), fix!(5.0)), 1, false), [0, 1]);
}

#[test]
fn a_tree_knows_when_a_child_comes_before_its_parent() {
    let mut random = Linear(777);
    let mut tree = DynamicTree::new(16);
    let mut ordered = 0;
    for index in 0..PROXY_COUNT as u64 {
        let bounds = random.bounds(fix!(6.0), fix!(1.0));
        tree.create_proxy(bounds, DEFAULT_CATEGORY_BITS, index);
        let nodes = tree.node_views();
        let is_ordered = (0i32..)
            .zip(&nodes)
            .all(|(place, node)| node.is_leaf || place < node.left_child);
        assert!(is_ordered || !tree.dfs_ordered());
        ordered += i32::from(is_ordered);
        tree.rebuild(true);
    }
    assert!((10..PROXY_COUNT as i32 - 10).contains(&ordered));
}

#[test]
fn every_build_gives_the_same_tree() {
    let mut random = Linear(777);
    let mut tree = DynamicTree::new(16);
    add_random_boxes(&mut tree, &mut random, fix!(6.0), fix!(1.0));
    let mut digests = vec![digest(&tree)];
    tree.rebuild(true);
    digests.push(digest(&tree));
    for proxy in (0..PROXY_COUNT as i32).step_by(5) {
        tree.move_proxy(proxy, random.bounds(fix!(6.0), fix!(1.0)));
        let grown = aabb_inflate(tree.aabb(proxy + 1), fix!(0.35));
        tree.enlarge_proxy(proxy + 1, grown);
        tree.destroy_proxy(proxy + 2);
    }
    digests.push(digest(&tree));
    tree.rebuild(false);
    digests.push(digest(&tree));
    let wanted = [
        0xE5B3_0B3D_AF75_E4CF,
        0xFBAE_044D_C332_F130,
        0x285B_12A6_9692_863A,
        0xFAAB_3095_622E_7078,
    ];
    assert_eq!(digests, wanted);
}

fn digest(tree: &DynamicTree) -> u64 {
    let bytes = tree.save_to_bytes().unwrap();
    bytes.iter().fold(0xCBF2_9CE4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3)
    })
}

#[test]
fn a_perimeter_rounds_each_side_by_itself() {
    let sides = |raw: i64| cube(Real::ZERO, Real::from_raw(raw));
    assert_eq!(perimeter(sides(181)), Real::ZERO);
    assert_eq!(perimeter(sides(182)), Real::from_raw(6));
    let bounds = Aabb {
        lower_bound: Vec3::new(fix!(-1.0), fix!(0.0), fix!(2.0)),
        upper_bound: Vec3::new(fix!(1.0), fix!(3.0), fix!(7.0)),
    };
    assert_eq!(perimeter(bounds), fix!(62.0));
}

#[test]
fn a_box_grows_only_where_the_other_sticks_out() {
    let start = cube(fix!(-1.0), fix!(1.0));
    let mut same = start;
    assert!(!enlarge_aabb(&mut same, start));
    assert!(!enlarge_aabb(&mut same, cube(fix!(-0.5), fix!(0.5))));
    assert_eq!(same, start);
    let step = |axis: usize| {
        let amount = |index: usize| if index == axis { fix!(1.0) } else { fix!(0.0) };
        Vec3::new(amount(0), amount(1), amount(2))
    };
    for axis in 0..3 {
        let mut below = start;
        below.lower_bound = sub(below.lower_bound, step(axis));
        let mut above = start;
        above.upper_bound = add(above.upper_bound, step(axis));
        for wanted in [below, above] {
            let mut grown = start;
            assert!(enlarge_aabb(&mut grown, wanted));
            assert_eq!(grown, wanted);
        }
    }
}

#[test]
fn the_farthest_corner_is_across_from_the_point() {
    let bounds = cube(fix!(0.0), fix!(2.0));
    let point = Vec3::new(fix!(1.5), fix!(1.0), fix!(-4.0));
    let wanted = Vec3::new(fix!(0.0), fix!(2.0), fix!(2.0));
    assert_eq!(farthest_point_on_aabb(bounds, point), wanted);
}

#[test]
fn a_ray_enters_and_leaves_a_box_at_exact_fractions() {
    let bounds = cube(fix!(-1.0), fix!(1.0));
    let along = |axis: usize, distance: Real, aside: Real| {
        let mut parts = [aside; 3];
        parts[axis] = distance;
        Vec3::new(parts[0], parts[1], parts[2])
    };
    let cast = |from: Vec3, to: Vec3| {
        let (mut near, mut far) = (fix!(9.0), fix!(9.0));
        ray_cast_aabb(bounds, from, to, &mut near, &mut far).then_some((near, far))
    };
    let zero = fix!(0.0);
    for axis in 0..3 {
        let from = along(axis, fix!(-2.0), zero);
        let to = along(axis, fix!(2.0), zero);
        assert_eq!(cast(from, to), Some((fix!(0.25), fix!(0.75))));
        assert_eq!(cast(to, from), Some((fix!(0.25), fix!(0.75))));
        assert_eq!(cast(VEC3_ZERO, to), Some((zero, fix!(0.5))));
        assert_eq!(cast(to, along(axis, fix!(4.0), zero)), None);
        assert_eq!(cast(along(axis, fix!(-4.0), zero), from), None);
        let beside = along(axis, fix!(-2.0), fix!(1.5));
        assert_eq!(cast(beside, along(axis, fix!(2.0), fix!(1.5))), None);
    }
    assert_eq!(cast(VEC3_ZERO, VEC3_ZERO), Some((zero, zero)));
    let outside = Vec3::new(fix!(2.0), zero, zero);
    assert_eq!(cast(outside, outside), None);
}

#[test]
fn a_shape_pair_has_one_key_in_either_order() {
    assert_eq!(shape_pair_key(3, 5, 7), 3 << 42 | 5 << 20 | 7);
    assert_eq!(shape_pair_key(5, 3, 7), shape_pair_key(3, 5, 7));
    let last = SHAPE_MASK as i32;
    let key = shape_pair_key(last, last - 1, CHILD_MASK as i32);
    assert_eq!(key, !(1 << 42));
    assert_eq!(key_hash(1), 0x34C2_CB2C);
}

#[test]
fn a_set_keeps_all_pairs_of_317_shapes() {
    const SPAN: i32 = 317;
    let pairs = || (0..SPAN).flat_map(|a| (a + 1..SPAN).map(move |b| (a, b)));
    let mut set = HashSet::new(16);
    for (a, b) in pairs() {
        assert!(!set.add_key(shape_pair_key(a, b, 0)));
    }
    let count = SPAN * (SPAN - 1) / 2;
    assert_eq!(set.count(), count);
    assert_eq!((set.capacity(), set.bytes()), (131072, 131072 * 16));
    assert!(set.add_key(shape_pair_key(0, 1, 0)));

    for (a, b) in pairs().filter(|(a, b)| *b == a + 1) {
        assert!(set.remove_key(shape_pair_key(a, b, 0)));
        assert!(!set.remove_key(shape_pair_key(a, b, 0)));
    }
    assert_eq!(set.count(), count - (SPAN - 1));
    for (a, b) in pairs() {
        let key = shape_pair_key(b, a, 0);
        assert_eq!(set.contains_key(key), b != a + 1);
        assert_eq!(set.contains_hashed_key(key, key_hash(key)), b != a + 1);
    }
    for (a, b) in pairs() {
        set.remove_key(shape_pair_key(a, b, 0));
    }
    assert_eq!(set.count(), 0);
}

#[test]
fn a_small_set_closes_the_gaps_that_removal_leaves() {
    let mut set = HashSet::new(16);
    let mut wanted = std::collections::BTreeSet::new();
    let mut seed = common::SEED;
    for _ in 0..20000 {
        let key = 1 + common::xorshift(&mut seed) % 40;
        if wanted.len() < 8 && !wanted.contains(&key) {
            assert!(!set.add_key(key));
            wanted.insert(key);
        } else {
            assert_eq!(set.remove_key(key), wanted.remove(&key));
        }
        assert_eq!(set.capacity(), 16);
        for key in 1..=40 {
            assert_eq!(set.contains_key(key), wanted.contains(&key));
        }
    }
    set.clear();
    assert_eq!((set.count(), set.capacity()), (0, 16));
    assert!((1..=40).all(|key| !set.contains_key(key)));
    for (key, capacity) in (1..=9).zip([16, 16, 16, 16, 16, 16, 16, 16, 32]) {
        set.add_key(key);
        assert_eq!(set.capacity(), capacity);
    }
    assert_eq!(HashSet::new(17).capacity(), 32);
    set.destroy();
    assert_eq!(set.capacity(), 0);
}

#[test]
fn a_bit_set_remembers_the_bits_that_were_set() {
    const COUNT: u32 = 169;
    let mut set = BitSet::new(COUNT);
    assert_eq!((set.block_count(), set.bytes()), (0, 24));
    set.set_bit_count_and_clear(COUNT);
    let mut wanted = [false; COUNT as usize];
    let (mut a, mut b) = (0, 1);
    while b < COUNT {
        for bit in [a, b] {
            set.set_bit(bit);
            wanted[bit as usize] = true;
        }
        (a, b) = (b, a + b);
    }
    for bit in 0..COUNT {
        assert_eq!(set.get_bit(bit), wanted[bit as usize]);
    }
    assert_eq!(set.count_set_bits(), 12);

    let mut other = BitSet::new(COUNT);
    other.set_bit_count_and_clear(COUNT);
    other.set_bit(64);
    set.in_place_union(&other);
    assert_eq!(set.block(1), 1 | 1 << 25);
    set.clear_bit(64);
    set.clear_bit(5000);
    assert_eq!(set.block(1), 1 << 25);
    assert!(!set.get_bit(5000));

    set.set_bit_grow(5 * 64 + 3);
    assert_eq!((set.block_count(), set.bytes()), (6, 72));
    assert!(set.get_bit(5 * 64 + 3) && set.get_bit(144) && !set.get_bit(4 * 64));
    set.set_bit_count_and_clear(1000);
    assert_eq!((set.block_count(), set.bytes()), (16, 24 * 8));
    assert_eq!(set.count_set_bits(), 0);
    set.destroy();
    assert_eq!((set.block_count(), set.bytes()), (0, 0));
}

#[test]
fn vectors_do_what_the_arrays_of_the_source_do() {
    let mut values: Vec<i16> = Vec::with_capacity(100);
    values.extend(0..100);
    let mut sum = 0;
    while !values.is_empty() {
        sum += i32::from(values.swap_remove(0));
    }
    assert_eq!(sum, 4950);
    let mut values: Vec<i32> = (0..10).collect();
    assert_eq!(std::iter::from_fn(|| values.pop()).sum::<i32>(), 45);
}

#[test]
fn a_proxy_key_holds_the_body_type_and_the_number() {
    for kind in [BodyType::Static, BodyType::Kinematic, BodyType::Dynamic] {
        for number in [0, 1, 7, 100] {
            let key = proxy_key(number, kind);
            assert_eq!((proxy_type(key), proxy_id(key)), (kind, number));
        }
    }
}

#[test]
fn only_static_proxies_start_without_a_mark() {
    let mut pairs = BroadPhase::new(&Capacity::default());
    let (still, moving) = (BodyType::Static as usize, BodyType::Dynamic as usize);
    let add = |pairs: &mut BroadPhase, kind, x, shape, forced| {
        pairs.create_proxy(kind, unit_box_at(x), DEFAULT_CATEGORY_BITS, shape, forced)
    };

    let quiet = add(&mut pairs, BodyType::Static, fix!(0.0), 10, false);
    assert!(!pairs.trees[still].has_tree_moved());
    let body = add(&mut pairs, BodyType::Dynamic, fix!(0.75), 20, false);
    assert!(pairs.trees[moving].has_tree_moved());
    let forced = add(&mut pairs, BodyType::Static, fix!(-2.0), 11, true);
    let shapes = [quiet, body, forced].map(|key| pairs.shape_index(key));
    assert_eq!(shapes, [10, 20, 11]);
    let mut moved = [0; 4];
    assert_eq!(pairs.trees[still].gather_moved_proxies(&mut moved), 1);
    assert_eq!(moved[0], proxy_id(forced));

    assert!(pairs.test_overlap(quiet, body));
    pairs.trees[moving].rebuild(false);
    pairs.trees[still].clear_moved();
    pairs.validate_no_moved();
    pairs.move_proxy(body, unit_box_at(fix!(10.0)));
    assert!(!pairs.test_overlap(quiet, body));
    assert!(pairs.trees[moving].has_tree_moved());

    pairs.trees[moving].rebuild(false);
    let wide = aabb_inflate(unit_box_at(fix!(10.0)), fix!(9.0));
    pairs.mark_proxy_moved(body, wide);
    pairs.mark_proxy_moved_serial(quiet);
    assert!(pairs.test_overlap(quiet, body));
    assert_eq!(pairs.trees[still].gather_moved_proxies(&mut moved), 1);
    assert_eq!(moved[0], proxy_id(quiet));
    pairs.validate();

    pairs.destroy_proxy(body);
    assert!(!pairs.trees[moving].has_tree_moved());
    assert_eq!(pairs.trees[moving].proxy_count(), 0);
}

fn still_world(enable_sleep: bool) -> World {
    World::new(&WorldDef {
        gravity: VEC3_ZERO,
        enable_sleep,
        ..WorldDef::default()
    })
}

fn body_at(world: &mut World, type_: BodyType, position: Pos) -> BodyId {
    common::scene::add_body(world, type_, position)
}

fn ball(radius: Real) -> Sphere {
    Sphere {
        center: VEC3_ZERO,
        radius,
    }
}

#[test]
fn new_contacts_follow_the_order_of_the_shapes() {
    let mut world = still_world(true);
    let mut seed = common::SEED;
    for _ in 0..80 {
        let mut part = || Real::from_raw(common::random_raw(&mut seed, -(3 << 16), 3 << 16));
        let place = Pos {
            x: part(),
            y: part(),
            z: part(),
        };
        let id = body_at(&mut world, BodyType::Dynamic, place);
        shape::create_sphere_shape(&mut world, id, &ShapeDef::default(), &ball(fix!(0.5)));
    }
    world.step(fix!(0.0), 1);
    let keys: Vec<u64> = world
        .contacts
        .iter()
        .map(|contact| shape_pair_key(contact.shape_id_a, contact.shape_id_b, 0))
        .collect();
    assert!(keys.len() > 100);
    assert!(keys.is_sorted());
    assert_eq!(keys.len() as i32, world.broad_phase.pair_set.count());
    check_pair_set(&world);
}

fn refuse_the_second_shape(_: &World, a: ShapeId, b: ShapeId, wanted: u64) -> bool {
    assert!(a.index1 < b.index1);
    assert_eq!(wanted, 41);
    a.index1 != 2 && b.index1 != 2
}

#[test]
fn filters_and_sensors_keep_pairs_out() {
    let mut world = still_world(true);
    world::world_set_custom_filter_callback(&mut world, Some(refuse_the_second_shape), 41);
    let id = body_at(&mut world, BodyType::Dynamic, POS_ZERO);
    let asked = ShapeDef {
        enable_custom_filtering: true,
        ..ShapeDef::default()
    };
    let sensor = ShapeDef {
        is_sensor: true,
        ..ShapeDef::default()
    };
    let mut other_kind = ShapeDef::default();
    other_kind.filter.category_bits = 2;
    other_kind.filter.mask_bits = 2;
    for def in [&asked, &asked, &sensor, &other_kind] {
        shape::create_sphere_shape(&mut world, id, def, &ball(fix!(0.5)));
    }
    let other = body_at(&mut world, BodyType::Dynamic, POS_ZERO);
    let mut last = ShapeDef::default();
    last.filter.category_bits = 1;
    shape::create_sphere_shape(&mut world, other, &last, &ball(fix!(0.5)));
    world.step(fix!(0.0), 1);
    let pairs = &world.broad_phase.pair_set;
    assert_eq!(pairs.count(), 1);
    assert!(pairs.contains_key(shape_pair_key(0, 4, 0)));
}

fn check_pair_set(world: &World) {
    let is_live = |index: usize| {
        let shape = &world.shapes[index];
        shape.id != -1 && shape.proxy_key != -1 && shape.sensor_index == -1
    };
    let live: Vec<usize> = (0..world.shapes.len()).filter(|&i| is_live(i)).collect();
    for (place, &i) in live.iter().enumerate() {
        let a = &world.shapes[i];
        for &j in &live[place + 1..] {
            let b = &world.shapes[j];
            if a.body_id == b.body_id {
                continue;
            }
            let expected = shape::should_shapes_collide(a.filter, b.filter)
                && body::should_bodies_collide(world, a.body_id, b.body_id)
                && aabb_overlaps(world.fat_aabbs[i], world.fat_aabbs[j]);
            let key = shape_pair_key(i as i32, j as i32, 0);
            let actual = world.broad_phase.pair_set.contains_key(key);
            if world.enable_sleep && actual && !expected {
                continue;
            }
            assert_eq!(expected, actual, "shapes {i} and {j}");
        }
    }
}

const SLOT_COUNT: usize = 64;
const CLUTTER_COUNT: usize = 60;
const TILE_COUNT: i64 = 9;
const SWARM_ORIGIN: Pos = Pos {
    x: fix!(-1900.0),
    y: fix!(0.0),
    z: fix!(1330.0),
};
const SWARM_EXTENT: Real = fix!(12.0);

struct Swarm {
    world: World,
    seed: u32,
    slots: [Option<BodyId>; SLOT_COUNT],
    clutter: Vec<BodyId>,
    joints: Vec<JointId>,
    hull: BoxHull,
}

impl Swarm {
    fn next(&mut self) -> u32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed
    }

    fn below(&mut self, count: u32) -> usize {
        (self.next() % count) as usize
    }

    fn between(&mut self, low: Real, high: Real) -> Real {
        scaled(low, high, i64::from(self.next() & 0xFF_FFFF))
    }

    fn offset(&mut self, extent: Real) -> Vec3 {
        let x = self.between(-extent, extent);
        let y = self.between(-extent, extent);
        let z = self.between(-extent, extent);
        Vec3 { x, y, z }
    }

    fn place(&mut self) -> Pos {
        offset_pos(SWARM_ORIGIN, self.offset(SWARM_EXTENT))
    }

    fn velocity(&mut self) -> Vec3 {
        let is_fast = self.below(4) == 0;
        self.offset(if is_fast { fix!(40.0) } else { fix!(12.0) })
    }

    fn add_tiles(&mut self) {
        let scale = Vec3::new(fix!(16.0), fix!(1.0), fix!(16.0));
        let tile = height_field::create_grid(65, 65, scale, false);
        for index in 0..TILE_COUNT {
            let place = Pos {
                x: Real::from_int(-3072 + 1024 * (index % 3)),
                y: fix!(-30.0),
                z: Real::from_int(1024 * (index / 3)),
            };
            let id = body_at(&mut self.world, BodyType::Static, place);
            let def = ShapeDef {
                enable_speculative_contact: false,
                ..ShapeDef::default()
            };
            shape::create_height_field_shape(&mut self.world, id, &def, &tile);
        }
    }

    fn add_clutter(&mut self) {
        let scale = Vec3::new(fix!(2.0), fix!(1.0), fix!(2.0));
        let grid = height_field::create_grid(5, 5, scale, false);
        let slab = hull::make_box_hull(fix!(3.0), fix!(0.5), fix!(3.0));
        for index in 0..CLUTTER_COUNT {
            let place = self.place();
            let id = body_at(&mut self.world, BodyType::Static, place);
            self.clutter.push(id);
            let def = ShapeDef {
                invoke_contact_creation: index % 4 == 0,
                enable_speculative_contact: index % 2 == 0,
                ..ShapeDef::default()
            };
            if index % 3 == 0 {
                shape::create_height_field_shape(&mut self.world, id, &def, &grid);
            } else {
                shape::create_hull_shape(&mut self.world, id, &def, &slab.base);
            }
        }
    }

    fn fill_slot(&mut self, slot: usize) {
        let type_ = if self.below(10) == 0 {
            BodyType::Kinematic
        } else {
            BodyType::Dynamic
        };
        let position = self.place();
        let linear_velocity = self.velocity();
        let is_bullet = self.below(3) == 0;
        let def = BodyDef {
            type_,
            position,
            linear_velocity,
            is_bullet,
            gravity_scale: fix!(0.0),
            ..BodyDef::default()
        };
        let id = body::create_body(&mut self.world, &def);

        let mut def = ShapeDef::default();
        def.filter.category_bits = 1 << self.below(3);
        def.filter.mask_bits = if self.below(4) == 0 {
            0x5
        } else {
            DEFAULT_MASK_BITS
        };
        for _ in 0..1 + self.below(2) {
            if self.below(2) == 0 {
                let x = self.between(fix!(-1.0), fix!(1.0));
                let radius = self.between(fix!(0.2), fix!(1.5));
                let sphere = Sphere {
                    center: Vec3::new(x, fix!(0.0), fix!(0.0)),
                    radius,
                };
                shape::create_sphere_shape(&mut self.world, id, &def, &sphere);
            } else {
                shape::create_hull_shape(&mut self.world, id, &def, &self.hull.base);
            }
        }
        self.slots[slot] = Some(id);
    }

    fn weld_or_toggle(&mut self, slot: usize, id: BodyId) {
        if self.joints.len() < 4 {
            let other_slot = self.below(SLOT_COUNT as u32);
            let Some(other) = self.slots[other_slot] else {
                return;
            };
            let is_dynamic = |id| body::body_get_type(&self.world, id) == BodyType::Dynamic;
            if other_slot != slot && is_dynamic(id) && is_dynamic(other) {
                let mut def = WeldJointDef::default();
                def.base.body_id_a = id;
                def.base.body_id_b = other;
                def.base.collide_connected = false;
                let made = joint::create_weld_joint(&mut self.world, &def);
                self.joints.push(made);
            }
        } else {
            let index = self.below(self.joints.len() as u32);
            let chosen = self.joints[index];
            if joint::joint_is_valid(&self.world, chosen) {
                let collide = self.below(2) == 0;
                joint::joint_set_collide_connected(&mut self.world, chosen, collide);
            }
        }
    }

    fn change_one(&mut self) {
        let slot = self.below(SLOT_COUNT as u32);
        let action = self.below(12);
        let Some(id) = self.slots[slot] else {
            if action < 6 {
                self.fill_slot(slot);
            }
            return;
        };
        match action {
            0 => {
                body::destroy_body(&mut self.world, id);
                self.slots[slot] = None;
            }
            1 | 2 => {
                let place = self.place();
                body::body_set_transform(&mut self.world, id, place, QUAT_IDENTITY);
            }
            3 => {
                let velocity = self.velocity();
                body::body_set_linear_velocity(&mut self.world, id, velocity);
            }
            4 => body::body_disable(&mut self.world, id),
            5 => body::body_enable(&mut self.world, id),
            6 => {
                let is_bullet = self.below(2) == 0;
                body::body_set_bullet(&mut self.world, id, is_bullet);
            }
            7 => {
                let types = [BodyType::Static, BodyType::Kinematic, BodyType::Dynamic];
                let type_ = types[self.below(3)];
                body::body_set_type(&mut self.world, id, type_);
                if type_ != BodyType::Static {
                    let velocity = self.velocity();
                    body::body_set_linear_velocity(&mut self.world, id, velocity);
                }
            }
            8 => self.weld_or_toggle(slot, id),
            9 => {
                let piece = self.below(CLUTTER_COUNT as u32);
                let place = self.place();
                let id = self.clutter[piece];
                body::body_set_transform(&mut self.world, id, place, QUAT_IDENTITY);
            }
            10 => world::world_rebuild_static_tree(&mut self.world),
            _ => {}
        }
    }

    fn drop_dead_joints(&mut self) {
        let mut index = 0;
        while index < self.joints.len() {
            if joint::joint_is_valid(&self.world, self.joints[index]) {
                index += 1;
            } else {
                self.joints.swap_remove(index);
            }
        }
    }

    fn call_back_strays(&mut self) {
        let limit = SWARM_EXTENT + SWARM_EXTENT;
        for slot in 0..SLOT_COUNT {
            let Some(id) = self.slots[slot] else {
                continue;
            };
            if !body::body_is_enabled(&self.world, id) {
                continue;
            }
            let away = sub_pos(body::body_get_position(&self.world, id), SWARM_ORIGIN);
            if away.x.abs() > limit || away.y.abs() > limit || away.z.abs() > limit {
                let place = self.place();
                body::body_set_transform(&mut self.world, id, place, QUAT_IDENTITY);
                let velocity = self.velocity();
                body::body_set_linear_velocity(&mut self.world, id, velocity);
            }
        }
    }
}

fn run_swarm(seed: u32, enable_sleep: bool, ticks: i32) {
    let mut swarm = Swarm {
        world: still_world(enable_sleep),
        seed,
        slots: [None; SLOT_COUNT],
        clutter: Vec::new(),
        joints: Vec::new(),
        hull: hull::make_box_hull(fix!(0.95), fix!(0.6), fix!(2.2)),
    };
    swarm.add_tiles();
    swarm.add_clutter();
    for slot in 0..SLOT_COUNT {
        if swarm.below(4) != 0 {
            swarm.fill_slot(slot);
        }
    }
    let mut most_pairs = 0;
    for _ in 0..ticks {
        for _ in 0..swarm.below(4) {
            swarm.change_one();
        }
        swarm.drop_dead_joints();
        swarm.call_back_strays();
        swarm.world.step(fix!(1.0) / fix!(60.0), 4);
        swarm.world.step(fix!(0.0), 1);
        check_pair_set(&swarm.world);
        most_pairs = most_pairs.max(swarm.world.broad_phase.pair_set.count());
    }
    assert!(most_pairs > 20);
}

#[test]
fn a_swarm_without_sleep_has_exactly_the_pairs_that_overlap() {
    run_swarm(12345, false, 120);
}

#[test]
fn a_swarm_with_sleep_misses_no_pair() {
    run_swarm(12345, true, 120);
}

#[test]
fn long_swarms_have_the_right_pairs() {
    for seed in [12345, 0xC0FFEE, 777] {
        run_swarm(seed, false, 400);
        run_swarm(seed, true, 400);
    }
}

fn contacts_after_a_static_rebuild(is_created_in_place: bool) -> i32 {
    let mut world = still_world(true);
    let above = common::scene::at(fix!(0.0), fix!(1.0), fix!(0.0));
    let sphere = body_at(&mut world, BodyType::Dynamic, above);
    let def = ShapeDef::default();
    shape::create_sphere_shape(&mut world, sphere, &def, &ball(fix!(0.5)));
    let away = common::scene::at(fix!(100.0), fix!(0.0), fix!(0.0));
    let ground = body_at(&mut world, BodyType::Static, away);
    let slab = hull::make_box_hull(fix!(2.0), fix!(0.5), fix!(2.0));
    if !is_created_in_place {
        shape::create_hull_shape(&mut world, ground, &def, &slab.base);
    }
    for _ in 0..3 {
        world.step(fix!(1.0) / fix!(60.0), 4);
    }
    body::body_set_transform(&mut world, ground, POS_ZERO, QUAT_IDENTITY);
    if is_created_in_place {
        let def = ShapeDef {
            invoke_contact_creation: true,
            ..ShapeDef::default()
        };
        shape::create_hull_shape(&mut world, ground, &def, &slab.base);
    }
    world::world_rebuild_static_tree(&mut world);
    world.step(fix!(1.0) / fix!(60.0), 4);
    body::body_get_contact_capacity(&world, sphere)
}

#[test]
fn a_static_rebuild_keeps_the_marks_of_pending_pairs() {
    assert_eq!(contacts_after_a_static_rebuild(false), 1);
    assert_eq!(contacts_after_a_static_rebuild(true), 1);
}

#[test]
fn a_box_as_near_to_both_halves_goes_into_the_second() {
    let mut tree = row_of_four();
    tree.create_proxy(unit_box_at(fix!(15.0)), 1, 4);
    let nodes = tree.node_views();
    let first_half = nodes[0].left_child as usize;
    assert_eq!(nodes[first_half].aabb.upper_bound.x, fix!(10.5));
    assert_eq!(nodes[first_half + 1].aabb.lower_bound.x, fix!(14.5));
}
