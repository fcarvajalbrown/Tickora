#![doc = include_str!("../README.md")]
pub mod canvas;
pub mod data;
mod device;
mod files;
pub mod font;
pub mod game;
pub mod input;
pub mod measure;
pub mod menu;
pub mod options;
pub mod pacing;
pub mod paint;
pub mod readout;
pub mod report;
mod run;
pub mod session;
pub mod sound;
pub mod stage;
pub mod store;
mod window;

pub use game::{Action, Game, KeyInput, Picture, Preferences, advance};
pub use options::Options;
pub use run::{run, run_from};
pub use sound::Sound;
pub use stage::Stage;
pub use winit::keyboard::KeyCode;
