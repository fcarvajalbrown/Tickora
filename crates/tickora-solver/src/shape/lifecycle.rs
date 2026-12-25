use super::{
    Shape, ShapeGeometry, create_shape_proxy, destroy_shape_proxy, get_shape_centroid, shape_flags,
};
use crate::constants::{AABB_MARGIN_FRACTION, MAX_SHAPES, linear_slop, max_aabb_margin};
use crate::core::{NULL_INDEX, SECRET_COOKIE};
use crate::geometry::{Capsule, ShapeType, Sphere};
use crate::height_field::{HEIGHT_FIELD_VERSION, HeightFieldData};
use crate::hull::{
    HULL_VERSION, HullData, clone_and_transform_hull, get_hull_points, is_valid_hull,
};
use crate::id::{NULL_SHAPE_ID, ShapeId};
use crate::math_functions::{
    Aabb, Transform, VEC3_ZERO, Vec3, WorldTransform, distance, distance_squared, is_valid_float,
    lerp, min_float, safe_scale,
};
use crate::mesh::{MESH_VERSION, MeshData, is_valid_mesh};
use crate::real::Real;
use crate::solver_set::DISABLED_SET;
use crate::types::{BodyType, ShapeDef};
use crate::world::World;
use std::sync::Arc;

pub fn compute_shape_margin(shape: &Shape) -> Real {
    let margin = match &shape.geometry {
        ShapeGeometry::Sphere(sphere) => sphere.radius,
        ShapeGeometry::Capsule(capsule) => {
            fix!(0.5) * distance(capsule.center2, capsule.center1) + capsule.radius
        }
        ShapeGeometry::Hull(hull) => {
            let points = get_hull_points(hull);
            let mut max_extent_sqr = fix!(0.0);
            for point in points {
                let dist_sqr = distance_squared(*point, hull.center);
                max_extent_sqr = crate::math_functions::max_float(max_extent_sqr, dist_sqr);
            }
            max_extent_sqr.sqrt()
        }
        ShapeGeometry::Mesh { .. } | ShapeGeometry::HeightField(_) => {
            return max_aabb_margin();
        }
    };

    min_float(max_aabb_margin(), AABB_MARGIN_FRACTION * margin)
}

pub(crate) fn create_shape_internal(
    world: &mut World,
    body_index: i32,
    body_transform: WorldTransform,
    def: &ShapeDef,
    geometry: ShapeGeometry,
) -> i32 {
    let shape_id = world.shape_id_pool.alloc_id();

    if shape_id == world.shapes.len() as i32 {
        world.shapes.push(Shape::default());
        world.fat_aabbs.push(Aabb {
            lower_bound: VEC3_ZERO,
            upper_bound: VEC3_ZERO,
        });
    } else {
        debug_assert!(world.shapes[shape_id as usize].id == NULL_INDEX);
    }

    debug_assert!(world.fat_aabbs.len() == world.shapes.len());

    world.fat_aabbs[shape_id as usize] = Aabb {
        lower_bound: VEC3_ZERO,
        upper_bound: VEC3_ZERO,
    };

    let (body_raw_id, body_set_index, body_type, head_shape_id) = {
        let body = &world.bodies[body_index as usize];
        (body.id, body.set_index, body.type_, body.head_shape_id)
    };

    let name_id = world.names.add_name(&def.name);

    {
        let shape = &mut world.shapes[shape_id as usize];
        shape.geometry = geometry;

        shape.id = shape_id;
        shape.body_id = body_raw_id;
        shape.density = def.density;
        shape.explosion_scale = def.explosion_scale;
        shape.filter = def.filter;
        shape.user_data = def.user_data;
        shape.flags = 0;
        if def.enable_sensor_events {
            shape.flags |= shape_flags::ENABLE_SENSOR_EVENTS;
        }
        if def.enable_contact_events {
            shape.flags |= shape_flags::ENABLE_CONTACT_EVENTS;
        }
        if def.enable_custom_filtering {
            shape.flags |= shape_flags::ENABLE_CUSTOM_FILTERING;
        }
        if def.enable_hit_events {
            shape.flags |= shape_flags::ENABLE_HIT_EVENTS;
        }
        if def.enable_pre_solve_events {
            shape.flags |= shape_flags::ENABLE_PRE_SOLVE_EVENTS;
        }
        if def.enable_speculative_contact {
            shape.flags |= shape_flags::ENABLE_SPECULATIVE;
        }
        shape.proxy_key = NULL_INDEX;
        shape.local_centroid = get_shape_centroid(shape);
        shape.aabb_margin = compute_shape_margin(shape);
        shape.aabb = Aabb {
            lower_bound: VEC3_ZERO,
            upper_bound: VEC3_ZERO,
        };
        shape.name_id = name_id;
        shape.generation = shape.generation.wrapping_add(1);

        if def.materials.len() > 1 {
            shape.materials = def.materials.clone();
            shape.material = def.base_material;
        } else if def.materials.len() == 1 {
            shape.material = def.materials[0];
            shape.materials.clear();
        } else {
            shape.material = def.base_material;
            shape.materials.clear();
        }
    }

    if body_set_index != DISABLED_SET {
        let force_pair_creation = def.invoke_contact_creation;
        create_shape_proxy(
            world,
            shape_id,
            body_type,
            body_transform,
            force_pair_creation,
        );
    }

    if head_shape_id != NULL_INDEX {
        world.shapes[head_shape_id as usize].prev_shape_id = shape_id;
    }

    world.shapes[shape_id as usize].prev_shape_id = NULL_INDEX;
    world.shapes[shape_id as usize].next_shape_id = head_shape_id;
    world.bodies[body_index as usize].head_shape_id = shape_id;
    world.bodies[body_index as usize].shape_count += 1;

    if def.is_sensor {
        world.shapes[shape_id as usize].sensor_index = world.sensors.len() as i32;
        world.sensors.push(crate::sensor::Sensor::new(shape_id));
    } else {
        world.shapes[shape_id as usize].sensor_index = NULL_INDEX;
    }

    world.validate_solver_sets();

    shape_id
}

