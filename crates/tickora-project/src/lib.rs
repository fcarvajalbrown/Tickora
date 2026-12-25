#![doc = include_str!("../README.md")]

pub mod command;
pub mod error;
pub mod folder;
pub mod id;
pub mod json;
pub mod kind;
pub mod level;
pub mod number;
pub mod project;
mod read;
pub mod settings;
mod write;

pub use command::{Command, Edit, Field, Refusal};
pub use error::{LevelError, Warning};
pub use folder::{ProjectFile, ProjectFolder, Saving, level_file, level_name, level_names};
pub use id::ObjectId;
pub use json::Json;
pub use kind::{
    COLLISION_PROFILES, COLLISIONS, Kind, Kinds, PHYSICAL_MATERIALS, Setting, Type, Unit, Value,
};
pub use level::{Level, Object};
pub use number::Hundredths;
pub use project::{Author, Change, Project, Step};
pub use settings::Settings;
