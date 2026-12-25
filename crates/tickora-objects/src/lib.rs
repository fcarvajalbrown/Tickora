#![doc = include_str!("../README.md")]

pub mod events;
mod exit;
mod functions;
mod hand;
mod lamp;
mod plan;
mod stages;
mod table;
mod trace;
mod trigger;
mod volume;
pub mod waiting;

pub use exit::ExitState;
pub use functions::Scripts;
pub use lamp::LampState;
pub use plan::{MOST_WORKING_OBJECTS, Placed, Switched};
pub use stages::{Ending, Functions, Objects, Room, Seen};
pub use table::{LONGEST_TEXT, MOST_ENTRIES};
pub use tickora_play::Prompt;
pub use tickora_script::{Hands, Kept, Thing};
pub use trace::{Entry, MOST_KEPT};
pub use trigger::TriggerState;
