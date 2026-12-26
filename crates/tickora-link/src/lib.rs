#![doc = include_str!("../README.md")]

mod client;
mod file;
mod listener;
mod serve;
mod wire;

pub use client::{Client, Content, Failed, Found, State, Taken};
pub use file::{LINK_FILE, LinkFile};
pub use listener::{Asked, Listener, Opened};
pub use serve::{Made, Request, Shared, What, answer};

pub const VERSION: u64 = 1;
