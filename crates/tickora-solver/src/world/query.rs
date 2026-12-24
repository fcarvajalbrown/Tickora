use super::World;
use crate::body::get_body_transform_quick;
use crate::distance::{ShapeProxy, make_proxy};
use crate::dynamic_tree::{BoxCastInput, TreeStats};
use crate::geometry::{Capsule, PlaneResult, RayCastInput, ShapeCastInput};
use crate::id::ShapeId;
use crate::math_functions::{
    Aabb, Pos, VEC3_ZERO, Vec3, add, clamp_int, is_valid_aabb, is_valid_position, is_valid_vec3,
    make_aabb, max, min, offset_aabb, offset_pos, sub, to_relative_transform, to_vec3,
};
use crate::real::Real;
use crate::shape::{
    Shape, collide_mover, overlap_shape, ray_cast_shape, shape_cast_shape, should_query_collide,
};
use crate::types::{BODY_TYPE_COUNT, QueryFilter, RayResult};

fn query_shape_id(world: &World, shape: &Shape) -> ShapeId {
    ShapeId {
        index1: shape.id + 1,
        world0: world.world_id,
        generation: shape.generation,
    }
}

pub fn world_overlap_aabb(
    world: &World,
    aabb: Aabb,
    filter: &QueryFilter,
    mut fcn: impl FnMut(ShapeId) -> bool,
) -> TreeStats {
    let mut tree_stats = TreeStats::default();

    debug_assert!(!world.locked);
    if world.locked {
        return tree_stats;
    }

    debug_assert!(is_valid_aabb(aabb));

    for i in 0..BODY_TYPE_COUNT {
        let tree_result =
            world.broad_phase.trees[i].query(aabb, filter.mask_bits, false, |_, user_data| {
                let shape_id = user_data as i32;
                let shape = &world.shapes[shape_id as usize];

                if !should_query_collide(&shape.filter, filter) {
                    return true;
                }

                let id = ShapeId {
                    index1: shape_id + 1,
                    world0: world.world_id,
                    generation: shape.generation,
                };
                fcn(id)
            });

        tree_stats.node_visits += tree_result.node_visits;
        tree_stats.leaf_visits += tree_result.leaf_visits;
    }

    tree_stats
}

pub fn world_overlap_shape(
    world: &World,
    origin: Pos,
    proxy: &ShapeProxy,
    filter: &QueryFilter,
    mut fcn: impl FnMut(ShapeId) -> bool,
) -> TreeStats {
    let mut tree_stats = TreeStats::default();

    debug_assert!(!world.locked);
    if world.locked {
        return tree_stats;
    }

    debug_assert!(is_valid_position(origin));

    let aabb = offset_aabb(
        make_aabb(&proxy.points[..proxy.count as usize], proxy.radius),
        origin,
    );

    for i in 0..BODY_TYPE_COUNT {
        let tree_result =
            world.broad_phase.trees[i].query(aabb, filter.mask_bits, false, |_, user_data| {
                let shape_id = user_data as i32;
                let shape = &world.shapes[shape_id as usize];

                if !should_query_collide(&shape.filter, filter) {
                    return true;
                }

                let body = &world.bodies[shape.body_id as usize];
                let transform =
                    to_relative_transform(get_body_transform_quick(world, body), origin);

                if !overlap_shape(shape, transform, proxy) {
                    return true;
                }

                let id = query_shape_id(world, shape);
                fcn(id)
            });

        tree_stats.node_visits += tree_result.node_visits;
        tree_stats.leaf_visits += tree_result.leaf_visits;
    }

    tree_stats
}

pub fn world_cast_ray(
    world: &World,
    origin: Pos,
    translation: Vec3,
    filter: &QueryFilter,
    mut fcn: impl FnMut(ShapeId, Pos, Vec3, Real, u64, i32, i32) -> Real,
) -> TreeStats {
    cast_ray_impl(
        world,
        origin,
        translation,
        filter,
        |id, point, normal, fraction, mid, tri, child| {
            fcn(id, point, normal, fraction, mid, tri, child)
        },
    )
}

