use tickora_core::hash::StateHasher;
use tickora_solver::body::get_body_sim;
use tickora_solver::contact::{Contact, ContactCache, ContactGeometry};
use tickora_solver::core::NULL_INDEX;
use tickora_solver::id::BodyId;
use tickora_solver::joint::{JointSim, JointUnion, get_joint_full_id, get_joint_sim_ref};
use tickora_solver::math_functions::{Quat, Vec3};
use tickora_solver::real::Real;
use tickora_solver::solver_set::AWAKE_SET;

use crate::world::PhysicsWorld;

fn reals<const N: usize>(hasher: &mut StateHasher, values: [Real; N]) {
    for value in values {
        hasher.write_i64(value.raw());
    }
}

fn vector(hasher: &mut StateHasher, v: Vec3) {
    reals(hasher, [v.x, v.y, v.z]);
}

fn turn(hasher: &mut StateHasher, q: Quat) {
    vector(hasher, q.v);
    reals(hasher, [q.s]);
}

fn cache(hasher: &mut StateHasher, cache: &ContactCache) {
    match cache {
        ContactCache::Sat(sat) => {
            hasher.write_u8(0);
            reals(hasher, [sat.separation]);
            hasher.write_bytes(&[sat.type_, sat.index_a, sat.index_b, sat.hit]);
        }
        ContactCache::Simplex(simplex) => {
            hasher.write_u8(1);
            reals(hasher, [simplex.metric]);
            hasher.write_u32(u32::from(simplex.count));
            hasher.write_bytes(&simplex.index_a);
            hasher.write_bytes(&simplex.index_b);
        }
    }
}

fn joint(hasher: &mut StateHasher, joint: &JointSim) {
    match &joint.union_ {
        JointUnion::Revolute(it) => {
            vector(hasher, it.linear_impulse);
            reals(hasher, [it.perp_impulse.x, it.perp_impulse.y]);
            reals(hasher, [it.motor_impulse, it.lower_impulse]);
            reals(hasher, [it.upper_impulse, it.max_motor_torque]);
            reals(hasher, [it.motor_speed, it.lower_angle, it.upper_angle]);
        }
        JointUnion::Prismatic(it) => {
            vector(hasher, it.angular_impulse);
            reals(hasher, [it.perp_impulse.x, it.perp_impulse.y]);
            reals(hasher, [it.motor_impulse, it.lower_impulse]);
            reals(hasher, [it.upper_impulse, it.max_motor_force]);
            reals(
                hasher,
                [it.motor_speed, it.lower_translation, it.upper_translation],
            );
        }
        JointUnion::Distance(it) => {
            reals(hasher, [it.max_length, it.upper_impulse]);
            reals(hasher, [it.lower_impulse, it.impulse]);
        }
        _ => {}
    }
}

fn contact(hasher: &mut StateHasher, contact: &Contact) {
    for value in [
        contact.contact_id,
        contact.shape_id_a,
        contact.shape_id_b,
        contact.set_index,
        contact.color_index,
        contact.local_index,
    ] {
        hasher.write_i32(value);
    }
    hasher.write_u32(contact.flags);
    turn(hasher, contact.cached_rotation_a);
    turn(hasher, contact.cached_rotation_b);
    vector(hasher, contact.cached_relative_pose.p);
    turn(hasher, contact.cached_relative_pose.q);
    match &contact.geometry {
        ContactGeometry::Convex(convex) => cache(hasher, &convex.cache),
        ContactGeometry::Mesh(mesh) => {
            vector(hasher, mesh.query_bounds.lower_bound);
            vector(hasher, mesh.query_bounds.upper_bound);
            for triangle in &mesh.triangle_cache {
                hasher.write_i32(triangle.triangle_index);
                cache(hasher, &triangle.cache);
            }
        }
    }
    hasher.write_u64(contact.manifolds.len() as u64);
    for manifold in &contact.manifolds {
        vector(hasher, manifold.normal);
        vector(hasher, manifold.friction_impulse);
        vector(hasher, manifold.rolling_impulse);
        reals(hasher, [manifold.twist_impulse]);
        hasher.write_i32(manifold.point_count);
        for point in &manifold.points[..manifold.point_count as usize] {
            vector(hasher, point.anchor_a);
            vector(hasher, point.anchor_b);
            reals(
                hasher,
                [
                    point.separation,
                    point.base_separation,
                    point.normal_impulse,
                    point.normal_velocity,
                ],
            );
            hasher.write_u32(point.feature_id);
            hasher.write_i32(point.triangle_index);
            hasher.write_bool(point.persisted);
        }
    }
}

impl PhysicsWorld {
    fn hash_body(&self, id: BodyId, hasher: &mut StateHasher) {
        let index = id.index1 - 1;
        let body = &self.solver.bodies[index as usize];
        let sim = get_body_sim(&self.solver, index);
        hasher.write_i32(index);
        hasher.write_i32(body.set_index);
        hasher.write_i32(body.local_index);
        hasher.write_u32(body.flags);
        reals(hasher, [body.sleep_time, body.sleep_velocity, body.mass]);
        vector(hasher, sim.transform.p);
        turn(hasher, sim.transform.q);
        vector(hasher, sim.center);
        turn(hasher, sim.rotation0);
        vector(hasher, sim.center0);
        vector(hasher, sim.force);
        vector(hasher, sim.torque);
        reals(hasher, [sim.gravity_scale]);
        if body.set_index == AWAKE_SET {
            let set = &self.solver.solver_sets[AWAKE_SET as usize];
            let state = &set.body_states[body.local_index as usize];
            vector(hasher, state.linear_velocity);
            vector(hasher, state.angular_velocity);
        }
        let mut shape = body.head_shape_id;
        while shape != NULL_INDEX {
            let around = self.solver.fat_aabbs[shape as usize];
            hasher.write_i32(shape);
            vector(hasher, around.lower_bound);
            vector(hasher, around.upper_bound);
            shape = self.solver.shapes[shape as usize].next_shape_id;
        }
    }

