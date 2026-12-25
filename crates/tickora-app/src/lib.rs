#![doc = include_str!("../README.md")]
mod behind;
pub mod canvas;
pub mod data;
mod device;
pub mod font;
pub mod game;
pub mod input;
pub mod measure;
pub mod menu;
pub mod options;
pub mod pacing;
pub mod paint;
pub mod readout;
mod recorder;
pub mod report;
mod run;
mod running;
pub mod saves;
pub mod session;
pub mod sound;
pub mod stage;
mod starts;
pub mod store;
#[cfg(test)]
mod toy;
mod window;

pub use game::{Action, ButtonInput, Game, KeyInput, Picture, Preferences, advance};
pub use options::Options;
pub use run::{run, run_from};
pub use running::Running;
pub use saves::Saves;
pub use sound::Sound;
pub use stage::Stage;
pub use winit::event::{MouseButton, MouseScrollDelta};
pub use winit::keyboard::KeyCode;