fn cast_ray_impl(
    world: &World,
    origin: Pos,
    translation: Vec3,
    filter: &QueryFilter,
    mut fcn: impl FnMut(ShapeId, Pos, Vec3, Real, u64, i32, i32) -> Real,
) -> TreeStats {
    let mut tree_stats = TreeStats::default();

    debug_assert!(!world.locked);
    if world.locked {
        return tree_stats;
    }

    debug_assert!(is_valid_position(origin));
    debug_assert!(is_valid_vec3(translation));

    let mut input = RayCastInput {
        origin: to_vec3(origin),
        translation,
        max_fraction: fix!(1.0),
    };

    let mut fraction = fix!(1.0);

    for i in 0..BODY_TYPE_COUNT {
        let tree_result = world.broad_phase.trees[i].ray_cast(
            &input,
            filter.mask_bits,
            false,
            |ray_input, _, user_data| {
                let shape_id = user_data as i32;
                let shape = &world.shapes[shape_id as usize];

                if !should_query_collide(&shape.filter, filter) {
                    return ray_input.max_fraction;
                }

                let body = &world.bodies[shape.body_id as usize];
                let body_transform = get_body_transform_quick(world, body);
                let transform = to_relative_transform(body_transform, origin);

                let local_input = RayCastInput {
                    origin: VEC3_ZERO,
                    translation: ray_input.translation,
                    max_fraction: ray_input.max_fraction,
                };
                let output = ray_cast_shape(shape, transform, &local_input);

                if output.hit {
                    debug_assert!(output.fraction <= ray_input.max_fraction);

                    let id = ShapeId {
                        index1: shape_id + 1,
                        world0: world.world_id,
                        generation: shape.generation,
                    };
                    let point = offset_pos(origin, output.point);
                    let material_index =
                        clamp_int(output.material_index, 0, shape.material_count() - 1);
                    let user_material_id =
                        shape.shape_materials()[material_index as usize].user_material_id;

                    let user_fraction = fcn(
                        id,
                        point,
                        output.normal,
                        output.fraction,
                        user_material_id,
                        output.triangle_index,
                        output.child_index,
                    );

                    if (fix!(0.0)..=fix!(1.0)).contains(&user_fraction) {
                        fraction = user_fraction;
                    }

                    return user_fraction;
                }

                ray_input.max_fraction
            },
        );

        tree_stats.node_visits += tree_result.node_visits;
        tree_stats.leaf_visits += tree_result.leaf_visits;

        if fraction == fix!(0.0) {
            break;
        }

        input.max_fraction = fraction;
    }

    tree_stats
}

pub fn world_cast_ray_closest(
    world: &World,
    origin: Pos,
    translation: Vec3,
    filter: &QueryFilter,
) -> RayResult {
    let mut result = RayResult::default();

    debug_assert!(!world.locked);
    if world.locked {
        return result;
    }

    debug_assert!(is_valid_position(origin));
    debug_assert!(is_valid_vec3(translation));

    let stats = cast_ray_impl(
        world,
        origin,
        translation,
        filter,
        |id, point, normal, fraction, user_material_id, triangle_index, child_index| {
            if fraction == fix!(0.0) {
                return -fix!(1.0);
            }

            result.shape_id = id;
            result.point = point;
            result.normal = normal;
            result.fraction = fraction;
            result.user_material_id = user_material_id;
            result.triangle_index = triangle_index;
            result.child_index = child_index;
            result.hit = true;
            fraction
        },
    );

    result.node_visits = stats.node_visits;
    result.leaf_visits = stats.leaf_visits;

    result
}

pub fn world_cast_shape(
    world: &World,
    origin: Pos,
    proxy: &ShapeProxy,
    translation: Vec3,
    filter: &QueryFilter,
    mut fcn: impl FnMut(ShapeId, Pos, Vec3, Real, u64, i32, i32) -> Real,
) -> TreeStats {
    let mut tree_stats = TreeStats::default();

    debug_assert!(!world.locked);
    if world.locked {
        return tree_stats;
    }

    debug_assert!(is_valid_position(origin));
    debug_assert!(is_valid_vec3(translation));

    let cast_input = ShapeCastInput {
        proxy: *proxy,
        translation,
        max_fraction: fix!(1.0),
        can_encroach: false,
    };

    let mut fraction = fix!(1.0);

    let local_box = make_aabb(&proxy.points[..proxy.count as usize], proxy.radius);
    let mut tree_input = BoxCastInput {
        box_: offset_aabb(local_box, origin),
        translation,
        max_fraction: fix!(1.0),
    };

    for i in 0..BODY_TYPE_COUNT {
        let tree_result = world.broad_phase.trees[i].box_cast(
            &tree_input,
            filter.mask_bits,
            false,
            |box_input, _, user_data| {
                let shape_id = user_data as i32;
                let shape = &world.shapes[shape_id as usize];

                if !should_query_collide(&shape.filter, filter) {
                    return box_input.max_fraction;
                }

                let mut local_input = cast_input;
                local_input.max_fraction = box_input.max_fraction;

                let body = &world.bodies[shape.body_id as usize];
                let transform =
                    to_relative_transform(get_body_transform_quick(world, body), origin);

                let output = shape_cast_shape(shape, transform, &local_input);

                if output.hit {
                    let id = ShapeId {
                        index1: shape_id + 1,
                        world0: world.world_id,
                        generation: shape.generation,
                    };
                    let material_index =
                        clamp_int(output.material_index, 0, shape.material_count() - 1);
                    let user_material_id =
                        shape.shape_materials()[material_index as usize].user_material_id;

                    let point = offset_pos(origin, output.point);
                    let user_fraction = fcn(
                        id,
                        point,
                        output.normal,
                        output.fraction,
                        user_material_id,
                        output.triangle_index,
                        output.child_index,
                    );

                    if (fix!(0.0)..=fix!(1.0)).contains(&user_fraction) {
                        fraction = user_fraction;
                    }

                    return user_fraction;
                }

                box_input.max_fraction
            },
        );

        tree_stats.node_visits += tree_result.node_visits;
        tree_stats.leaf_visits += tree_result.leaf_visits;

        if fraction == fix!(0.0) {
            break;
        }

        tree_input.max_fraction = fraction;
    }

    tree_stats
}

