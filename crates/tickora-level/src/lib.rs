#![doc = include_str!("../README.md")]

mod animations;
pub mod assets;
mod baking;
mod decals;
pub mod lens;
mod lights;
pub mod materials;
pub mod minds;
mod models;
mod objects;
pub mod outlines;
mod outside;
mod particles;
mod parts;
pub mod pick;
pub mod ray;
mod rigging;
pub mod shading;
mod shape;
mod shapes;
pub mod turning;
pub mod view;
mod water;

pub use assets::{AssetFile, MakesReady, News, ProjectAssets, Wakes, material_texts};
pub use baking::{BakedLight, Baking, Bounced, has_light_boxes};
pub use lens::Lens;
pub use models::add_placed_models;
pub use outside::start_camera;
pub use parts::{Added, NOTHING_ADDED, Parts};
pub use pick::{Hit, Mark, Surface};
pub use ray::{Ray, along, dot};
pub use rigging::rigging;
pub use shading::Shading;
pub use shape::corners;
pub use view::{LevelView, Source};
