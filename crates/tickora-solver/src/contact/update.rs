use super::mesh_contact::{apply_mesh_hit_flags, compute_mesh_manifolds};
use super::{ContactCache, ContactGeometry, ConvexContact, contact_flags};
use crate::constants::MAX_MANIFOLD_POINTS;
use crate::core::NULL_INDEX;
use crate::distance::SimplexCache;
use crate::geometry::ShapeType;
use crate::id::ShapeId;
use crate::manifold::{
    LocalManifold, Manifold, ManifoldPoint, SatCache, collide_capsule_and_sphere, collide_capsules,
    collide_hull_and_capsule, collide_hull_and_sphere, collide_hulls, collide_spheres,
    make_feature_id,
};
use crate::math_functions::{
    WorldTransform, add, inv_mul_world_transforms, make_matrix_from_quat, max_float, mul_mv, neg,
    offset_pos, rotate_vector, sub, sub_pos,
};
use crate::real::Real;
use crate::shape::{Shape, ShapeGeometry, shape_flags};
use crate::world::World;

fn convex_cache(geometry: &mut ContactGeometry) -> &mut ContactCache {
    match geometry {
        ContactGeometry::Convex(convex) => &mut convex.cache,
        ContactGeometry::Mesh(_) => geometry.as_convex_cache(),
    }
}

impl ContactGeometry {
    fn as_convex_cache(&mut self) -> &mut ContactCache {
        *self = ContactGeometry::Convex(ConvexContact::default());
        match self {
            ContactGeometry::Convex(c) => &mut c.cache,
            ContactGeometry::Mesh(_) => unreachable!(),
        }
    }
}

fn ensure_sat_cache(cache: &mut ContactCache) -> &mut SatCache {
    if !matches!(cache, ContactCache::Sat(_)) {
        *cache = ContactCache::Sat(SatCache::default());
    }
    match cache {
        ContactCache::Sat(s) => s,
        ContactCache::Simplex(_) => unreachable!(),
    }
}

fn ensure_simplex_cache(cache: &mut ContactCache) -> &mut SimplexCache {
    if !matches!(cache, ContactCache::Simplex(_)) {
        *cache = ContactCache::Simplex(SimplexCache::default());
    }
    match cache {
        ContactCache::Simplex(s) => s,
        ContactCache::Sat(_) => unreachable!(),
    }
}

fn shape_rolling_radius(geometry: &ShapeGeometry) -> Real {
    match geometry {
        ShapeGeometry::Sphere(s) => s.radius,
        ShapeGeometry::Capsule(c) => c.radius,
        ShapeGeometry::Hull(h) => fix!(0.25) * h.inner_radius,
        _ => fix!(0.0),
    }
}

