#![doc = include_str!("../README.md")]

pub mod command;
mod described;
mod difference;
mod engine_kinds;
pub mod error;
pub mod folder;
pub mod graph;
pub mod id;
pub mod item_file;
pub mod json;
pub mod kind;
pub mod kind_file;
pub mod level;
pub mod line;
pub mod meter_file;
pub mod number;
pub mod project;
mod read;
pub mod script;
pub mod settings;
mod taken;
mod warnings;
pub mod ways;
mod wire;
mod write;

pub use command::{Command, Edit, Field, Refusal};
pub use engine_kinds::{LONGEST_NOTE, MODELS, MOST_CREATURES, SOUNDS};
pub use error::{LevelError, Warning};
pub use folder::{
    ProjectFile, ProjectFolder, Saving, WhileReading, level_file, level_kinds, level_name,
    level_names, project_kinds, scripts_for,
};
pub use graph::{GRAPH_ENDING, GRAPH_FOLDER, GraphFile};
pub use id::ObjectId;
pub use item_file::{
    Gives, ITEM_ENDING, ITEM_FOLDER, Item, Items, MOST_IN_A_PLACE, Pair, item_file, missing_item,
    project_items,
};
pub use json::Json;
pub use kind::{
    Answers, COLLISION_PROFILES, COLLISIONS, Kind, Kinds, PHYSICAL_MATERIALS, RESERVED_WORDS,
    Reading, Setting, Type, Unit, Value, Word,
};
pub use kind_file::{KIND_ENDING, KIND_FOLDER, kind_file};
pub use level::{Level, Object};
pub use line::{Line, MOST_LINES, MOST_LINES_IN_LEVEL};
pub use meter_file::{
    Effect, Going, METER_ENDING, METER_FOLDER, Mark, Meter, Meters, Move, OnScreen, Show, Then,
    While, meter_file, project_meters,
};
pub use number::Hundredths;
pub use project::{Author, Change, Project, Step};
pub use script::{
    SCRIPT_ENDING, SCRIPT_FOLDER, graph_of, is_graph, is_shared, level_of, script_of,
};
pub use settings::Settings;
pub use warnings::{a, listed};
