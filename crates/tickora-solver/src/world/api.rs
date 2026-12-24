use super::{
    CustomFilterFcn, PreSolveFcn, Profile, World, default_friction_callback,
    default_restitution_callback,
};
use crate::body::{get_body_transform_quick, wake_body};
use crate::constants::GRAPH_COLOR_COUNT;
use crate::distance::{DistanceInput, SimplexCache, make_proxy, shape_distance};
use crate::events::{BodyMoveEvent, ContactEvents, JointEvent, SensorEvents};
use crate::inverse::{inv_mul_mv, inv_mul_sv};
use crate::math_functions::{
    Aabb, Pos, TRANSFORM_IDENTITY, VEC3_ZERO, Vec3, aabb_union, add, clamp_float, cross,
    inv_transform_world_point, is_valid_float, is_valid_position, length_squared, max_int, mul_sv,
    normalize, offset_aabb, rotate_vector, sub,
};
use crate::real::Real;
use crate::shape::{get_shape_centroid, get_shape_projected_area, make_shape_proxy};
use crate::solver_set::{AWAKE_SET, FIRST_SLEEPING_SET, wake_solver_set};
use crate::types::{
    BODY_TYPE_COUNT, BodyType, Capacity, Counters, ExplosionDef, FrictionCallback,
    RestitutionCallback,
};

pub fn world_is_valid(world: &World) -> bool {
    world.in_use
}

pub fn world_get_body_events(world: &World) -> &[BodyMoveEvent] {
    debug_assert!(!world.locked);
    if world.locked {
        return &[];
    }

    &world.body_move_events
}

pub fn world_get_sensor_events(world: &World) -> SensorEvents<'_> {
    debug_assert!(!world.locked);
    if world.locked {
        return SensorEvents {
            begin_events: &[],
            end_events: &[],
        };
    }

    let end_event_array_index = 1 - world.end_event_array_index;

    SensorEvents {
        begin_events: &world.sensor_begin_events,
        end_events: &world.sensor_end_events[end_event_array_index as usize],
    }
}

pub fn world_get_contact_events(world: &World) -> ContactEvents<'_> {
    debug_assert!(!world.locked);
    if world.locked {
        return ContactEvents {
            begin_events: &[],
            end_events: &[],
            hit_events: &[],
        };
    }

    let end_event_array_index = 1 - world.end_event_array_index;

    ContactEvents {
        begin_events: &world.contact_begin_events,
        end_events: &world.contact_end_events[end_event_array_index as usize],
        hit_events: &world.contact_hit_events,
    }
}

pub fn world_get_joint_events(world: &World) -> &[JointEvent] {
    debug_assert!(!world.locked);
    if world.locked {
        return &[];
    }

    &world.joint_events
}

pub fn world_enable_sleeping(world: &mut World, flag: bool) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    if flag == world.enable_sleep {
        return;
    }

    world.enable_sleep = flag;

    if !flag {
        let set_count = world.solver_sets.len() as i32;
        for i in FIRST_SLEEPING_SET..set_count {
            if !world.solver_sets[i as usize].body_sims.is_empty() {
                wake_solver_set(world, i);
            }
        }
    }
}

pub fn world_is_sleeping_enabled(world: &World) -> bool {
    world.enable_sleep
}

pub fn world_enable_warm_starting(world: &mut World, flag: bool) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.enable_warm_starting = flag;
}

pub fn world_is_warm_starting_enabled(world: &World) -> bool {
    world.enable_warm_starting
}

pub fn world_get_awake_body_count(world: &World) -> i32 {
    debug_assert!(!world.locked);
    if world.locked {
        return 0;
    }

    world.solver_sets[AWAKE_SET as usize].body_sims.len() as i32
}

pub fn world_enable_continuous(world: &mut World, flag: bool) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.enable_continuous = flag;
}

pub fn world_is_continuous_enabled(world: &World) -> bool {
    world.enable_continuous
}

pub fn world_enable_speculative(world: &mut World, flag: bool) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.enable_speculative = flag;
}

pub fn world_is_speculative_enabled(world: &World) -> bool {
    world.enable_speculative
}

pub fn world_set_restitution_threshold(world: &mut World, value: Real) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.restitution_threshold = clamp_float(value, fix!(0.0), Real::MAX);
}

pub fn world_get_restitution_threshold(world: &World) -> Real {
    world.restitution_threshold
}

pub fn world_set_restitution_iterations(world: &mut World, iterations: i32) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    let iterations = crate::math_functions::clamp_int(
        iterations,
        0,
        crate::constants::MAX_RESTITUTION_ITERATIONS,
    );
    if iterations == world.restitution_iterations {
        return;
    }

    world.restitution_iterations = iterations;
}

pub fn world_get_restitution_iterations(world: &World) -> i32 {
    world.restitution_iterations
}

pub fn world_enable_restitution_propagation(world: &mut World, flag: bool) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    if flag == world.enable_restitution_propagation {
        return;
    }

    world.enable_restitution_propagation = flag;
}

pub fn world_is_restitution_propagation_enabled(world: &World) -> bool {
    world.enable_restitution_propagation
}

