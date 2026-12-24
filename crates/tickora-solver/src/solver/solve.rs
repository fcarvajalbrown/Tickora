use super::StepContext;
use super::continuous::solve_continuous;
use super::integrate::{finalize_bodies, integrate_positions, integrate_velocities};
use crate::body::body_flags;
use crate::broad_phase::{proxy_id, proxy_type};
use crate::constants::{GRAPH_COLOR_COUNT, RELAX_ITERATIONS, SOLVER_ITERATIONS};
use crate::constraint_graph::OVERFLOW_INDEX;
use crate::contact::ContactSpec;
use crate::contact_solver::{
    ContactConstraint, apply_restitution, flag_hit_events, prepare_contacts, push_contacts,
    solve_contacts, store_impulses, warm_start_contacts,
};
use crate::core::NULL_INDEX;
use crate::events::{BodyMoveEvent, JointEvent};
use crate::id::{BodyId, JointId};
use crate::island::split_island;
use crate::joint::{get_joint_reaction, prepare_joint, solve_joint, warm_start_joint};
use crate::math_functions::{WORLD_TRANSFORM_IDENTITY, aabb_contains};
use crate::real::Real;
use crate::solver_set::{AWAKE_SET, try_sleep_island};
use crate::types::BodyType;
use crate::world::World;

fn solve_joints_then_contacts(
    world: &mut World,
    mesh_constraints: &mut [Vec<ContactConstraint>],
    convex_constraints: &mut [Vec<ContactConstraint>],
    context: &StepContext,
    use_bias: bool,
) {
    {
        let mut joint_sims =
            std::mem::take(&mut world.constraint_graph.colors[OVERFLOW_INDEX as usize].joint_sims);
        {
            let states = &mut world.solver_sets[AWAKE_SET as usize].body_states;
            for joint in &mut joint_sims {
                solve_joint(joint, context, states, use_bias);
            }
        }
        world.constraint_graph.colors[OVERFLOW_INDEX as usize].joint_sims = joint_sims;

        let states = &mut world.solver_sets[AWAKE_SET as usize].body_states;
        if use_bias {
            push_contacts(
                &mut mesh_constraints[OVERFLOW_INDEX as usize],
                states,
                context,
            );
        } else {
            solve_contacts(
                &mut mesh_constraints[OVERFLOW_INDEX as usize],
                states,
                context,
            );
        }
    }

    for color_index in 0..OVERFLOW_INDEX as usize {
        let mut joint_sims =
            std::mem::take(&mut world.constraint_graph.colors[color_index].joint_sims);
        {
            let states = &mut world.solver_sets[AWAKE_SET as usize].body_states;
            for joint in &mut joint_sims {
                solve_joint(joint, context, states, use_bias);
            }
        }
        if use_bias {
            for joint in &mut joint_sims {
                maybe_flag_joint_reaction(world, joint, context.inv_h);
            }
        }
        world.constraint_graph.colors[color_index].joint_sims = joint_sims;

        let states = &mut world.solver_sets[AWAKE_SET as usize].body_states;
        let convex = &mut convex_constraints[color_index];
        let mesh = &mut mesh_constraints[color_index];
        if use_bias {
            push_contacts(convex, states, context);
            push_contacts(mesh, states, context);
        } else {
            solve_contacts(convex, states, context);
            solve_contacts(mesh, states, context);
        }
    }
}

fn maybe_flag_joint_reaction(world: &mut World, joint: &crate::joint::JointSim, inv_h: Real) {
    if !(joint.force_threshold < Real::MAX || joint.torque_threshold < Real::MAX) {
        return;
    }
    if world.task_contexts[0]
        .joint_state_bit_set
        .get_bit(joint.joint_id as u32)
    {
        return;
    }

    let (force, torque) = get_joint_reaction(world, joint, inv_h);

    if force >= joint.force_threshold || torque >= joint.torque_threshold {
        world.task_contexts[0]
            .joint_state_bit_set
            .set_bit(joint.joint_id as u32);
    }
}