fn create_shape(
    world: &mut World,
    body_id: crate::id::BodyId,
    def: &ShapeDef,
    geometry: ShapeGeometry,
) -> ShapeId {
    use crate::body::{
        body_flags, get_body_full_id, get_body_transform_quick, sync_body_flags,
        update_body_mass_data,
    };

    debug_assert!(def.internal_value == SECRET_COOKIE);
    debug_assert!(is_valid_float(def.density) && def.density >= fix!(0.0));
    debug_assert!(
        is_valid_float(def.base_material.friction) && def.base_material.friction >= fix!(0.0)
    );
    debug_assert!(
        is_valid_float(def.base_material.restitution) && def.base_material.restitution >= fix!(0.0)
    );

    debug_assert!(!world.locked);
    if world.locked {
        return NULL_SHAPE_ID;
    }

    if world.shapes.len() as i32 == MAX_SHAPES && world.shape_id_pool.free_array.is_empty() {
        debug_assert!(false);
        return NULL_SHAPE_ID;
    }

    let body_index = get_body_full_id(world, body_id);
    let shape_type = geometry.shape_type();

    if world.bodies[body_index as usize].type_ != BodyType::Static
        && shape_type == ShapeType::Height
    {
        return NULL_SHAPE_ID;
    }

    world.locked = true;

    let body_transform = get_body_transform_quick(world, &world.bodies[body_index as usize]);

    let shape_id = create_shape_internal(world, body_index, body_transform, def, geometry);

    if shape_id == NULL_INDEX {
        world.locked = false;
        return NULL_SHAPE_ID;
    }

    if def.update_body_mass {
        update_body_mass_data(world, body_index);
    } else if world.bodies[body_index as usize].flags & body_flags::DIRTY_MASS == 0 {
        world.bodies[body_index as usize].flags |= body_flags::DIRTY_MASS;
        sync_body_flags(world, body_index);
    }

    world.validate_solver_sets();

    let id = ShapeId {
        index1: shape_id + 1,
        world0: body_id.world0,
        generation: world.shapes[shape_id as usize].generation,
    };

    world.locked = false;

    id
}

pub fn create_sphere_shape(
    world: &mut World,
    body_id: crate::id::BodyId,
    def: &ShapeDef,
    sphere: &Sphere,
) -> ShapeId {
    create_shape(world, body_id, def, ShapeGeometry::Sphere(*sphere))
}