pub fn world_set_hit_event_threshold(world: &mut World, value: Real) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.hit_event_threshold = clamp_float(value, fix!(0.0), Real::MAX);
}

pub fn world_get_hit_event_threshold(world: &World) -> Real {
    world.hit_event_threshold
}

pub fn world_set_contact_tuning(
    world: &mut World,
    hertz: Real,
    damping_ratio: Real,
    contact_speed: Real,
) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.contact_hertz = clamp_float(hertz, fix!(0.0), Real::MAX);
    world.contact_damping_ratio = clamp_float(damping_ratio, fix!(0.0), Real::MAX);
    world.contact_speed = clamp_float(contact_speed, fix!(0.0), Real::MAX);
}

pub fn world_set_contact_recycle_distance(world: &mut World, recycle_distance: Real) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.contact_recycle_distance = clamp_float(recycle_distance, fix!(0.0), Real::MAX);
}

pub fn world_get_contact_recycle_distance(world: &World) -> Real {
    world.contact_recycle_distance
}

pub fn world_set_maximum_linear_speed(world: &mut World, maximum_linear_speed: Real) {
    debug_assert!(is_valid_float(maximum_linear_speed) && maximum_linear_speed > fix!(0.0));

    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.max_linear_speed = maximum_linear_speed;
}

pub fn world_get_maximum_linear_speed(world: &World) -> Real {
    world.max_linear_speed
}

pub fn world_get_profile(world: &World) -> Profile {
    debug_assert!(!world.locked);
    if world.locked {
        return Profile::default();
    }

    world.profile
}

pub fn world_get_counters(world: &World) -> Counters {
    debug_assert!(!world.locked);
    if world.locked {
        return Counters::default();
    }

    let mut s = Counters {
        body_count: world.body_id_pool.id_count(),
        shape_count: world.shape_id_pool.id_count(),
        contact_count: world.contact_id_pool.id_count(),
        joint_count: world.joint_id_pool.id_count(),
        island_count: world.island_id_pool.id_count(),
        sat_call_count: world.sat_call_count,
        sat_cache_hit_count: world.sat_cache_hit_count,
        manifold_counts: world.manifold_counts,
        ..Default::default()
    };

    let static_tree = &world.broad_phase.trees[BodyType::Static as usize];
    s.static_tree_height = static_tree.height();

    let dynamic_tree = &world.broad_phase.trees[BodyType::Dynamic as usize];
    let kinematic_tree = &world.broad_phase.trees[BodyType::Kinematic as usize];
    s.tree_height = max_int(dynamic_tree.height(), kinematic_tree.height());

    for i in 0..world.task_contexts.len() {
        s.recycled_contact_count += world.task_contexts[i].recycled_contact_count;
        s.distance_iterations = max_int(
            s.distance_iterations,
            world.task_contexts[i].distance_iterations,
        );
        s.push_back_iterations = max_int(
            s.push_back_iterations,
            world.task_contexts[i].push_back_iterations,
        );
        s.root_iterations = max_int(s.root_iterations, world.task_contexts[i].root_iterations);
    }

    for i in 0..GRAPH_COLOR_COUNT as usize {
        let color = &world.constraint_graph.colors[i];
        let color_contact_count = (color.convex_contacts.len() + color.contacts.len()) as i32;
        s.color_counts[i] = color_contact_count + color.joint_sims.len() as i32;
        s.awake_contact_count += color_contact_count;
    }
    s.awake_contact_count += world.solver_sets[AWAKE_SET as usize].contact_indices.len() as i32;

    s
}

pub fn world_get_max_capacity(world: &World) -> Capacity {
    debug_assert!(!world.locked);
    if world.locked {
        return Capacity::default();
    }

    world.max_capacity
}

pub fn world_set_user_data(world: &mut World, user_data: u64) {
    world.user_data = user_data;
}

pub fn world_get_user_data(world: &World) -> u64 {
    world.user_data
}

pub fn world_set_friction_callback(world: &mut World, callback: Option<FrictionCallback>) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.friction_callback = Some(callback.unwrap_or(default_friction_callback));
}

pub fn world_set_restitution_callback(world: &mut World, callback: Option<RestitutionCallback>) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.restitution_callback = Some(callback.unwrap_or(default_restitution_callback));
}

pub fn world_set_custom_filter_callback(
    world: &mut World,
    fcn: Option<CustomFilterFcn>,
    context: u64,
) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.custom_filter_fcn = fcn;
    world.custom_filter_context = context;
}

pub fn world_set_pre_solve_callback(world: &mut World, fcn: Option<PreSolveFcn>, context: u64) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.pre_solve_fcn = fcn;
    world.pre_solve_context = context;
}

pub fn world_set_gravity(world: &mut World, gravity: Vec3) {
    world.gravity = gravity;
}

pub fn world_get_gravity(world: &World) -> Vec3 {
    world.gravity
}

pub fn world_rebuild_static_tree(world: &mut World) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.broad_phase.trees[BodyType::Static as usize].rebuild(true);
}