fn compute_convex_manifold(
    world: &mut World,

    contact_id: i32,
    shape_a: &Shape,
    xf_a: WorldTransform,
    shape_b: &Shape,
    xf_b: WorldTransform,
) -> bool {
    let geom_a = &shape_a.geometry;
    let geom_b = &shape_b.geometry;
    let type_a = geom_a.shape_type();
    let type_b = geom_b.shape_type();

    let mut geom_manifold = LocalManifold::default();
    let capacity = MAX_MANIFOLD_POINTS as i32;
    let transform_b_to_a = inv_mul_world_transforms(xf_a, xf_b);

    match type_a {
        ShapeType::Sphere => {
            debug_assert!(type_b == ShapeType::Sphere);
            let ShapeGeometry::Sphere(sphere_a) = geom_a else {
                unreachable!()
            };
            let ShapeGeometry::Sphere(sphere_b) = geom_b else {
                unreachable!()
            };
            collide_spheres(
                &mut geom_manifold,
                capacity,
                sphere_a,
                sphere_b,
                transform_b_to_a,
            );
        }
        ShapeType::Capsule => {
            let ShapeGeometry::Capsule(capsule_a) = geom_a else {
                unreachable!()
            };
            if type_b == ShapeType::Sphere {
                let ShapeGeometry::Sphere(sphere_b) = geom_b else {
                    unreachable!()
                };
                collide_capsule_and_sphere(
                    &mut geom_manifold,
                    capacity,
                    capsule_a,
                    sphere_b,
                    transform_b_to_a,
                );
            } else {
                debug_assert!(type_b == ShapeType::Capsule);
                let ShapeGeometry::Capsule(capsule_b) = geom_b else {
                    unreachable!()
                };
                collide_capsules(
                    &mut geom_manifold,
                    capacity,
                    capsule_a,
                    capsule_b,
                    transform_b_to_a,
                );
            }
        }
        ShapeType::Hull => {
            debug_assert!(type_a == ShapeType::Hull);
            let ShapeGeometry::Hull(hull_a) = geom_a else {
                unreachable!()
            };
            let cache = convex_cache(&mut world.contacts[contact_id as usize].geometry);

            if type_b == ShapeType::Sphere {
                let ShapeGeometry::Sphere(sphere_b) = geom_b else {
                    unreachable!()
                };
                let simplex = ensure_simplex_cache(cache);
                collide_hull_and_sphere(
                    &mut geom_manifold,
                    capacity,
                    hull_a,
                    sphere_b,
                    transform_b_to_a,
                    simplex,
                );
            } else if type_b == ShapeType::Capsule {
                let ShapeGeometry::Capsule(capsule_b) = geom_b else {
                    unreachable!()
                };
                let simplex = ensure_simplex_cache(cache);
                collide_hull_and_capsule(
                    &mut geom_manifold,
                    capacity,
                    hull_a,
                    capsule_b,
                    transform_b_to_a,
                    simplex,
                );
            } else {
                debug_assert!(type_b == ShapeType::Hull);
                let ShapeGeometry::Hull(hull_b) = geom_b else {
                    unreachable!()
                };
                let sat = ensure_sat_cache(cache);
                collide_hulls(
                    &mut geom_manifold,
                    capacity,
                    hull_a,
                    hull_b,
                    transform_b_to_a,
                    sat,
                );
                world.task_contexts[0].sat_call_count += 1;
                world.task_contexts[0].sat_cache_hit_count += sat.hit as i32;
            }
        }
        _ => {
            debug_assert!(false, "compute_convex_manifold expects convex types");
            return false;
        }
    }

    if geom_manifold.point_count == 0 {
        world.contacts[contact_id as usize].manifolds.clear();
        return false;
    }

    let mut old_points: [ManifoldPoint; MAX_MANIFOLD_POINTS];
    let old_count;
    {
        let contact = &mut world.contacts[contact_id as usize];
        if contact.manifolds.is_empty() {
            contact.manifolds.push(Manifold::default());
            old_points = [ManifoldPoint::default(); MAX_MANIFOLD_POINTS];
            old_count = 0;
        } else {
            old_count = contact.manifolds[0].point_count;
            old_points = contact.manifolds[0].points;
        }
    }

    let matrix_a = make_matrix_from_quat(xf_a.q);
    {
        let manifold = &mut world.contacts[contact_id as usize].manifolds[0];
        debug_assert!(
            0 < geom_manifold.point_count
                && geom_manifold.point_count as usize <= MAX_MANIFOLD_POINTS
        );
        manifold.point_count = geom_manifold.point_count;
        manifold.normal = mul_mv(matrix_a, geom_manifold.normal);

        for i in 0..geom_manifold.point_count as usize {
            let source = &geom_manifold.points[i];
            let target = &mut manifold.points[i];
            target.anchor_a = mul_mv(matrix_a, source.point);
            target.anchor_b = add(target.anchor_a, sub_pos(xf_a.p, xf_b.p));
            target.separation = source.separation;
            target.feature_id = make_feature_id(source.pair);
            target.triangle_index = NULL_INDEX;
            target.normal_velocity = fix!(0.0);
        }

        for i in 0..geom_manifold.point_count as usize {
            let pt2_feature = manifold.points[i].feature_id;
            let mut matched_impulse = fix!(0.0);
            let mut persisted = false;

            for old in old_points.iter_mut().take(old_count as usize) {
                if pt2_feature == old.feature_id {
                    matched_impulse = old.normal_impulse;
                    persisted = true;
                    old.feature_id = u32::MAX;
                    break;
                }
            }

            let pt2 = &mut manifold.points[i];
            pt2.total_normal_impulse = fix!(0.0);
            pt2.persisted = persisted;
            pt2.normal_impulse = if persisted {
                matched_impulse
            } else {
                fix!(0.0)
            };
        }
    }

    true
}

