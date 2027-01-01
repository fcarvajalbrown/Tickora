use std::collections::BTreeMap;

use tickora_core::ecs::{EcsError, Entity, World as Entities};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_solver::body::{
    body_apply_mass_from_shapes, body_compute_aabb, body_get_angular_velocity,
    body_get_linear_velocity, body_get_local_center, body_get_local_rotational_inertia,
    body_get_transform, body_is_awake, body_set_angular_velocity, body_set_linear_velocity,
    body_set_mass_data, create_body, destroy_body,
};
use tickora_solver::geometry::SurfaceMaterial;
use tickora_solver::id::{BodyId, ShapeId};
use tickora_solver::math_functions::{VEC3_ONE, Vec3};
use tickora_solver::real::Real;
use tickora_solver::shape::{
    create_capsule_shape, create_hull_shape, create_mesh_shape, create_shared_mesh_shape,
    create_sphere_shape,
};
use tickora_solver::types::{BodyDef, Filter, ShapeDef, WorldDef};
use tickora_solver::world::World;

use crate::body::{Body, BodySetup, Mobility};
use crate::error::PhysicsError;
use crate::hung::Hung;
use crate::level::CollisionLevel;
use crate::material::{CollisionProfile, PhysicalMaterial};
use crate::query::Channel;
use crate::shape::{Geometry, Placement, mass_of};
use crate::tied::Tied;
use crate::turn::Rotation;
use crate::units::{centimetres, metres, plain, solver_plain, to_fx, to_metres, to_real};

