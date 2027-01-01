#![doc = include_str!("../README.md")]
pub mod ambient;
pub mod atmosphere;
pub mod bake;
pub mod camera;
pub mod colours;
pub mod compare;
pub mod decal;
pub mod detail;
mod glass;
pub mod golden;
pub mod image;
pub mod import;
pub mod light;
pub mod look_numbers;
pub mod marks;
pub mod material_members;
pub mod math;
pub mod mesh;
mod mirror;
pub mod occlusion;
pub mod particles;
mod portable;
pub mod probes;
pub mod renderer;
pub mod scene;
pub mod scene3;
pub mod skin;
pub mod surface;
pub mod texture;
pub mod tone;
pub mod water;

pub use ambient::{Hemisphere, Indirect, Irradiance, Probe, ProbeBox};
pub use atmosphere::{Bloom, Fog, FogArea, Post};
pub use bake::{Bake, bake};
pub use camera::{Camera, OrthoCamera, PerspectiveCamera, Rotator, Viewport};
pub use colours::ColourBlind;
pub use compare::{Comparison, DARK_STRENGTH, Tolerance, compare, compare_brightened};
pub use decal::{DecalBox, DecalLook, Marks, Paints, Stain};
pub use detail::{DetailView, Detailed};
pub use image::Image;
pub use import::{CollisionKind, CollisionPiece, Imported, import};
pub use light::{GoboAnim, ShadowQuality, ShadowResolution, SpotShape};
pub use mesh::{Mesh, NormalMap, Primitive};
pub use occlusion::Ssao;
pub use particles::{Emitter, ParticleCount, ParticleLook, Timing};
pub use probes::{ProbeField, ProbeSet};
pub use renderer::{
    AdapterChoice, AdapterInfo, CULLS, Effect, EffectCost, FrameCost, GraphicsDevice, Ground,
    Inspector, Lines, Loss, OffscreenSurface, Presented, Renderer, WindowSurface, layer_color,
    skipped, surface_size,
};
pub use scene::{Color, Fill, Grid, Layout, PixelRect, Quad, Scene, ViewMode};
pub use scene3::{GoboRef, Material, MeshInstance, PointLight, Scene3, SpotLight};
pub use skin::{Layer, SkinnedMesh};
pub use surface::{Drawn, MaterialFile, Shading};
pub use texture::Sampling;
pub use tone::{Display, Encode};
pub use water::Water;

pub const MIN_SIZE: u32 = 16;
pub const MAX_SIZE: u32 = 2048;
pub const DEFAULT_SIZE: u32 = 256;