pub fn world_collide_mover(
    world: &World,
    origin: Pos,
    mover: &Capsule,
    filter: &QueryFilter,
    mut fcn: impl FnMut(ShapeId, &[PlaneResult]) -> bool,
) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    debug_assert!(is_valid_position(origin));

    let r = Vec3 {
        x: mover.radius,
        y: mover.radius,
        z: mover.radius,
    };

    let rel_box = Aabb {
        lower_bound: sub(min(mover.center1, mover.center2), r),
        upper_bound: add(max(mover.center1, mover.center2), r),
    };
    let aabb = offset_aabb(rel_box, origin);

    for i in 0..BODY_TYPE_COUNT {
        world.broad_phase.trees[i].query(aabb, filter.mask_bits, false, |_, user_data| {
            let shape_id = user_data as i32;
            let shape = &world.shapes[shape_id as usize];

            if !should_query_collide(&shape.filter, filter) {
                return true;
            }

            let body = &world.bodies[shape.body_id as usize];
            let transform = to_relative_transform(get_body_transform_quick(world, body), origin);

            let mut buffer = [PlaneResult::default(); 64];
            let count = collide_mover(&mut buffer, shape, transform, mover);

            if count > 0 {
                let id = query_shape_id(world, shape);
                let planes = &buffer[..count as usize];
                return fcn(id, planes);
            }

            true
        });
    }
}

pub fn world_cast_mover(
    world: &World,
    origin: Pos,
    mover: &Capsule,
    translation: Vec3,
    filter: &QueryFilter,
    mut filter_fcn: Option<&mut dyn FnMut(ShapeId) -> bool>,
) -> Real {
    debug_assert!(is_valid_position(origin));
    debug_assert!(is_valid_vec3(translation));

    debug_assert!(!world.locked);
    if world.locked {
        return fix!(1.0);
    }

    let cast_input = ShapeCastInput {
        proxy: make_proxy(&[mover.center1, mover.center2], mover.radius),
        translation,
        max_fraction: fix!(1.0),
        can_encroach: mover.radius > fix!(0.0),
    };

    let mut fraction = fix!(1.0);

    let centers = [mover.center1, mover.center2];
    let mut tree_input = BoxCastInput {
        box_: offset_aabb(make_aabb(&centers, mover.radius), origin),
        translation,
        max_fraction: fix!(1.0),
    };

    for i in 0..BODY_TYPE_COUNT {
        world.broad_phase.trees[i].box_cast(
            &tree_input,
            filter.mask_bits,
            false,
            |box_input, _, user_data| {
                let shape_id = user_data as i32;
                let shape = &world.shapes[shape_id as usize];

                if !should_query_collide(&shape.filter, filter) {
                    return fraction;
                }

                let id = ShapeId {
                    index1: shape_id + 1,
                    world0: world.world_id,
                    generation: shape.generation,
                };

                let should_collide = if let Some(ref mut fcn) = filter_fcn {
                    fcn(id)
                } else {
                    true
                };
                if !should_collide {
                    return fraction;
                }

                let mut local_input = cast_input;
                local_input.max_fraction = box_input.max_fraction;

                let body = &world.bodies[shape.body_id as usize];
                let transform =
                    to_relative_transform(get_body_transform_quick(world, body), origin);

                let output = shape_cast_shape(shape, transform, &local_input);
                if output.fraction == fix!(0.0) {
                    return fraction;
                }

                fraction = output.fraction;
                output.fraction
            },
        );

        if fraction == fix!(0.0) {
            break;
        }

        tree_input.max_fraction = fraction;
    }

    fraction
}