fn update_convex_contact(
    world: &mut World,

    contact_id: i32,
    shape_a: &Shape,
    xf_a: WorldTransform,
    shape_b: &Shape,
    xf_b: WorldTransform,
    flip: bool,
) -> bool {
    let touching = compute_convex_manifold(world, contact_id, shape_a, xf_a, shape_b, xf_b);

    if !touching {
        debug_assert!(world.contacts[contact_id as usize].manifolds.is_empty());
        return false;
    }

    debug_assert!(world.contacts[contact_id as usize].manifold_count() == 1);

    if flip {
        let manifold = &mut world.contacts[contact_id as usize].manifolds[0];
        manifold.normal = neg(manifold.normal);
        for i in 0..manifold.point_count as usize {
            let mp = &mut manifold.points[i];
            std::mem::swap(&mut mp.anchor_a, &mut mp.anchor_b);
        }
    }

    let material_a = shape_a.get_material(0);
    let material_b = shape_b.get_material(0);

    let friction_cb = world
        .friction_callback
        .unwrap_or(crate::world::default_friction_callback);
    let restitution_cb = world
        .restitution_callback
        .unwrap_or(crate::world::default_restitution_callback);

    world.contacts[contact_id as usize].friction = friction_cb(
        material_a.friction,
        material_a.user_material_id,
        material_b.friction,
        material_b.user_material_id,
    );
    world.contacts[contact_id as usize].restitution = restitution_cb(
        material_a.restitution,
        material_a.user_material_id,
        material_b.restitution,
        material_b.user_material_id,
    );

    if material_a.rolling_resistance > fix!(0.0) || material_b.rolling_resistance > fix!(0.0) {
        let radius_a = shape_rolling_radius(&shape_a.geometry);
        let radius_b = shape_rolling_radius(&shape_b.geometry);
        let max_radius = max_float(radius_a, radius_b);
        world.contacts[contact_id as usize].rolling_resistance =
            max_float(material_a.rolling_resistance, material_b.rolling_resistance) * max_radius;
    } else {
        world.contacts[contact_id as usize].rolling_resistance = fix!(0.0);
    }

    let tangent_velocity_a = rotate_vector(xf_a.q, material_a.tangent_velocity);
    let tangent_velocity_b = rotate_vector(xf_b.q, material_b.tangent_velocity);
    world.contacts[contact_id as usize].tangent_velocity =
        sub(tangent_velocity_a, tangent_velocity_b);

    if let Some(pre_solve) = world.pre_solve_fcn
        && (world.contacts[contact_id as usize].flags & contact_flags::SIM_ENABLE_PRE_SOLVE_EVENTS)
            != 0
    {
        let ctx = world.pre_solve_context;
        let world_id = world.world_id;
        let shape_id_a = ShapeId {
            index1: shape_a.id + 1,
            world0: world_id,
            generation: shape_a.generation,
        };
        let shape_id_b = ShapeId {
            index1: shape_b.id + 1,
            world0: world_id,
            generation: shape_b.generation,
        };
        let point = offset_pos(
            xf_a.p,
            world.contacts[contact_id as usize].manifolds[0].points[0].anchor_a,
        );
        let normal = world.contacts[contact_id as usize].manifolds[0].normal;
        let still_touching = pre_solve(shape_id_a, shape_id_b, point, normal, ctx);
        if !still_touching {
            let contact = &mut world.contacts[contact_id as usize];
            contact.manifolds.clear();
            contact.flags &= !contact_flags::RELATIVE_TRANSFORM_VALID;
            return false;
        }
    }

    if (shape_a.flags & shape_flags::ENABLE_HIT_EVENTS) != 0
        || (shape_b.flags & shape_flags::ENABLE_HIT_EVENTS) != 0
    {
        world.contacts[contact_id as usize].flags |= contact_flags::SIM_ENABLE_HIT_EVENT;
    } else {
        world.contacts[contact_id as usize].flags &= !contact_flags::SIM_ENABLE_HIT_EVENT;
    }

    true
}

pub fn update_contact(
    world: &mut World,

    contact_id: i32,
    shape_id_a: i32,
    local_center_a: crate::math_functions::Vec3,
    xf_a: WorldTransform,
    shape_id_b: i32,
    local_center_b: crate::math_functions::Vec3,
    xf_b: WorldTransform,
    is_fast: bool,
) -> bool {
    let type_a = world.shapes[shape_id_a as usize].shape_type();

    let touching = if type_a == ShapeType::Mesh || type_a == ShapeType::Height {
        let shape_a = std::mem::take(&mut world.shapes[shape_id_a as usize]);
        let shape_b = world.shapes[shape_id_b as usize].clone();
        let touching =
            compute_mesh_manifolds(world, contact_id, &shape_a, xf_a, &shape_b, xf_b, is_fast);
        apply_mesh_hit_flags(world, contact_id, &shape_a, &shape_b);
        world.shapes[shape_id_a as usize] = shape_a;
        debug_assert!(
            (touching && !world.contacts[contact_id as usize].manifolds.is_empty())
                || (!touching && world.contacts[contact_id as usize].manifolds.is_empty())
        );
        touching
    } else {
        let shapes = std::mem::take(&mut world.shapes);
        let shape_a = &shapes[shape_id_a as usize];
        let shape_b = &shapes[shape_id_b as usize];
        let touching =
            update_convex_contact(world, contact_id, shape_a, xf_a, shape_b, xf_b, false);
        world.shapes = shapes;
        touching
    };

    if touching {
        let center_a = rotate_vector(xf_a.q, local_center_a);
        let center_b = rotate_vector(xf_b.q, local_center_b);
        let contact = &mut world.contacts[contact_id as usize];
        for manifold in &mut contact.manifolds {
            for j in 0..manifold.point_count as usize {
                let mp = &mut manifold.points[j];
                mp.anchor_a = sub(mp.anchor_a, center_a);
                mp.anchor_b = sub(mp.anchor_b, center_b);
            }
        }
        contact.flags |= contact_flags::SIM_TOUCHING;
    } else {
        world.contacts[contact_id as usize].flags &= !contact_flags::SIM_TOUCHING;
    }

    touching
}