    pub fn hash_into(&self, hasher: &mut StateHasher) {
        vector(hasher, self.solver.gravity);
        hasher.write_u64(self.level_print);
        hasher.write_u64(self.bodies.len() as u64);
        for (entity, entry) in &self.bodies {
            hasher.write_u32(entity.index());
            hasher.write_u32(entity.generation());
            hasher.write_u64(entry.print);
            self.hash_body(entry.id, hasher);
        }
        let alive = |contact: &&Contact| contact.contact_id != NULL_INDEX;
        for one in self.solver.contacts.iter().filter(alive) {
            contact(hasher, one);
        }
        for (entity, hung) in &self.hung {
            hasher.write_u32(entity.index());
            let id = get_joint_full_id(&self.solver, hung.joint);
            joint(hasher, get_joint_sim_ref(&self.solver, id));
        }
        for (entity, tied) in &self.tied {
            hasher.write_u32(entity.index());
            hasher.write_u32(tied.thing.index());
            let id = get_joint_full_id(&self.solver, tied.joint);
            joint(hasher, get_joint_sim_ref(&self.solver, id));
        }
    }

    pub fn state_hash(&self) -> u64 {
        let mut hasher = StateHasher::new();
        self.hash_into(&mut hasher);
        hasher.finish()
    }
}

#[cfg(test)]
mod tests {
    use tickora_core::ecs::Entity;
    use tickora_core::fx::Fx;
    use tickora_core::noise::Location;
    use tickora_solver::body::get_body_sim_mut;
    use tickora_solver::world::World;

    use super::*;
    use crate::{BodySetup, Placed, Placement, Shape};

    fn cm(value: i32) -> Fx {
        Fx::from_int(value)
    }

    fn cube(half: i32) -> Vec<Placed> {
        let half = Location::new(cm(half), cm(half), cm(half));
        vec![Placed::from(Shape::Box { half })]
    }

    fn scene(mass: i32) -> PhysicsWorld {
        let mut world = PhysicsWorld::new();
        let up = |z| Placement::at(Location::new(Fx::ZERO, Fx::ZERO, cm(z)));
        let floor = BodySetup::fixed(cube(50));
        world.spawn_body(Entity::new(0, 0), floor, up(-50)).unwrap();
        let loose = BodySetup::loose(cube(10), cm(mass));
        world.spawn_body(Entity::new(1, 0), loose, up(11)).unwrap();
        for _ in 0..20 {
            world.step();
        }
        world
    }

    fn loose_index(world: &PhysicsWorld) -> i32 {
        world.bodies[&Entity::new(1, 0)].id.index1 - 1
    }

    #[test]
    fn the_hash_moves_with_every_value_that_is_kept() {
        let one = Real::from_raw(1);
        let still = scene(5).state_hash();
        assert_eq!(scene(5).state_hash(), still);
        assert_ne!(scene(6).state_hash(), still);
        type Change = fn(&mut World, i32, Real);
        let changes: [(&str, Change); 14] = [
            ("place", |w, b, one| {
                get_body_sim_mut(w, b).transform.p.x += one
            }),
            ("turn", |w, b, one| {
                get_body_sim_mut(w, b).transform.q.v.z += one
            }),
            ("middle", |w, b, one| get_body_sim_mut(w, b).center.y += one),
            ("force", |w, b, one| get_body_sim_mut(w, b).force.y += one),
            ("speed", |w, b, one| {
                let at = w.bodies[b as usize].local_index as usize;
                w.solver_sets[AWAKE_SET as usize].body_states[at]
                    .linear_velocity
                    .x += one;
            }),
            ("spin", |w, b, one| {
                let at = w.bodies[b as usize].local_index as usize;
                w.solver_sets[AWAKE_SET as usize].body_states[at]
                    .angular_velocity
                    .x += one;
            }),
            ("sleep timer", |w, b, one| {
                w.bodies[b as usize].sleep_time += one
            }),
            ("mass", |w, b, one| w.bodies[b as usize].mass += one),
            ("flags", |w, b, _| w.bodies[b as usize].flags ^= 1 << 30),
            ("gravity", |w, _, one| w.gravity.z += one),
            ("space around", |w, b, one| {
                let shape = w.bodies[b as usize].head_shape_id;
                w.fat_aabbs[shape as usize].upper_bound.z += one;
            }),
            ("push", |w, _, one| {
                w.contacts[0].manifolds[0].points[0].normal_impulse += one;
            }),
            ("rub", |w, _, one| {
                w.contacts[0].manifolds[0].friction_impulse.x += one
            }),
            ("contact flags", |w, _, _| w.contacts[0].flags ^= 1 << 30),
        ];
        for (name, change) in changes {
            let mut world = scene(5);
            let body = loose_index(&world);
            change(&mut world.solver, body, one);
            assert_ne!(world.state_hash(), still, "{name}");
        }
    }
}
