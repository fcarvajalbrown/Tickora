#![doc = include_str!("../README.md")]

pub mod body;
pub mod character;
mod error;
mod hashing;
pub mod level;
pub mod material;
pub mod outline;
pub mod query;
mod saving;
pub mod shape;
pub mod turn;
pub mod units;
pub mod world;

pub use body::{Body, BodySetup, Mobility};
pub use character::{
    CharacterInput, CharacterMovement, CharacterStep, CharacterTuning, Floor, Size, Walkable,
};
pub use error::PhysicsError;
pub use level::{Built, CollisionLevel, Form, LevelPart, Model, Triangle};
pub use material::{CollisionProfile, PhysicalMaterial};
pub use outline::Edge;
pub use query::{Channel, Hit, QueryParams, Struck};
pub use shape::{Placed, Placement, Shape};
pub use turn::{Axes, Rotation};
pub use world::PhysicsWorld;
