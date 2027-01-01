#![doc = include_str!("../README.md")]
mod behind;
pub mod bindings;
pub mod canvas;
mod comeback;
pub mod console;
mod controllers;
pub mod controls_page;
pub mod crash;
pub mod data;
mod device;
pub mod feed;
pub mod font;
pub mod front;
pub mod further;
pub mod game;
pub mod head;
pub mod input;
pub mod journal_page;
mod leash;
pub mod list_page;
pub mod measure;
mod memory;
pub mod menu;
pub mod meters;
pub mod nav;
pub mod options;
mod outlines;
pub mod pacing;
pub mod pack_page;
pub mod pad;
pub mod paint;
pub mod pictures;
pub mod readout;
mod recorder;
#[cfg(any(test, windows, all(target_os = "linux", feature = "alsa")))]
mod recovery;
mod refusals;
pub mod report;
mod run;
mod running;
pub mod saves;
pub mod screens;
pub mod session;
pub mod settings;
pub mod sheet;
#[cfg(test)]
mod sizes;
pub mod sound;
pub mod stack;
pub mod stage;
mod starts;
pub mod store;
#[cfg(test)]
mod toy;
pub mod unheard;
mod window;
pub mod words;

pub use bindings::Controls;
pub use console::{Console, Show};
pub use controllers::Controllers;
pub use controls_page::ControlsPage;
pub use device::Preview;
pub use font::{Font, Letters};
pub use game::{
    Action, BoxesRun, ButtonInput, Game, KeyInput, Picture, Place, Preferences, advance,
};
pub use options::Options;
pub use pad::{Device, Names, PadButton, PadEvent, PadInput};
pub use run::{run, run_from};
pub use running::Running;
pub use saves::Saves;
pub use settings::Subtitles;
pub use sound::Sound;
pub use stage::Stage;
pub use winit::event::{MouseButton, MouseScrollDelta};
pub use winit::keyboard::KeyCode;
pub use words::{Language, Words};