pub fn create_capsule_shape(
    world: &mut World,
    body_id: crate::id::BodyId,
    def: &ShapeDef,
    capsule: &Capsule,
) -> ShapeId {
    let length_sqr = distance_squared(capsule.center1, capsule.center2);
    if length_sqr <= linear_slop() * linear_slop() {
        let sphere = Sphere {
            center: lerp(capsule.center1, capsule.center2, fix!(0.5)),
            radius: capsule.radius,
        };
        create_shape(world, body_id, def, ShapeGeometry::Sphere(sphere))
    } else {
        create_shape(world, body_id, def, ShapeGeometry::Capsule(*capsule))
    }
}

pub fn create_hull_shape(
    world: &mut World,
    body_id: crate::id::BodyId,
    def: &ShapeDef,
    hull: &HullData,
) -> ShapeId {
    if !is_usable_hull(hull) {
        return NULL_SHAPE_ID;
    }

    let shared = world.hull_database.add(hull);
    create_shared_hull_shape(world, body_id, def, shared)
}

pub fn create_transformed_hull_shape(
    world: &mut World,
    body_id: crate::id::BodyId,
    def: &ShapeDef,
    hull: &HullData,
    transform: Transform,
    scale: Vec3,
) -> ShapeId {
    if !is_usable_hull(hull) {
        return NULL_SHAPE_ID;
    }

    let Some(baked) = clone_and_transform_hull(hull, transform, scale) else {
        return NULL_SHAPE_ID;
    };
    let shared = world.hull_database.add_owned(baked);
    create_shared_hull_shape(world, body_id, def, shared)
}

fn is_usable_hull(hull: &HullData) -> bool {
    debug_assert!(hull.version == HULL_VERSION);
    debug_assert!(hull.hash != 0);
    if hull.version != HULL_VERSION || hull.hash == 0 {
        return false;
    }

    debug_assert!(is_valid_hull(hull));
    true
}

fn create_shared_hull_shape(
    world: &mut World,
    body_id: crate::id::BodyId,
    def: &ShapeDef,
    shared: Arc<HullData>,
) -> ShapeId {
    let geometry = ShapeGeometry::Hull(Arc::clone(&shared));
    let shape_id = create_shape(world, body_id, def, geometry);
    if shape_id == NULL_SHAPE_ID {
        world.hull_database.release(&shared);
    }
    shape_id
}

pub fn create_mesh_shape(
    world: &mut World,
    body_id: crate::id::BodyId,
    def: &ShapeDef,
    mesh: &MeshData,
    scale: Vec3,
) -> ShapeId {
    create_shared_mesh_shape(world, body_id, def, &Arc::new(mesh.clone()), scale)
}

pub fn create_shared_mesh_shape(
    world: &mut World,
    body_id: crate::id::BodyId,
    def: &ShapeDef,
    mesh: &Arc<MeshData>,
    scale: Vec3,
) -> ShapeId {
    debug_assert!(mesh.version == MESH_VERSION);
    debug_assert!(mesh.hash != 0);
    if mesh.version != MESH_VERSION || mesh.hash == 0 {
        return NULL_SHAPE_ID;
    }

    debug_assert!(is_valid_mesh(Some(mesh)));

    create_shape(
        world,
        body_id,
        def,
        ShapeGeometry::Mesh {
            data: Arc::clone(mesh),
            scale: safe_scale(scale),
        },
    )
}

pub fn create_height_field_shape(
    world: &mut World,
    body_id: crate::id::BodyId,
    def: &ShapeDef,
    height_field: &HeightFieldData,
) -> ShapeId {
    debug_assert!(height_field.version == HEIGHT_FIELD_VERSION);
    debug_assert!(height_field.hash != 0);
    if height_field.version != HEIGHT_FIELD_VERSION || height_field.hash == 0 {
        return NULL_SHAPE_ID;
    }

    create_shape(
        world,
        body_id,
        def,
        ShapeGeometry::HeightField(Arc::new(height_field.clone())),
    )
}

