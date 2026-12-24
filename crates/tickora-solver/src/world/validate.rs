use crate::bitset::BitSet;
use crate::body::body_flags;
use crate::broad_phase::proxy_type;
use crate::constants::GRAPH_COLOR_COUNT;
use crate::constraint_graph::OVERFLOW_INDEX;
use crate::contact::{Contact, ContactGeometry, contact_flags};
use crate::core::NULL_INDEX;
use crate::height_field::get_height_field_triangle_count;
use crate::shape::ShapeGeometry;
use crate::solver_set::{AWAKE_SET, DISABLED_SET, FIRST_SLEEPING_SET, STATIC_SET};
use crate::types::BodyType;
use crate::world::World;

impl World {
    pub fn validate_solver_sets(&self) {
        if !cfg!(debug_assertions) {
            return;
        }

        debug_assert!(self.body_id_pool.id_capacity() == self.bodies.len() as i32);
        debug_assert!(self.contact_id_pool.id_capacity() == self.contacts.len() as i32);
        debug_assert!(self.joint_id_pool.id_capacity() == self.joints.len() as i32);
        debug_assert!(self.island_id_pool.id_capacity() == self.islands.len() as i32);
        debug_assert!(self.solver_set_id_pool.id_capacity() == self.solver_sets.len() as i32);

        for contact in &self.contacts {
            if contact.contact_id == NULL_INDEX {
                continue;
            }

            let body_a = &self.bodies[contact.edges[0].body_id as usize];
            let body_b = &self.bodies[contact.edges[1].body_id as usize];
            debug_assert!(contact.encoded_body_sim_a == crate::body::encode_body_sim_index(body_a));
            debug_assert!(contact.encoded_body_sim_b == crate::body::encode_body_sim_index(body_b));
        }

        let mut active_set_count = 0;
        let mut total_body_count = 0;
        let mut total_joint_count = 0;
        let mut total_contact_count = 0;
        let mut total_island_count = 0;

        for (set_index, set) in self.solver_sets.iter().enumerate() {
            if set.set_index != NULL_INDEX {
                active_set_count += 1;

                if set_index == STATIC_SET as usize {
                    debug_assert!(set.contact_indices.is_empty());
                    debug_assert!(set.island_sims.is_empty());
                    debug_assert!(set.body_states.is_empty());
                } else if set_index == DISABLED_SET as usize {
                    debug_assert!(set.island_sims.is_empty());
                    debug_assert!(set.body_states.is_empty());
                } else if set_index == AWAKE_SET as usize {
                    debug_assert!(set.body_sims.len() == set.body_states.len());
                    debug_assert!(set.joint_sims.is_empty());
                } else {
                    debug_assert!(set.body_states.is_empty());
                }

                {
                    total_body_count += set.body_sims.len() as i32;
                    for (local_index, body_sim) in set.body_sims.iter().enumerate() {
                        let body_id = body_sim.body_id;
                        debug_assert!(0 <= body_id && (body_id as usize) < self.bodies.len());
                        let body = &self.bodies[body_id as usize];
                        debug_assert!(body.set_index == set_index as i32);
                        debug_assert!(body.local_index == local_index as i32);
                        debug_assert!(body.id == body_id);

                        let synced_flags =
                            body.flags & !(body_flags::IS_FAST | body_flags::BODY_TRANSIENT_FLAGS);
                        debug_assert!((body_sim.flags & synced_flags) == synced_flags);

                        if set_index == AWAKE_SET as usize {
                            let body_state = &set.body_states[local_index];
                            debug_assert!((body_state.flags & synced_flags) == synced_flags);
                        }

                        if body.type_ == BodyType::Dynamic {
                            debug_assert!((body.flags & body_flags::DYNAMIC_FLAG) != 0);
                        }

                        if set_index == DISABLED_SET as usize {
                            debug_assert!(body.head_contact_key == NULL_INDEX);
                        }

                        let mut prev_shape_id = NULL_INDEX;
                        let mut shape_id = body.head_shape_id;
                        while shape_id != NULL_INDEX {
                            let shape = &self.shapes[shape_id as usize];
                            debug_assert!(shape.id == shape_id);
                            debug_assert!(shape.prev_shape_id == prev_shape_id);

                            if set_index == DISABLED_SET as usize {
                                debug_assert!(shape.proxy_key == NULL_INDEX);
                            } else if set_index == STATIC_SET as usize {
                                debug_assert!(proxy_type(shape.proxy_key) == BodyType::Static);
                            } else {
                                let proxy_type_ = proxy_type(shape.proxy_key);
                                debug_assert!(
                                    proxy_type_ == BodyType::Kinematic
                                        || proxy_type_ == BodyType::Dynamic
                                );
                            }

                            prev_shape_id = shape_id;
                            shape_id = shape.next_shape_id;
                        }

                        let mut contact_key = body.head_contact_key;
                        while contact_key != NULL_INDEX {
                            let contact_id = contact_key >> 1;
                            let edge_index = (contact_key & 1) as usize;

                            let contact = &self.contacts[contact_id as usize];
                            debug_assert!(contact.set_index != STATIC_SET);
                            debug_assert!(
                                contact.edges[0].body_id == body_id
                                    || contact.edges[1].body_id == body_id
                            );
                            contact_key = contact.edges[edge_index].next_key;
                        }

                        let mut joint_key = body.head_joint_key;
                        while joint_key != NULL_INDEX {
                            let joint_id = joint_key >> 1;
                            let edge_index = (joint_key & 1) as usize;

                            let joint = &self.joints[joint_id as usize];

                            let other_edge_index = edge_index ^ 1;
                            let other_body =
                                &self.bodies[joint.edges[other_edge_index].body_id as usize];

                            if set_index == DISABLED_SET as usize
                                || other_body.set_index == DISABLED_SET
                            {
                                debug_assert!(joint.set_index == DISABLED_SET);
                            } else if set_index == STATIC_SET as usize
                                && other_body.set_index == STATIC_SET
                            {
                                debug_assert!(joint.set_index == STATIC_SET);
                            } else if body.type_ != BodyType::Dynamic
                                && other_body.type_ != BodyType::Dynamic
                            {
                                debug_assert!(joint.set_index == STATIC_SET);
                            } else if set_index == AWAKE_SET as usize {
                                debug_assert!(joint.set_index == AWAKE_SET);
                            } else if set_index >= FIRST_SLEEPING_SET as usize {
                                debug_assert!(joint.set_index == set_index as i32);
                            }

                            let joint_sim = if joint.set_index == AWAKE_SET {
                                debug_assert!(
                                    0 <= joint.color_index && joint.color_index < GRAPH_COLOR_COUNT
                                );
                                &self.constraint_graph.colors[joint.color_index as usize].joint_sims
                                    [joint.local_index as usize]
                            } else {
                                debug_assert!(joint.color_index == NULL_INDEX);
                                &self.solver_sets[joint.set_index as usize].joint_sims
                                    [joint.local_index as usize]
                            };
                            debug_assert!(joint_sim.joint_id == joint_id);
                            debug_assert!(joint_sim.body_id_a == joint.edges[0].body_id);
                            debug_assert!(joint_sim.body_id_b == joint.edges[1].body_id);

                            joint_key = joint.edges[edge_index].next_key;
                        }
                    }
                }

                {
                    total_contact_count += set.contact_indices.len() as i32;
                    for (local_index, &contact_index) in set.contact_indices.iter().enumerate() {
                        let contact = &self.contacts[contact_index as usize];
                        if set_index == AWAKE_SET as usize {
                            debug_assert!(
                                contact.manifold_count() == 0
                                    || (contact.flags & contact_flags::SIM_STARTED_TOUCHING) != 0
                            );
                        }
                        debug_assert!(contact.set_index == set_index as i32);
                        debug_assert!(contact.color_index == NULL_INDEX);
                        debug_assert!(contact.local_index == local_index as i32);
                    }
                }

                {
                    total_joint_count += set.joint_sims.len() as i32;
                    for (local_index, joint_sim) in set.joint_sims.iter().enumerate() {
                        let joint = &self.joints[joint_sim.joint_id as usize];
                        debug_assert!(joint.set_index == set_index as i32);
                        debug_assert!(joint.color_index == NULL_INDEX);
                        debug_assert!(joint.local_index == local_index as i32);
                    }
                }

                {
                    total_island_count += set.island_sims.len() as i32;
                    for (local_index, island_sim) in set.island_sims.iter().enumerate() {
                        let island = &self.islands[island_sim.island_id as usize];
                        debug_assert!(island.set_index == set_index as i32);
                        debug_assert!(island.local_index == local_index as i32);
                    }
                }
            } else {
                debug_assert!(set.body_sims.is_empty());
                debug_assert!(set.contact_indices.is_empty());
                debug_assert!(set.joint_sims.is_empty());
                debug_assert!(set.island_sims.is_empty());
                debug_assert!(set.body_states.is_empty());
            }
        }

        debug_assert!(active_set_count == self.solver_set_id_pool.id_count());
        debug_assert!(total_body_count == self.body_id_pool.id_count());
        debug_assert!(total_island_count == self.island_id_pool.id_count());

        for color_index in 0..GRAPH_COLOR_COUNT {
            let color = &self.constraint_graph.colors[color_index as usize];
            let mut bit_count = 0;

            total_contact_count += color.convex_contacts.len() as i32;
            for (local_index, &contact_id) in color.convex_contacts.iter().enumerate() {
                let contact = &self.contacts[contact_id as usize];
                debug_assert!(
                    contact.manifold_count() > 0
                        || (contact.flags
                            & (contact_flags::SIM_STOPPED_TOUCHING | contact_flags::SIM_DISJOINT))
                            != 0
                );
                debug_assert!(contact.set_index == AWAKE_SET);
                debug_assert!(contact.color_index == color_index);
                debug_assert!(contact.local_index == local_index as i32);

                if color_index < OVERFLOW_INDEX {
                    bit_count += self.count_dynamic_bodies(
                        &color.body_set,
                        [contact.edges[0].body_id, contact.edges[1].body_id],
                    );
                }
            }

            total_contact_count += color.contacts.len() as i32;
            for (local_index, spec) in color.contacts.iter().enumerate() {
                let contact = &self.contacts[spec.contact_id as usize];
                debug_assert!(
                    contact.manifold_count() > 0
                        || (contact.flags
                            & (contact_flags::SIM_STOPPED_TOUCHING | contact_flags::SIM_DISJOINT))
                            != 0
                );
                debug_assert!(contact.set_index == AWAKE_SET);
                debug_assert!(contact.color_index == color_index);
                debug_assert!(contact.local_index == local_index as i32);

                if color_index < OVERFLOW_INDEX {
                    bit_count += self.count_dynamic_bodies(
                        &color.body_set,
                        [contact.edges[0].body_id, contact.edges[1].body_id],
                    );
                }
            }

            total_joint_count += color.joint_sims.len() as i32;
            for (local_index, joint_sim) in color.joint_sims.iter().enumerate() {
                let joint = &self.joints[joint_sim.joint_id as usize];
                debug_assert!(joint.set_index == AWAKE_SET);
                debug_assert!(joint.color_index == color_index);
                debug_assert!(joint.local_index == local_index as i32);

                if color_index < OVERFLOW_INDEX {
                    bit_count += self.count_dynamic_bodies(
                        &color.body_set,
                        [joint.edges[0].body_id, joint.edges[1].body_id],
                    );
                }
            }

            debug_assert!(bit_count == color.body_set.count_set_bits());
        }

        debug_assert!(total_contact_count == self.contact_id_pool.id_count());
        debug_assert!(total_contact_count == self.broad_phase.pair_set.count());

        debug_assert!(total_joint_count == self.joint_id_pool.id_count());
    }

