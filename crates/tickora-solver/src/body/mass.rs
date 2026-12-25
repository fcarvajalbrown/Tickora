use super::body_flags;
use super::lifecycle::{get_body_full_id, get_body_sim_mut, get_body_state_index, sync_body_flags};
use crate::constants::huge;
use crate::core::NULL_INDEX;
use crate::geometry::MassData;
use crate::id::BodyId;
use crate::inverse::{
    Inverse, InverseMatrix3, inverse_mass, inverse_of_matrix, world_inverse_inertia,
};
use crate::math_functions::{
    MAT3_ZERO, Matrix3, VEC3_ZERO, Vec3, add, add_mm, cross, max, max_float, min_float, mul_add,
    mul_sv, steiner, sub, sub_pos, transform_world_point,
};
use crate::real::Real;
use crate::shape::{compute_shape_extent, compute_shape_mass};
use crate::solver_set::AWAKE_SET;
use crate::types::BodyType;
use crate::world::World;

const LEAST_INERTIA: Real = Real::from_raw(4);

pub fn update_body_mass_data(world: &mut World, body_index: i32) {
    let (set_index, local_index, body_type, head_shape_id, shape_count) = {
        let body = &mut world.bodies[body_index as usize];
        body.flags &= !body_flags::DIRTY_MASS;
        body.mass = fix!(0.0);
        (
            body.set_index,
            body.local_index,
            body.type_,
            body.head_shape_id,
            body.shape_count,
        )
    };
    sync_body_flags(world, body_index);

    {
        let sim = &mut world.solver_sets[set_index as usize].body_sims[local_index as usize];
        sim.inertia = MAT3_ZERO;
        sim.inv_mass = Inverse::ZERO;
        sim.inv_inertia_local = InverseMatrix3::ZERO;
        sim.inv_inertia_world = InverseMatrix3::ZERO;
        sim.local_center = VEC3_ZERO;
        sim.min_extent = huge();
        sim.max_extent = VEC3_ZERO;
    }

    if head_shape_id == NULL_INDEX {
        return;
    }

    if body_type != BodyType::Dynamic {
        {
            let sim = &mut world.solver_sets[set_index as usize].body_sims[local_index as usize];
            sim.center = sim.transform.p;
            sim.center0 = sim.center;
        }

        if body_type == BodyType::Kinematic {
            let mut shape_id = head_shape_id;
            while shape_id != NULL_INDEX {
                let (extent, next) = {
                    let s = &world.shapes[shape_id as usize];
                    let e = compute_shape_extent(s, VEC3_ZERO);
                    (e, s.next_shape_id)
                };
                shape_id = next;
                let sim =
                    &mut world.solver_sets[set_index as usize].body_sims[local_index as usize];
                sim.min_extent = min_float(sim.min_extent, extent.min_extent);
                sim.max_extent = max(sim.max_extent, extent.max_extent);
            }
        }

        return;
    }

    let mut masses: Vec<MassData> = Vec::with_capacity(shape_count as usize);

    let mut local_center = VEC3_ZERO;
    let mut shape_id = head_shape_id;
    while shape_id != NULL_INDEX {
        let (mass_data, next) = {
            let s = &world.shapes[shape_id as usize];
            let next = s.next_shape_id;
            if s.density == fix!(0.0) {
                (MassData::default(), next)
            } else {
                (compute_shape_mass(s), next)
            }
        };
        shape_id = next;

        world.bodies[body_index as usize].mass += mass_data.mass;
        if mass_data.mass != fix!(0.0) {
            local_center = mul_add(local_center, mass_data.mass, mass_data.center);
        }
        masses.push(mass_data);
    }

    let body_mass = world.bodies[body_index as usize].mass;
    if body_mass > fix!(0.0) {
        world.solver_sets[set_index as usize].body_sims[local_index as usize].inv_mass =
            inverse_mass(body_mass);
        local_center = mul_sv(fix!(1.0) / body_mass, local_center);
    }

    let mut body_inertia = MAT3_ZERO;
    for mass_data in &masses {
        if mass_data.mass == fix!(0.0) {
            continue;
        }

        let offset = sub(local_center, mass_data.center);
        let inertia = add_mm(mass_data.inertia, steiner(mass_data.mass, offset));
        body_inertia = add_mm(body_inertia, inertia);
    }

    set_inertia(world, body_index, body_inertia);

    let old_center = {
        let sim = &mut world.solver_sets[set_index as usize].body_sims[local_index as usize];
        let old = sim.center;
        sim.local_center = local_center;
        sim.center = transform_world_point(sim.transform, sim.local_center);
        sim.center0 = sim.center;
        old
    };

    if let Some(state_local) = get_body_state_index(world, body_index) {
        let new_center =
            world.solver_sets[set_index as usize].body_sims[local_index as usize].center;
        let state = &mut world.solver_sets[AWAKE_SET as usize].body_states[state_local as usize];
        let delta_linear = cross(state.angular_velocity, sub_pos(new_center, old_center));
        state.linear_velocity = add(state.linear_velocity, delta_linear);
    }

    shape_id = head_shape_id;
    while shape_id != NULL_INDEX {
        let (extent, next) = {
            let s = &world.shapes[shape_id as usize];
            let e = compute_shape_extent(s, local_center);
            (e, s.next_shape_id)
        };
        shape_id = next;
        let sim = &mut world.solver_sets[set_index as usize].body_sims[local_index as usize];
        sim.min_extent = min_float(sim.min_extent, extent.min_extent);
        sim.max_extent = max(sim.max_extent, extent.max_extent);
    }

    invalidate_body_contact_transforms(world, body_index);

    if (world.bodies[body_index as usize].flags & body_flags::FIXED_ROTATION)
        == body_flags::FIXED_ROTATION
    {
        let sim = &mut world.solver_sets[set_index as usize].body_sims[local_index as usize];
        sim.inertia = MAT3_ZERO;
        sim.inv_inertia_local = InverseMatrix3::ZERO;
        sim.inv_inertia_world = InverseMatrix3::ZERO;
    }
}