pub fn solve(world: &mut World, start: &StepContext) {
    let mut context = StepContext {
        position_generation: 0,
        ..*start
    };
    let awake_body_count = world.solver_sets[AWAKE_SET as usize].body_sims.len();
    if awake_body_count == 0 {
        return;
    }

    world.body_move_events.resize(
        awake_body_count,
        BodyMoveEvent {
            user_data: 0,
            transform: WORLD_TRANSFORM_IDENTITY,
            body_id: BodyId::default(),
            fell_asleep: false,
        },
    );

    let contact_id_capacity = world.contact_id_pool.id_capacity();
    let joint_id_capacity = world.joint_id_pool.id_capacity();
    {
        let task_context = &mut world.task_contexts[0];
        task_context
            .hit_event_bit_set
            .set_bit_count_and_clear(contact_id_capacity as u32);
        task_context.has_hit_events = false;
        task_context
            .joint_state_bit_set
            .set_bit_count_and_clear(joint_id_capacity as u32);
    }

    if world.split_island_id != NULL_INDEX {
        split_island(world, world.split_island_id);
        world.split_island_id = NULL_INDEX;
    }

    for color_index in 0..GRAPH_COLOR_COUNT as usize {
        let mut joint_sims =
            std::mem::take(&mut world.constraint_graph.colors[color_index].joint_sims);
        for joint in &mut joint_sims {
            prepare_joint(world, joint, &context);
        }
        world.constraint_graph.colors[color_index].joint_sims = joint_sims;
    }

    let mut mesh_constraints: Vec<Vec<ContactConstraint>> = (0..GRAPH_COLOR_COUNT as usize)
        .map(|_| Vec::new())
        .collect();
    let mut convex_constraints: Vec<Vec<ContactConstraint>> = (0..GRAPH_COLOR_COUNT as usize)
        .map(|_| Vec::new())
        .collect();
    let mut any_restitution = false;

    for color_index in 0..GRAPH_COLOR_COUNT as usize {
        let convex_specs: Vec<ContactSpec> = world.constraint_graph.colors[color_index]
            .convex_contacts
            .iter()
            .map(|&contact_id| ContactSpec {
                contact_id,
                manifold_start: 0,
                manifold_count: 1,
            })
            .collect();
        let mesh_specs = world.constraint_graph.colors[color_index].contacts.clone();
        let contacts = &mut world.contacts;
        let sims = &world.solver_sets[AWAKE_SET as usize].body_sims;
        let states = &world.solver_sets[AWAKE_SET as usize].body_states;
        debug_assert!(color_index != OVERFLOW_INDEX as usize || convex_specs.is_empty());
        let convex_restitution = prepare_contacts(
            &mut convex_constraints[color_index],
            &convex_specs,
            contacts,
            sims,
            states,
            &context,
        );
        let mesh_restitution = prepare_contacts(
            &mut mesh_constraints[color_index],
            &mesh_specs,
            contacts,
            sims,
            states,
            &context,
        );
        any_restitution = any_restitution || convex_restitution || mesh_restitution;
    }

    let sub_step_count = context.sub_step_count;
    for _sub_step_index in 0..sub_step_count {
        integrate_velocities(world, &context);

        {
            let World {
                constraint_graph,
                solver_sets,
                ..
            } = world;
            let states = &mut solver_sets[AWAKE_SET as usize].body_states;
            for joint in &mut constraint_graph.colors[OVERFLOW_INDEX as usize].joint_sims {
                warm_start_joint(joint, &context, states);
            }
            warm_start_contacts(&mut mesh_constraints[OVERFLOW_INDEX as usize], states);
            for color_index in 0..OVERFLOW_INDEX as usize {
                for joint in &mut constraint_graph.colors[color_index].joint_sims {
                    warm_start_joint(joint, &context, states);
                }
                warm_start_contacts(&mut convex_constraints[color_index], states);
                warm_start_contacts(&mut mesh_constraints[color_index], states);
            }
        }

        for _ in 0..SOLVER_ITERATIONS {
            let use_bias = true;
            solve_joints_then_contacts(
                world,
                &mut mesh_constraints,
                &mut convex_constraints,
                &context,
                use_bias,
            );
        }

        context.position_generation += 1;
        integrate_positions(world, &context);

        for _ in 0..RELAX_ITERATIONS {
            let use_bias = false;
            solve_joints_then_contacts(
                world,
                &mut mesh_constraints,
                &mut convex_constraints,
                &context,
                use_bias,
            );
        }
    }

    let restitution_iterations = world.restitution_iterations;
    if restitution_iterations > 0 && any_restitution {
        let threshold = world.restitution_threshold;
        let propagate = world.enable_restitution_propagation;
        let states = &mut world.solver_sets[AWAKE_SET as usize].body_states;
        for _ in 0..restitution_iterations {
            apply_restitution(
                &mut mesh_constraints[OVERFLOW_INDEX as usize],
                states,
                &context,
                threshold,
                propagate,
            );

            for color_index in 0..OVERFLOW_INDEX as usize {
                apply_restitution(
                    &mut convex_constraints[color_index],
                    states,
                    &context,
                    threshold,
                    propagate,
                );
                apply_restitution(
                    &mut mesh_constraints[color_index],
                    states,
                    &context,
                    threshold,
                    propagate,
                );
            }
        }
    }

    {
        let neg_hit_threshold = -world.hit_event_threshold;
        let mut has_hit = world.task_contexts[0].has_hit_events;

        store_impulses(
            &mesh_constraints[OVERFLOW_INDEX as usize],
            &mut world.contacts,
        );

        for color_index in 0..OVERFLOW_INDEX as usize {
            store_impulses(&convex_constraints[color_index], &mut world.contacts);
            store_impulses(&mesh_constraints[color_index], &mut world.contacts);
        }

        for color_index in 0..GRAPH_COLOR_COUNT as usize {
            for constraints in [
                &convex_constraints[color_index],
                &mesh_constraints[color_index],
            ] {
                flag_hit_events(
                    constraints,
                    &world.contacts,
                    &mut world.task_contexts[0].hit_event_bit_set,
                    &mut has_hit,
                    neg_hit_threshold,
                );
            }
        }
        world.task_contexts[0].has_hit_events = has_hit;
    }

    let mut bullet_bodies: Vec<i32> = Vec::with_capacity(awake_body_count);
    {
        let awake_island_count = world.solver_sets[AWAKE_SET as usize].island_sims.len();
        let task_context = &mut world.task_contexts[0];
        task_context.sensor_hits.clear();
        task_context
            .awake_island_bit_set
            .set_bit_count_and_clear(awake_island_count as u32);
        task_context.split_island_id = NULL_INDEX;
        task_context.split_sleep_time = fix!(0.0);
    }

    world.broad_phase.validate_no_moved();

    finalize_bodies(world, &context, &mut bullet_bodies);

    {
        debug_assert!(world.joint_events.is_empty());
        let world_id = world.world_id;
        let word_count = world.task_contexts[0].joint_state_bit_set.block_count();
        for k in 0..word_count {
            let mut word = world.task_contexts[0].joint_state_bit_set.block(k);
            while word != 0 {
                let ctz = word.trailing_zeros();
                let joint_id = (64 * k + ctz) as i32;

                debug_assert!((joint_id as usize) < world.joints.len());

                let joint = &world.joints[joint_id as usize];
                debug_assert!(joint.set_index == AWAKE_SET);

                world.joint_events.push(JointEvent {
                    joint_id: JointId {
                        index1: joint_id + 1,
                        world0: world_id,
                        generation: joint.generation,
                    },
                    user_data: joint.user_data,
                });

                word &= word - 1;
            }
        }
    }

    {
        use crate::events::ContactHitEvent;
        use crate::id::{ContactId, ShapeId};
        use crate::math_functions::{VEC3_ZERO, lerp, lerp_position, offset_pos};

        debug_assert!(world.contact_hit_events.is_empty());

        if world.task_contexts[0].has_hit_events {
            let threshold = world.hit_event_threshold;
            let world_id = world.world_id;

            let word_count = world.task_contexts[0].hit_event_bit_set.block_count();
            for k in 0..word_count {
                let mut word = world.task_contexts[0].hit_event_bit_set.block(k);
                while word != 0 {
                    let ctz = word.trailing_zeros();
                    let contact_id = (64 * k + ctz) as i32;

                    let contact = &world.contacts[contact_id as usize];
                    debug_assert!(
                        contact.set_index == AWAKE_SET && contact.color_index != NULL_INDEX
                    );

                    let shape_a = &world.shapes[contact.shape_id_a as usize];
                    let shape_b = &world.shapes[contact.shape_id_b as usize];
                    let body_a = &world.bodies[shape_a.body_id as usize];
                    let body_b = &world.bodies[shape_b.body_id as usize];
                    let sim_a = &world.solver_sets[body_a.set_index as usize].body_sims
                        [body_a.local_index as usize];
                    let sim_b = &world.solver_sets[body_b.set_index as usize].body_sims
                        [body_b.local_index as usize];
                    let mid_center = lerp_position(sim_a.center, sim_b.center, fix!(0.5));

                    let mut approach_speed = threshold;
                    let mut point = mid_center;
                    let mut normal = VEC3_ZERO;
                    let mut found = false;
                    let mut triangle_index = 0;
                    for manifold in &contact.manifolds {
                        for p in 0..manifold.point_count as usize {
                            let mp = &manifold.points[p];
                            let mp_approach_speed = -mp.normal_velocity;

                            if mp_approach_speed > approach_speed
                                && mp.total_normal_impulse > fix!(0.0)
                            {
                                approach_speed = mp_approach_speed;
                                point = offset_pos(
                                    mid_center,
                                    lerp(mp.anchor_a, mp.anchor_b, fix!(0.5)),
                                );
                                normal = manifold.normal;
                                triangle_index = mp.triangle_index;
                                found = true;
                            }
                        }
                    }

                    if found {
                        let event = ContactHitEvent {
                            shape_id_a: ShapeId {
                                index1: shape_a.id + 1,
                                world0: world_id,
                                generation: shape_a.generation,
                            },
                            shape_id_b: ShapeId {
                                index1: shape_b.id + 1,
                                world0: world_id,
                                generation: shape_b.generation,
                            },
                            contact_id: ContactId {
                                index1: contact.contact_id + 1,
                                world0: world_id,
                                padding: 0,
                                generation: contact.generation,
                            },
                            point,
                            normal,
                            approach_speed,
                            user_material_id_a: shape_a.get_shape_user_material_id(triangle_index),
                            user_material_id_b: shape_b.get_shape_user_material_id(triangle_index),
                        };
                        world.contact_hit_events.push(event);
                    }

                    word &= word - 1;
                }
            }
        }
    }

    {
        world.broad_phase.trees[BodyType::Kinematic as usize].refit();
        world.broad_phase.trees[BodyType::Dynamic as usize].refit();

        world.broad_phase.validate();
    }

    if !bullet_bodies.is_empty() {
        for &sim_index in &bullet_bodies {
            solve_continuous(world, sim_index, context.dt);
        }

        let dynamic_tree = BodyType::Dynamic as usize;

        for &sim_index in &bullet_bodies {
            let bullet_sim =
                &mut world.solver_sets[AWAKE_SET as usize].body_sims[sim_index as usize];
            if (bullet_sim.flags & body_flags::ENLARGE_BULLET_BOUNDS) == 0 {
                continue;
            }

            bullet_sim.flags &= !body_flags::ENLARGE_BULLET_BOUNDS;

            let body_id = bullet_sim.body_id;
            debug_assert!(0 <= body_id && (body_id as usize) < world.bodies.len());

            let mut shape_id = world.bodies[body_id as usize].head_shape_id;
            while shape_id != NULL_INDEX {
                let proxy_key = world.shapes[shape_id as usize].proxy_key;
                let proxy_id_ = proxy_id(proxy_key);
                debug_assert!(proxy_type(proxy_key) == BodyType::Dynamic);

                let tree_aabb = world.broad_phase.trees[dynamic_tree].aabb(proxy_id_);
                let fat_aabb = world.fat_aabbs[shape_id as usize];

                if !aabb_contains(tree_aabb, fat_aabb) {
                    world.broad_phase.trees[dynamic_tree].enlarge_proxy(proxy_id_, fat_aabb);
                }

                shape_id = world.shapes[shape_id as usize].next_shape_id;
            }
        }
    }

    {
        let mut drained: Vec<(i32, i32, u16)> = Vec::new();
        for task_context in &world.task_contexts {
            for hit in &task_context.sensor_hits {
                let sensor_index = world.shapes[hit.sensor_id as usize].sensor_index;
                let generation = world.shapes[hit.visitor_id as usize].generation;
                drained.push((sensor_index, hit.visitor_id, generation));
            }
        }
        for (sensor_index, visitor_id, generation) in drained {
            world.sensors[sensor_index as usize]
                .hits
                .push(crate::sensor::Visitor {
                    shape_id: visitor_id,
                    generation,
                });
        }
    }

    if world.enable_sleep {
        debug_assert!(world.split_island_id == NULL_INDEX);
        let mut split_sleep_timer = fix!(0.0);
        {
            let task_context = &world.task_contexts[0];
            if task_context.split_island_id != NULL_INDEX
                && task_context.split_sleep_time >= split_sleep_timer
            {
                debug_assert!(task_context.split_sleep_time > fix!(0.0));

                let tied_but_smaller = task_context.split_sleep_time == split_sleep_timer
                    && task_context.split_island_id < world.split_island_id;
                if !tied_but_smaller {
                    world.split_island_id = task_context.split_island_id;
                    split_sleep_timer = task_context.split_sleep_time;
                }
            }
        }
        let _ = split_sleep_timer;

        let count = world.solver_sets[AWAKE_SET as usize].island_sims.len();
        for island_index in (0..count).rev() {
            if world.task_contexts[0]
                .awake_island_bit_set
                .get_bit(island_index as u32)
            {
                continue;
            }

            let island_id =
                world.solver_sets[AWAKE_SET as usize].island_sims[island_index].island_id;

            try_sleep_island(world, island_id);
        }

        world.validate_solver_sets();
    }
}
