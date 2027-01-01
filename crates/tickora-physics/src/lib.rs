#![doc = include_str!("../README.md")]

pub mod body;
pub mod character;
mod error;
mod float;
pub mod grab;
mod hashing;
pub mod hung;
pub mod impact;
pub mod level;
pub mod lift;
pub mod material;
pub mod outline;
pub mod query;
pub mod rope;
mod saving;
pub mod shape;
mod tied;
pub mod turn;
pub mod units;
mod wheels;
pub mod world;

pub use body::{Body, BodySetup, Mobility};
pub use character::climb::{
    Climb, ClimbArea, ClimbStep, ClimbTuning, ClimbWay, Climbing, Surroundings,
};
pub use character::swim::SwimTuning;
pub use character::{
    CharacterInput, CharacterMovement, CharacterStep, CharacterTuning, Floor, Size, Walkable,
};
pub use error::PhysicsError;
pub use grab::{Eye, GrabTuning, Hold, Steps, Way};
pub use hung::{Hang, Joint};
pub use impact::Impact;
pub use level::{Built, CollisionLevel, Form, LevelPart, Model, Triangle};
pub use lift::{Lift, Passenger};
pub use material::{CollisionProfile, PhysicalMaterial};
pub use outline::Edge;
pub use query::{Channel, Hit, QueryParams, Struck};
pub use rope::{Passerby, Rope, RopeEnds, RopePoint, RopeTuning};
pub use shape::{Placed, Placement, Shape};
pub use turn::{Axes, Rotation};
pub use wheels::Wheels;
pub use world::PhysicsWorld;
