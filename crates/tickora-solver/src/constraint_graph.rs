use crate::bitset::BitSet;
use crate::constants::GRAPH_COLOR_COUNT;
use crate::contact::ContactSpec;
use crate::joint::JointSim;
use crate::math_functions::max_int;

pub const OVERFLOW_INDEX: i32 = GRAPH_COLOR_COUNT - 1;

pub const DYNAMIC_COLOR_COUNT: i32 = GRAPH_COLOR_COUNT - 4;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct GraphColor {
    pub body_set: BitSet,

    pub joint_sims: Vec<JointSim>,

    pub convex_contacts: Vec<i32>,
    pub contacts: Vec<ContactSpec>,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ConstraintGraph {
    pub colors: Vec<GraphColor>,
}

impl ConstraintGraph {
    pub fn new(body_capacity: i32) -> ConstraintGraph {
        const _: () = assert!(GRAPH_COLOR_COUNT >= 2, "must have at least two colors");
        const _: () = assert!(
            OVERFLOW_INDEX == GRAPH_COLOR_COUNT - 1,
            "bad overflow index"
        );

        let body_capacity = max_int(body_capacity, 8);

        let mut colors = Vec::with_capacity(GRAPH_COLOR_COUNT as usize);
        for i in 0..GRAPH_COLOR_COUNT {
            let mut color = GraphColor::default();
            if i < OVERFLOW_INDEX {
                color.body_set = BitSet::new(body_capacity as u32);
                color.body_set.set_bit_count_and_clear(body_capacity as u32);
            }
            colors.push(color);
        }

        ConstraintGraph { colors }
    }
}

pub fn add_contact_to_graph(world: &mut crate::world::World, contact_id: i32) {
    use crate::body::encode_body_sim_index;
    use crate::contact::contact_flags;
    use crate::types::BodyType;

    let contact = &world.contacts[contact_id as usize];
    debug_assert!(contact.manifold_count() > 0);
    debug_assert!((contact.flags & contact_flags::TOUCHING) != 0);

    let body_id_a = contact.edges[0].body_id;
    let body_id_b = contact.edges[1].body_id;
    let type_a = world.bodies[body_id_a as usize].type_;
    let type_b = world.bodies[body_id_b as usize].type_;
    debug_assert!(type_a == BodyType::Dynamic || type_b == BodyType::Dynamic);

    let mut color_index = OVERFLOW_INDEX;

    if type_a == BodyType::Dynamic && type_b == BodyType::Dynamic {
        for i in 0..DYNAMIC_COLOR_COUNT {
            let color = &world.constraint_graph.colors[i as usize];
            if color.body_set.get_bit(body_id_a as u32) || color.body_set.get_bit(body_id_b as u32)
            {
                continue;
            }
            world.constraint_graph.colors[i as usize]
                .body_set
                .set_bit_grow(body_id_a as u32);
            world.constraint_graph.colors[i as usize]
                .body_set
                .set_bit_grow(body_id_b as u32);
            color_index = i;
            break;
        }
    } else if type_a == BodyType::Dynamic {
        for i in (1..OVERFLOW_INDEX).rev() {
            if world.constraint_graph.colors[i as usize]
                .body_set
                .get_bit(body_id_a as u32)
            {
                continue;
            }
            world.constraint_graph.colors[i as usize]
                .body_set
                .set_bit_grow(body_id_a as u32);
            color_index = i;
            break;
        }
    } else if type_b == BodyType::Dynamic {
        for i in (1..OVERFLOW_INDEX).rev() {
            if world.constraint_graph.colors[i as usize]
                .body_set
                .get_bit(body_id_b as u32)
            {
                continue;
            }
            world.constraint_graph.colors[i as usize]
                .body_set
                .set_bit_grow(body_id_b as u32);
            color_index = i;
            break;
        }
    }

    let is_mesh =
        (world.contacts[contact_id as usize].flags & contact_flags::SIM_MESH_CONTACT) != 0;
    let is_scalar = is_mesh || color_index == OVERFLOW_INDEX;
    let local_index = if is_scalar {
        world.constraint_graph.colors[color_index as usize]
            .contacts
            .len() as i32
    } else {
        world.constraint_graph.colors[color_index as usize]
            .convex_contacts
            .len() as i32
    };

    let encoded_a = encode_body_sim_index(&world.bodies[body_id_a as usize]);
    let encoded_b = encode_body_sim_index(&world.bodies[body_id_b as usize]);
    let manifold_count = world.contacts[contact_id as usize].manifold_count();

    {
        let contact = &mut world.contacts[contact_id as usize];
        contact.color_index = color_index;
        contact.local_index = local_index;
        contact.encoded_body_sim_a = encoded_a;
        contact.encoded_body_sim_b = encoded_b;
    }

    let color = &mut world.constraint_graph.colors[color_index as usize];
    if is_scalar {
        debug_assert!(manifold_count < u16::MAX as i32);
        color.contacts.push(ContactSpec {
            contact_id,
            manifold_start: 0,
            manifold_count: manifold_count as u16,
        });
    } else {
        color.convex_contacts.push(contact_id);
    }
}

fn assign_joint_color(
    graph: &mut ConstraintGraph,
    body_id_a: i32,
    body_id_b: i32,
    type_a: crate::types::BodyType,
    type_b: crate::types::BodyType,
) -> i32 {
    use crate::types::BodyType;

    debug_assert!(type_a == BodyType::Dynamic || type_b == BodyType::Dynamic);

    if type_a == BodyType::Dynamic && type_b == BodyType::Dynamic {
        for i in 0..DYNAMIC_COLOR_COUNT {
            let color = &graph.colors[i as usize];
            if color.body_set.get_bit(body_id_a as u32) || color.body_set.get_bit(body_id_b as u32)
            {
                continue;
            }

            let color = &mut graph.colors[i as usize];
            color.body_set.set_bit_grow(body_id_a as u32);
            color.body_set.set_bit_grow(body_id_b as u32);
            return i;
        }
    } else if type_a == BodyType::Dynamic {
        for i in (1..OVERFLOW_INDEX).rev() {
            let color = &graph.colors[i as usize];
            if color.body_set.get_bit(body_id_a as u32) {
                continue;
            }

            graph.colors[i as usize]
                .body_set
                .set_bit_grow(body_id_a as u32);
            return i;
        }
    } else if type_b == BodyType::Dynamic {
        for i in (1..OVERFLOW_INDEX).rev() {
            let color = &graph.colors[i as usize];
            if color.body_set.get_bit(body_id_b as u32) {
                continue;
            }

            graph.colors[i as usize]
                .body_set
                .set_bit_grow(body_id_b as u32);
            return i;
        }
    }

    OVERFLOW_INDEX
}

pub fn create_joint_in_graph(world: &mut crate::world::World, joint_id: i32) -> (i32, i32) {
    let body_id_a = world.joints[joint_id as usize].edges[0].body_id;
    let body_id_b = world.joints[joint_id as usize].edges[1].body_id;
    let type_a = world.bodies[body_id_a as usize].type_;
    let type_b = world.bodies[body_id_b as usize].type_;

    let color_index = assign_joint_color(
        &mut world.constraint_graph,
        body_id_a,
        body_id_b,
        type_a,
        type_b,
    );

    let color = &mut world.constraint_graph.colors[color_index as usize];
    let local_index = color.joint_sims.len() as i32;
    color.joint_sims.push(crate::joint::JointSim::default());

    let joint = &mut world.joints[joint_id as usize];
    joint.color_index = color_index;
    joint.local_index = local_index;
    (color_index, local_index)
}

pub fn add_joint_to_graph(
    world: &mut crate::world::World,
    joint_sim: crate::joint::JointSim,
    joint_id: i32,
) {
    let (color_index, local_index) = create_joint_in_graph(world, joint_id);
    world.constraint_graph.colors[color_index as usize].joint_sims[local_index as usize] =
        joint_sim;
}

pub fn remove_joint_from_graph(
    world: &mut crate::world::World,
    body_id_a: i32,
    body_id_b: i32,
    color_index: i32,
    local_index: i32,
) {
    debug_assert!((0..GRAPH_COLOR_COUNT).contains(&color_index));

    if color_index != OVERFLOW_INDEX {
        let color = &mut world.constraint_graph.colors[color_index as usize];
        color.body_set.clear_bit(body_id_a as u32);
        color.body_set.clear_bit(body_id_b as u32);
    }

    let color = &mut world.constraint_graph.colors[color_index as usize];
    let moved_index = color.joint_sims.len() as i32 - 1;
    color.joint_sims.swap_remove(local_index as usize);
    if moved_index != local_index {
        let moved_id = color.joint_sims[local_index as usize].joint_id;
        let moved_joint = &mut world.joints[moved_id as usize];
        debug_assert!(moved_joint.set_index == crate::solver_set::AWAKE_SET);
        debug_assert!(moved_joint.color_index == color_index);
        debug_assert!(moved_joint.local_index == moved_index);
        moved_joint.local_index = local_index;
    }
}

pub fn remove_contact_from_graph(
    world: &mut crate::world::World,
    body_id_a: i32,
    body_id_b: i32,
    color_index: i32,
    local_index: i32,
    mesh_contact: bool,
) {
    debug_assert!((0..GRAPH_COLOR_COUNT).contains(&color_index));

    if color_index != OVERFLOW_INDEX {
        let color = &mut world.constraint_graph.colors[color_index as usize];
        color.body_set.clear_bit(body_id_a as u32);
        color.body_set.clear_bit(body_id_b as u32);
    }

    let color = &mut world.constraint_graph.colors[color_index as usize];
    if mesh_contact || color_index == OVERFLOW_INDEX {
        let moved_index = color.contacts.len() as i32 - 1;
        color.contacts.swap_remove(local_index as usize);
        if moved_index != local_index {
            let moved_contact_id = color.contacts[local_index as usize].contact_id;
            let moved = &mut world.contacts[moved_contact_id as usize];
            debug_assert!(moved.set_index == crate::solver_set::AWAKE_SET);
            debug_assert!(moved.color_index == color_index);
            debug_assert!(moved.local_index == moved_index);
            moved.local_index = local_index;
        }
    } else {
        let moved_index = color.convex_contacts.len() as i32 - 1;
        color.convex_contacts.swap_remove(local_index as usize);
        if moved_index != local_index {
            let moved_contact_id = color.convex_contacts[local_index as usize];
            let moved = &mut world.contacts[moved_contact_id as usize];
            debug_assert!(moved.set_index == crate::solver_set::AWAKE_SET);
            debug_assert!(moved.color_index == color_index);
            debug_assert!(moved.local_index == moved_index);
            debug_assert!((moved.flags & crate::contact::contact_flags::SIM_MESH_CONTACT) == 0);
            moved.local_index = local_index;
        }
    }
}