pub fn world_explode(world: &mut World, explosion_def: &ExplosionDef) {
    let mask_bits = explosion_def.mask_bits;
    let position = explosion_def.position;
    let radius = explosion_def.radius;
    let falloff = explosion_def.falloff;
    let impulse_per_area = explosion_def.impulse_per_area;

    debug_assert!(is_valid_position(position));
    debug_assert!(is_valid_float(radius) && radius >= fix!(0.0));
    debug_assert!(is_valid_float(falloff) && falloff >= fix!(0.0));
    debug_assert!(is_valid_float(impulse_per_area));

    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.locked = true;

    let extent = radius + falloff;
    let local_box = Aabb {
        lower_bound: Vec3 {
            x: -extent,
            y: -extent,
            z: -extent,
        },
        upper_bound: Vec3 {
            x: extent,
            y: extent,
            z: extent,
        },
    };
    let aabb = offset_aabb(local_box, position);

    let mut shape_ids: Vec<i32> = Vec::new();
    world.broad_phase.trees[BodyType::Dynamic as usize].query(
        aabb,
        mask_bits,
        false,
        |_, user_data| {
            shape_ids.push(user_data as i32);
            true
        },
    );

    for shape_id in shape_ids {
        explode_shape(world, shape_id, position, radius, falloff, impulse_per_area);
    }

    world.locked = false;
}

fn explode_shape(
    world: &mut World,
    shape_id: i32,
    position: Pos,
    radius: Real,
    falloff: Real,
    impulse_per_area: Real,
) {
    let shape = &world.shapes[shape_id as usize];
    if shape.explosion_scale == fix!(0.0) {
        return;
    }

    let body_id = shape.body_id;
    let body = &world.bodies[body_id as usize];
    debug_assert!(body.type_ == BodyType::Dynamic);

    let xf = get_body_transform_quick(world, body);

    let local_position = inv_transform_world_point(xf, position);

    let input = DistanceInput {
        proxy_a: make_shape_proxy(shape),
        proxy_b: make_proxy(&[local_position], fix!(0.0)),
        transform: TRANSFORM_IDENTITY,
        use_radii: true,
    };

    let mut cache = SimplexCache::default();
    let output = shape_distance(&input, &mut cache, None);

    if output.distance > radius + falloff {
        return;
    }

    wake_body(world, body_id);

    let body = &world.bodies[body_id as usize];
    if body.set_index != AWAKE_SET {
        return;
    }
    let local_index = body.local_index as usize;

    let shape = &world.shapes[shape_id as usize];
    let mut closest_point = output.point_a;
    if output.distance == fix!(0.0) {
        closest_point = get_shape_centroid(shape);
    }

    let mut direction = sub(closest_point, local_position);
    if length_squared(direction) > Real::ZERO {
        direction = normalize(direction);
    } else {
        direction = Vec3 {
            x: fix!(1.0),
            y: fix!(0.0),
            z: fix!(0.0),
        };
    }

    let area = get_shape_projected_area(shape, direction);
    let mut scale = fix!(1.0);
    if output.distance > radius && falloff > fix!(0.0) {
        scale = clamp_float(
            (radius + falloff - output.distance) / falloff,
            fix!(0.0),
            fix!(1.0),
        );
    }

    let magnitude = impulse_per_area * area * scale * shape.explosion_scale;
    let impulse = mul_sv(magnitude, rotate_vector(xf.q, direction));

    let set = &mut world.solver_sets[AWAKE_SET as usize];
    let body_sim = &set.body_sims[local_index];
    let state = &mut set.body_states[local_index];
    state.linear_velocity = add(
        state.linear_velocity,
        inv_mul_sv(body_sim.inv_mass, impulse),
    );

    let r = rotate_vector(xf.q, sub(closest_point, body_sim.local_center));
    state.angular_velocity = add(
        state.angular_velocity,
        inv_mul_mv(body_sim.inv_inertia_world, cross(r, impulse)),
    );
}

pub fn world_get_bounds(world: &World) -> Aabb {
    debug_assert!(!world.locked);
    if world.locked {
        return Aabb {
            lower_bound: VEC3_ZERO,
            upper_bound: VEC3_ZERO,
        };
    }

    let mut world_bounds = Aabb {
        lower_bound: VEC3_ZERO,
        upper_bound: VEC3_ZERO,
    };
    let mut have_bounds = false;

    for i in 0..BODY_TYPE_COUNT {
        let tree = &world.broad_phase.trees[i];
        if tree.proxy_count() == 0 {
            continue;
        }

        let bounds = tree.root_bounds();
        if have_bounds {
            world_bounds = aabb_union(world_bounds, bounds);
        } else {
            world_bounds = bounds;
            have_bounds = true;
        }
    }

    world_bounds
}

pub fn destroy_world(mut world: World) {
    let world = &mut world;
    world.locked = true;

    for i in 0..world.shapes.len() {
        if world.shapes[i].id != crate::core::NULL_INDEX {
            crate::shape::lifecycle::destroy_shape_allocations(world, i as i32);
        }
    }

    debug_assert!(world.hull_database.is_empty());
}