pub(crate) const TICK: Real = Real::from_raw(Real::ONE.raw() / 60);
const SUBSTEPS: i32 = 4;
const GRAVITY_CM: i32 = 981;
const TOP_SPEED: Real = Real::from_int(50);
pub(crate) const QUERY_BIT: u64 = 1 << 63;
const LOOSE_BIT: u64 = 1 << 62;
const PIECES: i32 = -1;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Entry {
    pub id: BodyId,
    pub setup: BodySetup,
    pub print: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum LevelPiece {
    Mesh(usize),
    Solid(u32),
}

#[derive(Debug)]
pub struct PhysicsWorld {
    pub(crate) solver: World,
    pub(crate) bodies: BTreeMap<Entity, Entry>,
    pub(crate) hung: BTreeMap<Entity, Hung>,
    pub(crate) tied: BTreeMap<Entity, Tied>,
    pub(crate) materials: Vec<PhysicalMaterial>,
    pub(crate) level: Option<CollisionLevel>,
    pub(crate) level_print: u64,
    pub(crate) level_bodies: Vec<BodyId>,
    pub(crate) level_pieces: BTreeMap<i32, LevelPiece>,
}

impl Default for PhysicsWorld {
    fn default() -> PhysicsWorld {
        PhysicsWorld::new()
    }
}

fn filter(profile: &CollisionProfile) -> Filter {
    let bodies = if profile.bodies {
        Channel::Bodies.bit()
    } else {
        0
    };
    Filter {
        category_bits: u64::from(profile.bits()),
        mask_bits: QUERY_BIT | bodies,
        group_index: 0,
    }
}

pub(crate) fn loose_filter(profile: &CollisionProfile) -> Filter {
    let mut meets = filter(profile);
    meets.category_bits |= LOOSE_BIT;
    meets
}

fn owner_code(entity: Entity) -> u64 {
    u64::from(entity.generation()) << 32 | u64::from(entity.index())
}

pub(crate) fn owner(code: u64) -> Entity {
    Entity::new(code as u32, (code >> 32) as u32)
}

impl PhysicsWorld {
    pub fn new() -> PhysicsWorld {
        PhysicsWorld::with_gravity(Fx::from_int(GRAVITY_CM))
    }

    pub fn with_gravity(down: Fx) -> PhysicsWorld {
        let solver = World::new(&WorldDef {
            gravity: Vec3 {
                x: Real::ZERO,
                y: Real::ZERO,
                z: -to_metres(down),
            },
            maximum_linear_speed: TOP_SPEED,
            ..WorldDef::default()
        });
        PhysicsWorld {
            solver,
            bodies: BTreeMap::new(),
            hung: BTreeMap::new(),
            tied: BTreeMap::new(),
            materials: Vec::new(),
            level: None,
            level_print: 0,
            level_bodies: Vec::new(),
            level_pieces: BTreeMap::new(),
        }
    }

    pub(crate) fn surface(&mut self, material: &PhysicalMaterial) -> SurfaceMaterial {
        let known = self.materials.iter().position(|one| one == material);
        let index = known.unwrap_or_else(|| {
            self.materials.push(material.clone());
            self.materials.len() - 1
        });
        SurfaceMaterial {
            friction: to_real(material.friction),
            restitution: to_real(material.restitution),
            user_material_id: index as u64,
            ..SurfaceMaterial::default()
        }
    }

    pub(crate) fn add_shape(
        &mut self,
        body: BodyId,
        def: &ShapeDef,
        geometry: &Geometry,
    ) -> ShapeId {
        match geometry {
            Geometry::Sphere(ball) => create_sphere_shape(&mut self.solver, body, def, ball),
            Geometry::Capsule(capsule) => {
                create_capsule_shape(&mut self.solver, body, def, capsule)
            }
            Geometry::Hull(hull) => create_hull_shape(&mut self.solver, body, def, hull),
        }
    }

    pub fn spawn_body(
        &mut self,
        entity: Entity,
        setup: BodySetup,
        place: Placement,
    ) -> Result<(), PhysicsError> {
        let meets = if setup.mobility == Mobility::Dynamic {
            loose_filter(&setup.profile)
        } else {
            filter(&setup.profile)
        };
        self.spawn_meeting(entity, setup, place, meets)
    }

    pub(crate) fn spawn_among_loose_things(
        &mut self,
        entity: Entity,
        setup: BodySetup,
        place: Placement,
    ) -> Result<(), PhysicsError> {
        let meets = Filter {
            mask_bits: QUERY_BIT | LOOSE_BIT,
            ..filter(&setup.profile)
        };
        self.spawn_meeting(entity, setup, place, meets)
    }

    pub fn spawn_piece(
        &mut self,
        entity: Entity,
        setup: BodySetup,
        place: Placement,
    ) -> Result<(), PhysicsError> {
        let meets = Filter {
            category_bits: Channel::Bodies.bit(),
            mask_bits: Channel::Bodies.bit(),
            group_index: PIECES,
        };
        self.spawn_meeting(entity, setup, place, meets)
    }

    fn spawn_meeting(
        &mut self,
        entity: Entity,
        setup: BodySetup,
        place: Placement,
        meets: Filter,
    ) -> Result<(), PhysicsError> {
        if self.bodies.contains_key(&entity) {
            return Err(PhysicsError::Taken);
        }
        setup.check()?;
        if let Some(reason) = place.fault() {
            return Err(PhysicsError::setup(reason));
        }
        let flat = || PhysicsError::setup("has a shape without a volume");
        let geometries = setup
            .shapes
            .iter()
            .map(|placed| placed.geometry().ok_or_else(flat))
            .collect::<Result<Vec<Geometry>, PhysicsError>>()?;
        let mass = match setup.mobility {
            Mobility::Dynamic => {
                Some(mass_of(&setup.shapes, to_real(setup.mass)).ok_or_else(flat)?)
            }
            _ => None,
        };
        let at = place.to_solver();
        let id = create_body(
            &mut self.solver,
            &BodyDef {
                type_: setup.mobility.to_solver(),
                position: at.p,
                rotation: at.q,
                user_data: owner_code(entity),
                ..BodyDef::default()
            },
        );
        let def = ShapeDef {
            base_material: self.surface(&setup.material),
            filter: meets,
            update_body_mass: false,
            ..ShapeDef::default()
        };
        for geometry in &geometries {
            self.add_shape(id, &def, geometry);
        }
        if let Some(mass) = mass {
            body_set_mass_data(&mut self.solver, id, mass);
        } else if setup.mobility == Mobility::Kinematic {
            body_apply_mass_from_shapes(&mut self.solver, id);
        }
        let mut hasher = StateHasher::new();
        setup.hash_into(&mut hasher);
        let print = hasher.finish();
        self.bodies.insert(entity, Entry { id, setup, print });
        Ok(())
    }

    pub fn remove_body(&mut self, entity: Entity) -> bool {
        self.untie_all_from(entity);
        let Some(entry) = self.bodies.remove(&entity) else {
            return false;
        };
        destroy_body(&mut self.solver, entry.id);
        if let Some(hung) = self.hung.remove(&entity) {
            destroy_body(&mut self.solver, hung.frame);
        }
        true
    }

    pub fn set_level(&mut self, level: Option<CollisionLevel>) -> Result<(), PhysicsError> {
        for id in std::mem::take(&mut self.level_bodies) {
            destroy_body(&mut self.solver, id);
        }
        self.level_pieces.clear();
        self.level = None;
        self.level_print = 0;
        let Some(level) = level else {
            return Ok(());
        };
        let surfaces: Vec<SurfaceMaterial> = level
            .materials
            .iter()
            .map(|material| self.surface(material))
            .collect();
        for (index, mesh) in level.meshes.iter().enumerate() {
            let id = create_body(&mut self.solver, &BodyDef::default());
            let def = ShapeDef {
                materials: surfaces.clone(),
                filter: filter(&mesh.profile),
                ..ShapeDef::default()
            };
            let shape = create_mesh_shape(&mut self.solver, id, &def, &mesh.data, VEC3_ONE);
            self.level_bodies.push(id);
            self.level_pieces
                .insert(shape.index1 - 1, LevelPiece::Mesh(index));
        }
        for solid in &level.solids {
            let part = &level.parts[solid.part as usize];
            let geometry = crate::shape::Placed::from(solid.shape.clone())
                .geometry()
                .ok_or_else(|| PhysicsError::part(part, "has a shape without a volume"))?;
            let at = solid.place.to_solver();
            let id = create_body(
                &mut self.solver,
                &BodyDef {
                    position: at.p,
                    rotation: at.q,
                    ..BodyDef::default()
                },
            );
            let def = ShapeDef {
                base_material: surfaces[usize::from(solid.material)],
                filter: filter(&solid.profile),
                ..ShapeDef::default()
            };
            let shape = self.add_shape(id, &def, &geometry);
            self.level_bodies.push(id);
            self.level_pieces
                .insert(shape.index1 - 1, LevelPiece::Solid(solid.part));
        }
        for copy in &level.copies {
            let at = copy.place.to_solver();
            let id = create_body(
                &mut self.solver,
                &BodyDef {
                    position: at.p,
                    rotation: at.q,
                    ..BodyDef::default()
                },
            );
            let def = ShapeDef {
                materials: vec![surfaces[usize::from(copy.material)]],
                filter: filter(&copy.profile),
                ..ShapeDef::default()
            };
            let model = &level.models[copy.model as usize];
            let size = to_real(copy.scale);
            let scale = Vec3 {
                x: size,
                y: size,
                z: size,
            };
            let shape = create_shared_mesh_shape(&mut self.solver, id, &def, model, scale);
            self.level_bodies.push(id);
            self.level_pieces
                .insert(shape.index1 - 1, LevelPiece::Solid(copy.part));
        }
        self.level_print = level.fingerprint();
        self.level = Some(level);
        Ok(())
    }

    pub fn level(&self) -> Option<&CollisionLevel> {
        self.level.as_ref()
    }

    pub fn lowest_solid(&self) -> Option<Fx> {
        let placed = self.bodies.values();
        let placed = placed.filter(|entry| entry.setup.mobility != Mobility::Dynamic);
        let solid = self.level_bodies.iter().copied();
        solid
            .chain(placed.map(|entry| entry.id))
            .map(|id| centimetres(body_compute_aabb(&self.solver, id).lower_bound).z)
            .min()
    }

    pub fn part_name(&self, part: u32) -> Option<&str> {
        let level = self.level.as_ref()?;
        level.parts.get(part as usize).map(String::as_str)
    }

    pub fn step(&mut self) {
        self.solver.step(TICK, SUBSTEPS);
    }

    pub fn body(&self, entity: Entity) -> Option<Body> {
        let id = self.bodies.get(&entity)?.id;
        let place = body_get_transform(&self.solver, id);
        Some(Body {
            place: Placement {
                at: centimetres(place.p),
                turn: Rotation::from_solver(place.q),
            },
            velocity: centimetres(body_get_linear_velocity(&self.solver, id)),
            spin: plain(body_get_angular_velocity(&self.solver, id)),
            asleep: !body_is_awake(&self.solver, id),
        })
    }

    pub fn middle_of_mass(&self, entity: Entity) -> Option<Location> {
        let id = self.bodies.get(&entity)?.id;
        Some(centimetres(body_get_local_center(&self.solver, id)))
    }

    pub fn turning_weight(&self, entity: Entity) -> Option<Location> {
        let id = self.bodies.get(&entity)?.id;
        let inertia = body_get_local_rotational_inertia(&self.solver, id);
        Some(Location::new(
            to_fx(inertia.cx.x),
            to_fx(inertia.cy.y),
            to_fx(inertia.cz.z),
        ))
    }

    pub fn setup(&self, entity: Entity) -> Option<&BodySetup> {
        self.bodies.get(&entity).map(|entry| &entry.setup)
    }

    pub fn bodies(&self) -> impl Iterator<Item = (Entity, Body)> {
        self.bodies
            .keys()
            .filter_map(|entity| Some((*entity, self.body(*entity)?)))
    }

    pub fn write_bodies(&self, entities: &mut Entities) -> Result<(), EcsError> {
        for (entity, body) in self.bodies() {
            entities.insert(entity, body)?;
        }
        Ok(())
    }

    pub fn set_speeds(
        &mut self,
        entity: Entity,
        velocity: Location,
        spin: Location,
    ) -> Result<(), PhysicsError> {
        let id = self.bodies.get(&entity).ok_or(PhysicsError::Unknown)?.id;
        body_set_linear_velocity(&mut self.solver, id, metres(velocity));
        body_set_angular_velocity(&mut self.solver, id, solver_plain(spin));
        Ok(())
    }
}