fn floor_inertia(inertia: Matrix3, mass: Real) -> Matrix3 {
    if mass <= fix!(0.0) {
        return inertia;
    }
    let mut floored = inertia;
    floored.cx.x = max_float(inertia.cx.x, LEAST_INERTIA);
    floored.cy.y = max_float(inertia.cy.y, LEAST_INERTIA);
    floored.cz.z = max_float(inertia.cz.z, LEAST_INERTIA);
    floored
}

pub(crate) fn set_inertia(world: &mut World, body_index: i32, inertia: Matrix3) {
    let floored = floor_inertia(inertia, world.bodies[body_index as usize].mass);
    let local = inverse_of_matrix(floored);
    let can_turn =
        local.cx.x > Inverse::ZERO || local.cy.y > Inverse::ZERO || local.cz.z > Inverse::ZERO;

    let sim = get_body_sim_mut(world, body_index);
    if can_turn {
        sim.inertia = floored;
        sim.inv_inertia_local = local;
        sim.inv_inertia_world = world_inverse_inertia(sim.transform.q, local);
    } else {
        sim.inertia = MAT3_ZERO;
        sim.inv_inertia_local = InverseMatrix3::ZERO;
        sim.inv_inertia_world = InverseMatrix3::ZERO;
    }
}

pub fn body_apply_mass_from_shapes(world: &mut World, body_id: BodyId) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    let body_index = get_body_full_id(world, body_id);
    update_body_mass_data(world, body_index);
}

pub(crate) fn invalidate_body_contact_transforms(world: &mut World, body_index: i32) {
    let mut edge_key = world.bodies[body_index as usize].head_contact_key;
    while edge_key != NULL_INDEX {
        let contact_id = edge_key >> 1;
        let edge_index = (edge_key & 1) as usize;

        let contact = &mut world.contacts[contact_id as usize];
        contact.flags &= !crate::contact::contact_flags::RELATIVE_TRANSFORM_VALID;

        edge_key = contact.edges[edge_index].next_key;
    }
}

pub(crate) fn update_body_extents_from_shapes(
    world: &mut World,
    body_index: i32,
    local_center: Vec3,
) {
    let head = world.bodies[body_index as usize].head_shape_id;
    {
        let sim = get_body_sim_mut(world, body_index);
        sim.min_extent = huge();
        sim.max_extent = VEC3_ZERO;
    }

    let mut shape_id = head;
    while shape_id != NULL_INDEX {
        let (extent, next) = {
            let s = &world.shapes[shape_id as usize];
            let e = compute_shape_extent(s, local_center);
            (e, s.next_shape_id)
        };
        shape_id = next;
        let sim = get_body_sim_mut(world, body_index);
        sim.min_extent = min_float(sim.min_extent, extent.min_extent);
        sim.max_extent = max(sim.max_extent, extent.max_extent);
    }
}
