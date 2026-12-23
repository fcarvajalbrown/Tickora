#![doc = include_str!("../README.md")]

pub mod error;
mod glb;
mod image;
mod json;
pub mod layout;
pub mod pack;
pub mod path;
pub mod set;
pub mod source;

pub use error::{AssetError, Problem};
pub use layout::{Layout, Placement};
pub use pack::Pack;
pub use path::AssetPath;
pub use set::{AssetSet, Texture};
pub use source::{AssetSource, Embedded, Folder};
