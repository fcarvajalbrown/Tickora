#![doc = include_str!("../README.md")]
pub mod ambient;
pub mod atmosphere;
pub mod bake;
pub mod camera;
pub mod compare;
pub mod decal;
pub mod detail;
pub mod golden;
pub mod grade;
pub mod image;
pub mod import;
pub mod lamp_box;
pub mod light;
pub mod look_numbers;
pub mod marks;
pub mod material_members;
pub mod math;
pub mod mesh;
pub mod occlusion;
mod portable;
pub mod probes;
pub mod relief;
pub mod renderer;
pub mod scene;
pub mod scene3;
pub mod skin;
pub mod surface;
pub mod texture;
pub mod tone;

pub use ambient::{Hemisphere, Indirect, Irradiance, Probe, ProbeBox};
pub use atmosphere::{Bloom, Fog, FogArea, Haze, Look, LookArea, Mirrors, Post};
pub use bake::{Bake, bake};
pub use camera::{Camera, OrthoCamera, PerspectiveCamera, Rotator, Viewport};
pub use compare::{Comparison, DARK_STRENGTH, Tolerance, compare, compare_brightened};
pub use decal::{DecalBox, DecalLook, Marks, Paints, Stain};
pub use detail::{DetailView, Detailed};
pub use grade::{Effects, Grade, GradeTable, mixed};
pub use image::Image;
pub use import::{CollisionKind, CollisionPiece, Imported, import};
pub use lamp_box::LampBox;
pub use light::{GoboAnim, ShadowQuality, ShadowResolution, SpotShape};
pub use mesh::{Mesh, NormalMap, Primitive};
pub use occlusion::Ssao;
pub use probes::{ProbeField, ProbeSet};
pub use relief::Relief;
pub use renderer::{
    AdapterChoice, AdapterInfo, CULLS, Effect, EffectCost, FrameCost, GraphicsDevice, Ground,
    Inspector, Lines, Needs, OffscreenSurface, Presented, Renderer, WindowSurface, layer_color,
    skipped, surface_size,
};
pub use scene::{Color, Fill, Grid, Layout, PixelRect, Quad, Scene, ViewMode};
pub use scene3::{DrawnIn, GoboRef, Material, MeshInstance, PointLight, Scene3, SpotLight};
pub use skin::{Layer, SkinnedMesh};
pub use surface::{Drawn, MaterialFile, Shading};
pub use texture::Sampling;
pub use tone::{Display, Encode};

pub const MIN_SIZE: u32 = 16;
pub const MAX_SIZE: u32 = 2048;
pub const DEFAULT_SIZE: u32 = 256;
pub const MOST_PIXELS: u64 = 7680 * 4320;