    fn count_dynamic_bodies(&self, body_set: &BitSet, body_ids: [i32; 2]) -> i32 {
        let mut count = 0;
        for body_id in body_ids {
            let is_dynamic = self.bodies[body_id as usize].type_ == BodyType::Dynamic;
            debug_assert!(body_set.get_bit(body_id as u32) == is_dynamic);
            count += is_dynamic as i32;
        }
        count
    }

    pub fn validate_connectivity(&self) {
        if !cfg!(debug_assertions) {
            return;
        }

        for (body_index, body) in self.bodies.iter().enumerate() {
            if body.id == NULL_INDEX {
                self.body_id_pool.validate_free_id(body_index as i32);
                continue;
            }

            debug_assert!(body.id == body_index as i32);

            let mut contact_key = body.head_contact_key;
            while contact_key != NULL_INDEX {
                let contact = &self.contacts[(contact_key >> 1) as usize];
                if contact.flags & contact_flags::TOUCHING == 0 {
                    debug_assert!(contact.island_id == NULL_INDEX);
                } else if body.set_index != STATIC_SET {
                    debug_assert!(contact.island_id == body.island_id);
                }
                contact_key = contact.edges[(contact_key & 1) as usize].next_key;
            }

            let mut joint_key = body.head_joint_key;
            while joint_key != NULL_INDEX {
                let joint = &self.joints[(joint_key >> 1) as usize];
                let edge_index = (joint_key & 1) as usize;
                let other_body = &self.bodies[joint.edges[edge_index ^ 1].body_id as usize];

                if body.set_index == DISABLED_SET || other_body.set_index == DISABLED_SET {
                    debug_assert!(joint.island_id == NULL_INDEX);
                } else if body.set_index == STATIC_SET {
                    if other_body.set_index == STATIC_SET {
                        debug_assert!(joint.island_id == NULL_INDEX);
                    }
                } else if body.type_ != BodyType::Dynamic && other_body.type_ != BodyType::Dynamic {
                    debug_assert!(joint.island_id == NULL_INDEX);
                } else {
                    debug_assert!(joint.island_id == body.island_id);
                }

                joint_key = joint.edges[edge_index].next_key;
            }
        }
    }

