use crate::core::SECRET_COOKIE;
use crate::dynamic_tree::{DEFAULT_CATEGORY_BITS, DEFAULT_MASK_BITS};
use crate::geometry::{SurfaceMaterial, default_surface_material};
use crate::real::Real;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Filter {
    pub category_bits: u64,
    pub mask_bits: u64,
    pub group_index: i32,
}

pub fn default_filter() -> Filter {
    Filter {
        category_bits: DEFAULT_CATEGORY_BITS,
        mask_bits: DEFAULT_MASK_BITS,
        group_index: 0,
    }
}

impl Default for Filter {
    fn default() -> Self {
        default_filter()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryFilter {
    pub category_bits: u64,
    pub mask_bits: u64,
    pub id: u64,
    pub name: String,
}

pub fn default_query_filter() -> QueryFilter {
    QueryFilter {
        category_bits: DEFAULT_CATEGORY_BITS,
        mask_bits: DEFAULT_MASK_BITS,
        id: 0,
        name: String::new(),
    }
}

impl Default for QueryFilter {
    fn default() -> Self {
        default_query_filter()
    }
}

#[derive(Debug, Clone)]
pub struct ShapeDef {
    pub name: String,
    pub user_data: u64,
    pub materials: Vec<SurfaceMaterial>,
    pub base_material: SurfaceMaterial,
    pub density: Real,
    pub explosion_scale: Real,
    pub filter: Filter,
    pub enable_custom_filtering: bool,
    pub is_sensor: bool,
    pub enable_sensor_events: bool,
    pub enable_contact_events: bool,
    pub enable_hit_events: bool,
    pub enable_pre_solve_events: bool,
    pub invoke_contact_creation: bool,
    pub update_body_mass: bool,
    pub enable_speculative_contact: bool,
    pub internal_value: i32,
}

pub fn default_shape_def() -> ShapeDef {
    ShapeDef {
        name: String::new(),
        user_data: 0,
        materials: Vec::new(),
        base_material: default_surface_material(),
        density: fix!(1000.0),
        explosion_scale: fix!(1.0),
        filter: default_filter(),
        enable_custom_filtering: false,
        is_sensor: false,
        enable_sensor_events: false,
        enable_contact_events: false,
        enable_hit_events: false,
        enable_pre_solve_events: false,
        invoke_contact_creation: true,
        update_body_mass: true,
        enable_speculative_contact: true,
        internal_value: SECRET_COOKIE,
    }
}

impl Default for ShapeDef {
    fn default() -> Self {
        default_shape_def()
    }
}