pub fn get_shape(world: &World, shape_id: ShapeId) -> i32 {
    let id = shape_id.index1 - 1;
    let shape = &world.shapes[id as usize];
    debug_assert!(shape.id == id && shape.generation == shape_id.generation);
    id
}

pub fn shape_is_valid(world: &World, id: ShapeId) -> bool {
    if id.world0 != world.world_id {
        return false;
    }

    if id.index1 < 1 || (world.shapes.len() as i32) < id.index1 {
        return false;
    }
    let shape = &world.shapes[(id.index1 - 1) as usize];
    if shape.id == NULL_INDEX {
        return false;
    }
    shape.generation == id.generation
}

pub fn shape_get_hull(world: &World, shape_id: ShapeId) -> Option<&HullData> {
    let index = get_shape(world, shape_id);
    match &world.shapes[index as usize].geometry {
        ShapeGeometry::Hull(hull) => Some(hull.as_ref()),
        _ => {
            debug_assert!(false, "shape is not a hull");
            None
        }
    }
}

pub(crate) fn destroy_shape_allocation_for_shape_change(world: &mut World, shape_index: i32) {
    if matches!(
        world.shapes[shape_index as usize].geometry,
        ShapeGeometry::Hull(_)
    ) {
        let geometry = std::mem::take(&mut world.shapes[shape_index as usize].geometry);
        if let ShapeGeometry::Hull(rc) = &geometry {
            world.hull_database.release(rc);
        }
    }
}

pub(crate) fn destroy_shape_allocations(world: &mut World, shape_index: i32) {
    destroy_shape_allocation_for_shape_change(world, shape_index);
    let shape = &mut world.shapes[shape_index as usize];
    shape.geometry = ShapeGeometry::default();
    shape.materials.clear();
}

pub(crate) fn destroy_shape_internal(
    world: &mut World,
    shape_index: i32,
    body_index: i32,
    wake_bodies: bool,
) {
    let (prev_shape_id, next_shape_id, sensor_index) = {
        let shape = &world.shapes[shape_index as usize];
        (shape.prev_shape_id, shape.next_shape_id, shape.sensor_index)
    };

    if prev_shape_id != NULL_INDEX {
        world.shapes[prev_shape_id as usize].next_shape_id = next_shape_id;
    }
    if next_shape_id != NULL_INDEX {
        world.shapes[next_shape_id as usize].prev_shape_id = prev_shape_id;
    }
    if shape_index == world.bodies[body_index as usize].head_shape_id {
        world.bodies[body_index as usize].head_shape_id = next_shape_id;
    }
    world.bodies[body_index as usize].shape_count -= 1;

    {
        let (shapes, broad_phase) = (&mut world.shapes, &mut world.broad_phase);
        destroy_shape_proxy(&mut shapes[shape_index as usize], broad_phase);
    }

    let mut contact_key = world.bodies[body_index as usize].head_contact_key;
    while contact_key != NULL_INDEX {
        let contact_id = contact_key >> 1;
        let edge_index = contact_key & 1;
        let next_key = world.contacts[contact_id as usize].edges[edge_index as usize].next_key;
        let shape_id_a = world.contacts[contact_id as usize].shape_id_a;
        let shape_id_b = world.contacts[contact_id as usize].shape_id_b;
        contact_key = next_key;

        if shape_id_a == shape_index || shape_id_b == shape_index {
            crate::contact::destroy_contact(world, contact_id, wake_bodies);
        }
    }

    if sensor_index != NULL_INDEX {
        crate::sensor::destroy_sensor(world, shape_index);
    }

    destroy_shape_allocations(world, shape_index);

    world.shape_id_pool.free_id(shape_index);
    world.shapes[shape_index as usize].id = NULL_INDEX;

    world.validate_solver_sets();
}

pub fn destroy_shape(world: &mut World, shape_id: ShapeId, update_body_mass: bool) {
    debug_assert!(!world.locked);
    if world.locked {
        return;
    }

    world.locked = true;

    let shape_index = get_shape(world, shape_id);
    let body_index = world.shapes[shape_index as usize].body_id;

    destroy_shape_internal(world, shape_index, body_index, true);

    if update_body_mass {
        crate::body::update_body_mass_data(world, body_index);
    }

    world.locked = false;
}
