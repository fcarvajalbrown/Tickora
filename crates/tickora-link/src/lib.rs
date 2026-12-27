#![doc = include_str!("../README.md")]

mod client;
mod file;
mod listener;
mod playing;
mod questions;
mod serve;
mod wire;

pub use client::{Client, Content, Failed, Found, State, Taken};
pub use file::{LINK_FILE, LinkFile};
pub use listener::{Asked, Listener, Opened};
pub use playing::{PlayOrder, Playing};
pub use questions::{Answered, Question, Questions, RESTS_AFTER_NO, Reply, Waiting};
pub use serve::{Made, Request, Shared, What, answer};
pub use wire::refused;

pub const VERSION: u64 = 1;
