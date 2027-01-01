#![doc = include_str!("../README.md")]

mod client;
mod debugging;
mod file;
mod listener;
mod many;
mod playing;
mod questions;
mod serve;
mod wire;

pub use client::{Client, Content, Failed, Found, State, Taken};
pub use debugging::{Debug, Debugged, Debugging};
pub use file::{LINK_FILE, LinkFile};
pub use listener::{Asked, Listener, Opened};
pub use many::{
    COUNTED_TOGETHER, EDITOR_SETTINGS, Guard, ManyDeletes, Rule, Stopped, deletes,
    is_settings_of_the_person, settings_of_the_person, without_mark,
};
pub use playing::{PlayOrder, Playing};
pub use questions::{Answered, HeldBack, Question, Questions, RESTS_AFTER_NO, Reply, Waiting};
pub use serve::{Made, Request, Shared, What, answer};
pub use wire::refused;

pub const VERSION: u64 = 1;
