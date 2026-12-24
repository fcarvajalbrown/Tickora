use crate::core::NULL_INDEX;
use crate::geometry::{Capsule, ShapeType, Sphere, SurfaceMaterial};
use crate::height_field::HeightFieldData;
use crate::hull::HullData;
use crate::math_functions::{Aabb, BOUNDS3_EMPTY, VEC3_ONE, VEC3_ZERO, Vec3};
use crate::mesh::MeshData;
use crate::real::Real;
use crate::types::{Filter, QueryFilter};
use std::sync::Arc;

pub mod shape_flags {
    pub const ENABLE_SENSOR_EVENTS: u8 = 0x01;
    pub const ENABLE_CONTACT_EVENTS: u8 = 0x02;
    pub const ENABLE_CUSTOM_FILTERING: u8 = 0x04;
    pub const ENABLE_HIT_EVENTS: u8 = 0x08;
    pub const ENABLE_PRE_SOLVE_EVENTS: u8 = 0x10;
    pub const ENABLE_SPECULATIVE: u8 = 0x40;
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum ShapeGeometry {
    Capsule(Capsule),
    Sphere(Sphere),
    Hull(Arc<HullData>),
    Mesh { data: MeshData, scale: Vec3 },
    HeightField(HeightFieldData),
}

impl ShapeGeometry {
    pub fn shape_type(&self) -> ShapeType {
        match self {
            ShapeGeometry::Capsule(_) => ShapeType::Capsule,
            ShapeGeometry::Sphere(_) => ShapeType::Sphere,
            ShapeGeometry::Hull(_) => ShapeType::Hull,
            ShapeGeometry::Mesh { .. } => ShapeType::Mesh,
            ShapeGeometry::HeightField(_) => ShapeType::Height,
        }
    }
}

impl Default for ShapeGeometry {
    fn default() -> Self {
        ShapeGeometry::Capsule(Capsule::default())
    }
}

#[derive(Debug, Clone)]
pub struct Shape {
    pub id: i32,
    pub body_id: i32,
    pub prev_shape_id: i32,
    pub next_shape_id: i32,
    pub sensor_index: i32,
    pub proxy_key: i32,
    pub density: Real,
    pub explosion_scale: Real,
    pub aabb_margin: Real,

    pub aabb: Aabb,
    pub local_centroid: Vec3,

    pub material: SurfaceMaterial,
    pub materials: Vec<SurfaceMaterial>,

    pub filter: Filter,
    pub user_data: u64,

    pub name_id: u32,
    pub generation: u16,

    pub flags: u8,

    pub geometry: ShapeGeometry,
}

impl Shape {
    pub fn shape_type(&self) -> ShapeType {
        self.geometry.shape_type()
    }

    pub fn material_count(&self) -> i32 {
        if self.materials.is_empty() {
            1
        } else {
            self.materials.len() as i32
        }
    }

    pub fn shape_materials(&self) -> &[SurfaceMaterial] {
        if self.materials.is_empty() {
            core::slice::from_ref(&self.material)
        } else {
            &self.materials
        }
    }

    pub fn get_material(&self, index: i32) -> &SurfaceMaterial {
        let mats = self.shape_materials();
        &mats[index as usize]
    }

    pub fn shape_materials_mut(&mut self) -> &mut [SurfaceMaterial] {
        if self.materials.is_empty() {
            core::slice::from_mut(&mut self.material)
        } else {
            &mut self.materials
        }
    }

    pub fn get_material_mut(&mut self, index: i32) -> &mut SurfaceMaterial {
        &mut self.shape_materials_mut()[index as usize]
    }

    pub fn get_shape_user_material_id(&self, triangle_index: i32) -> u64 {
        use crate::height_field::get_height_field_material;
        use crate::math_functions::clamp_int;
        use crate::mesh::get_mesh_material_indices;

        let mut material_index = 0i32;
        match &self.geometry {
            ShapeGeometry::Mesh { data, .. } => {
                let indices = get_mesh_material_indices(data);
                if !indices.is_empty() {
                    material_index = indices[triangle_index as usize] as i32;
                }
            }
            ShapeGeometry::HeightField(height_field) => {
                material_index = get_height_field_material(height_field, triangle_index);
            }
            _ => {}
        }

        let material_index = clamp_int(material_index, 0, self.material_count() - 1);
        self.shape_materials()[material_index as usize].user_material_id
    }
}

impl Default for Shape {
    fn default() -> Self {
        Shape {
            id: NULL_INDEX,
            body_id: NULL_INDEX,
            prev_shape_id: NULL_INDEX,
            next_shape_id: NULL_INDEX,
            sensor_index: NULL_INDEX,
            proxy_key: NULL_INDEX,
            density: fix!(0.0),
            explosion_scale: fix!(1.0),
            aabb_margin: fix!(0.0),
            aabb: BOUNDS3_EMPTY,
            local_centroid: VEC3_ZERO,
            material: SurfaceMaterial::default(),
            materials: Vec::new(),
            filter: Filter::default(),
            user_data: 0,
            name_id: 0,
            generation: 0,
            flags: 0,
            geometry: ShapeGeometry::default(),
        }
    }
}

pub fn should_shapes_collide(filter_a: Filter, filter_b: Filter) -> bool {
    if filter_a.group_index == filter_b.group_index && filter_a.group_index != 0 {
        return filter_a.group_index > 0;
    }

    (filter_a.mask_bits & filter_b.category_bits) != 0
        && (filter_a.category_bits & filter_b.mask_bits) != 0
}

pub fn should_query_collide(shape_filter: &Filter, query_filter: &QueryFilter) -> bool {
    (shape_filter.category_bits & query_filter.mask_bits) != 0
        && (shape_filter.mask_bits & query_filter.category_bits) != 0
}

pub fn is_convex(shape_type: ShapeType) -> bool {
    shape_type == ShapeType::Sphere
        || shape_type == ShapeType::Capsule
        || shape_type == ShapeType::Hull
}

pub fn mesh_geometry(data: MeshData) -> ShapeGeometry {
    ShapeGeometry::Mesh {
        data,
        scale: VEC3_ONE,
    }
}

mod accessors;
mod api;
mod dispatch;
mod geometry_set;
pub(crate) mod lifecycle;
mod mutators;
mod query;
mod toi;
mod wind;

pub use accessors::*;
pub use api::*;
pub use dispatch::*;
pub use geometry_set::*;
pub use mutators::*;
pub use query::*;
pub use toi::*;
pub use wind::*;
