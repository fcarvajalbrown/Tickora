#![doc = include_str!("../README.md")]

pub mod assets;
pub mod lens;
mod lights;
mod objects;
mod outside;
mod parts;
pub mod pick;
pub mod ray;
mod shape;
pub mod view;

pub use assets::ProjectAssets;
pub use lens::Lens;
pub use outside::start_camera;
pub use parts::Parts;
pub use pick::{Hit, Mark};
pub use ray::Ray;
pub use shape::corners;
pub use view::{LevelView, Source};
