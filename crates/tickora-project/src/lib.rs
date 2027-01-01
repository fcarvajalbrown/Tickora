#![doc = include_str!("../README.md")]

pub mod animated_kind;
mod area_kinds;
pub mod backup;
mod both;
mod breaking_kind;
pub mod command;
mod converting;
mod copies;
mod deletion;
mod described;
mod difference;
mod echo_kind;
mod engine_kinds;
pub mod error;
pub mod folder;
pub mod graph;
mod grid;
mod hiding_kinds;
pub mod id;
pub mod item_file;
pub mod json;
pub mod kind;
pub mod kind_file;
pub mod language_file;
mod letters;
pub mod level;
mod light_file;
mod light_kind;
pub mod line;
mod machine_kinds;
pub mod member_text;
pub mod meter_file;
mod naming;
mod new_level;
pub mod number;
mod origin;
pub mod outside;
mod particle_kinds;
pub mod project;
mod read;
mod rope_kinds;
pub mod script;
pub mod settings;
mod taken;
pub mod text_file;
mod warnings;
mod water_kind;
pub mod ways;
mod wire;
mod write;

pub use animated_kind::{ANIMATED_MESH, ANIMATIONS, AnimationWords};
pub use area_kinds::{STICK_AREA, ZOOM_AREA};
pub use backup::{BACKUP_FOLDER, Backup, Backups, By, Why};
pub use both::{Clash, Keep};
pub use command::{Command, Edit, Field, Refusal};
pub use converting::{
    Around, Chain, Conversion, ConversionNote, ConversionStep, FileSort, StepDoes, Told,
    before_the_last_conversion, take_back,
};
pub use copies::{COPIED_ASIDE_CM, aside, copies, moved, named};
pub use deletion::{check_takes_no_file_away, deletion, deletion_of_objects};
pub use echo_kind::{ECHO_ZONE, MUSIC_FILES};
pub use engine_kinds::{LONGEST_NOTE, MODELS, MOST_CREATURES, SOUNDS};
pub use error::{LevelError, Warning};
pub use folder::{
    PROJECT_FILE, PROJECT_SETTINGS, ProjectFile, ProjectFolder, Saving, WhileReading, level_file,
    level_kinds, level_name, level_names, project_kinds, scripts_for,
};
pub use graph::{GRAPH_ENDING, GRAPH_FOLDER, GraphFile};
pub use grid::on_the_grid;
pub use hiding_kinds::{HIDING_SPOT, NO_GO_AREA, PATH_NODE};
pub use id::ObjectId;
pub use item_file::{
    Gives, ITEM_ENDING, ITEM_FOLDER, ITEM_MEMBERS, Item, Items, MOST_IN_A_PLACE, Pair, item_file,
    items_of, missing_item, project_items,
};
pub use json::Json;
pub use kind::{
    Answers, COLLISION_PROFILES, COLLISIONS, Kind, Kinds, PHYSICAL_MATERIALS, RESERVED_WORDS,
    Reading, Setting, Type, Unit, Value, Word, no_longer_played,
};
pub use kind_file::{KIND_ENDING, KIND_FOLDER, kind_file};
pub use language_file::{
    LANGUAGE_ENDING, LANGUAGE_FOLDER, Language, USUAL_LANGUAGE, language_file, missing_words,
    project_languages, texts_in_a_graph, texts_in_a_level, texts_in_a_script, texts_of_the_game,
};
pub use level::{Level, Object};
pub use light_file::{
    LIGHT_ENDING, LightBytes, level_of_light, light_of, light_text, read_light_text,
};
pub use light_kind::LIGHT_BOX;
pub use line::{Line, MOST_LINES, MOST_LINES_IN_LEVEL};
pub use meter_file::{
    Effect, Going, METER_ENDING, METER_FOLDER, METER_MEMBERS, Mark, Meter, Meters, Move, OnScreen,
    Show, Then, While, meter_file, meters_of, project_meters,
};
pub use naming::Named;
pub use new_level::{NewLevel, copied_level, level_file_named, new_level};
pub use number::Hundredths;
pub use outside::{Copied, Outside, Plan};
pub use particle_kinds::{PARTICLE_LOOKS, PARTICLE_PRESETS, PARTICLES};
pub use project::{Author, Change, Project, Step};
pub use rope_kinds::{CART, RAIL, ROPE, TROLLEY};
pub use script::{
    SCRIPT_ENDING, SCRIPT_FOLDER, graph_of, is_graph, is_shared, level_of, script_of,
};
pub use settings::Settings;
pub use text_file::{MATERIAL_ENDING, MATERIAL_FOLDER, is_text_file, material_file, material_name};
pub use warnings::{a, listed};
pub use water_kind::WATER;
