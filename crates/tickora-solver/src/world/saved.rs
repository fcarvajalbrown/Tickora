use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::World;
use crate::core::NULL_INDEX;
use crate::geometry::{Capsule, Sphere};
use crate::hull::{HullData, HullDatabase};
use crate::math_functions::Vec3;
use crate::mesh::MeshData;
use crate::shape::ShapeGeometry;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum Form {
    Free,
    Capsule(Capsule),
    Sphere(Sphere),
    Hull(u32),
    Mesh { hash: u64, scale: Vec3 },
}

#[derive(Debug, Serialize)]
pub struct WorldToSave<'a> {
    world: &'a World,
    hulls: Vec<&'a HullData>,
    forms: Vec<Form>,
}

#[derive(Debug, Deserialize)]
pub struct SavedWorld {
    world: World,
    hulls: Vec<HullData>,
    forms: Vec<Form>,
}

impl World {
    pub fn to_save(&self) -> Result<WorldToSave<'_>, String> {
        let hulls = self.hull_database.hulls();
        let form = |id: i32, geometry: &ShapeGeometry| {
            if id == NULL_INDEX {
                return Ok(Form::Free);
            }
            Ok(match geometry {
                ShapeGeometry::Capsule(capsule) => Form::Capsule(*capsule),
                ShapeGeometry::Sphere(sphere) => Form::Sphere(*sphere),
                ShapeGeometry::Hull(hull) => {
                    let known = hulls.iter().position(|known| Arc::ptr_eq(known, hull));
                    Form::Hull(known.ok_or("a shape has a hull of its own")? as u32)
                }
                ShapeGeometry::Mesh { data, scale } => Form::Mesh {
                    hash: data.hash,
                    scale: *scale,
                },
                ShapeGeometry::HeightField(_) => {
                    return Err("a height field cannot be saved".to_string());
                }
            })
        };
        let forms = self
            .shapes
            .iter()
            .map(|shape| form(shape.id, &shape.geometry));
        Ok(WorldToSave {
            world: self,
            hulls: hulls.iter().map(Arc::as_ref).collect(),
            forms: forms.collect::<Result<_, String>>()?,
        })
    }

    fn mesh(&self, hash: u64) -> Option<Arc<MeshData>> {
        self.shapes.iter().find_map(|shape| match &shape.geometry {
            ShapeGeometry::Mesh { data, .. } if data.hash == hash => Some(data.clone()),
            _ => None,
        })
    }

    pub fn load(&mut self, saved: SavedWorld) -> Result<(), String> {
        let SavedWorld {
            mut world,
            hulls,
            forms,
        } = saved;
        if forms.len() != world.shapes.len() {
            return Err("the shapes do not match their number".to_string());
        }
        world.hull_database = HullDatabase::of(hulls);
        for (shape, form) in world.shapes.iter_mut().zip(forms) {
            shape.geometry = match form {
                Form::Free => ShapeGeometry::default(),
                Form::Capsule(capsule) => ShapeGeometry::Capsule(capsule),
                Form::Sphere(sphere) => ShapeGeometry::Sphere(sphere),
                Form::Hull(index) => {
                    let hull = world.hull_database.hulls().get(index as usize);
                    ShapeGeometry::Hull(hull.ok_or("a hull is missing")?.clone())
                }
                Form::Mesh { hash, scale } => ShapeGeometry::Mesh {
                    data: self.mesh(hash).ok_or("a mesh of the level is missing")?,
                    scale,
                },
            };
        }
        world.friction_callback = self.friction_callback;
        world.restitution_callback = self.restitution_callback;
        world.pre_solve_fcn = self.pre_solve_fcn;
        world.custom_filter_fcn = self.custom_filter_fcn;
        *self = world;
        Ok(())
    }
}