    pub fn validate_contacts(&self) {
        if !cfg!(debug_assertions) {
            return;
        }

        debug_assert!(self.contacts.len() as i32 == self.contact_id_pool.id_capacity());
        let mut allocated_contact_count = 0;

        for (contact_index, contact) in self.contacts.iter().enumerate() {
            if contact.contact_id == NULL_INDEX {
                continue;
            }

            let contact_index = contact_index as i32;
            debug_assert!(contact.contact_id == contact_index);
            allocated_contact_count += 1;

            let touching = contact.flags & contact_flags::TOUCHING != 0;
            let local_index = contact.local_index as usize;

            if contact.set_index == AWAKE_SET && touching {
                debug_assert!((0..GRAPH_COLOR_COUNT).contains(&contact.color_index));
                let color = &self.constraint_graph.colors[contact.color_index as usize];
                if contact.flags & contact_flags::SIM_MESH_CONTACT != 0
                    || contact.color_index == OVERFLOW_INDEX
                {
                    debug_assert!(color.contacts[local_index].contact_id == contact_index);
                } else {
                    debug_assert!(color.convex_contacts[local_index] == contact_index);
                }
            } else {
                if contact.set_index == AWAKE_SET {
                    debug_assert!(contact.color_index == NULL_INDEX);
                    debug_assert!(contact.manifold_count() == 0);
                } else if contact.set_index >= FIRST_SLEEPING_SET {
                    debug_assert!(touching);
                    debug_assert!(contact.manifold_count() > 0);
                } else {
                    debug_assert!(!touching && contact.set_index == DISABLED_SET);
                    debug_assert!(contact.manifold_count() == 0);
                }
                let set = &self.solver_sets[contact.set_index as usize];
                debug_assert!(set.contact_indices[local_index] == contact_index);
            }

            if contact.flags & contact_flags::SIM_MESH_CONTACT != 0 {
                self.validate_triangle_cache(contact);
            }
        }

        debug_assert!(allocated_contact_count == self.contact_id_pool.id_count());
    }

    fn validate_triangle_cache(&self, contact: &Contact) {
        let ContactGeometry::Mesh(mesh_contact) = &contact.geometry else {
            debug_assert!(false, "a mesh contact without a triangle cache");
            return;
        };
        if mesh_contact.triangle_cache.is_empty() {
            return;
        }

        let triangle_count = match &self.shapes[contact.shape_id_a as usize].geometry {
            ShapeGeometry::Mesh { data, .. } => data.triangles.len() as i32,
            ShapeGeometry::HeightField(data) => get_height_field_triangle_count(data),
            _ => {
                debug_assert!(false, "a mesh contact without a mesh");
                return;
            }
        };
        for entry in &mesh_contact.triangle_cache {
            debug_assert!((0..triangle_count).contains(&entry.triangle_index));
        }
    }
}
