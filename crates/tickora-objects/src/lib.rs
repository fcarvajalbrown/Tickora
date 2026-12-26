#![doc = include_str!("../README.md")]

mod creature;
mod door;
pub mod events;
mod exit;
mod functions;
mod hand;
mod key;
mod lamp;
mod note;
mod oil;
mod plan;
mod points;
mod sound;
mod stages;
mod table;
mod trace;
mod trigger;
mod volume;
pub mod waiting;
pub mod way;

pub use door::{DoorState, Standing};
pub use exit::ExitState;
pub use functions::Scripts;
pub use key::KeyState;
pub use lamp::LampState;
pub use note::{NoteState, Page};
pub use oil::OilState;
pub use plan::{MOST_WORKING_OBJECTS, Placed, Switched};
pub use sound::{Playing, SoundState, ticks_of_samples};
pub use stages::{Ending, Functions, Objects, Room, Seen, Setup};
pub use table::{LONGEST_TEXT, MOST_ENTRIES};
pub use tickora_play::Prompt;
pub use tickora_project::Warning;
pub use tickora_script::{Hands, Kept, Thing};
pub use trace::{Entry, MOST_KEPT};
pub use trigger::TriggerState;
