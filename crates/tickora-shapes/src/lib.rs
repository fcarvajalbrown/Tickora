#![doc = include_str!("../README.md")]

mod cut;
mod form;
mod plane;
mod polygon;
mod read;

pub use cut::{Face, Solid, Triangle};
pub use form::Form;
pub use read::{Shape, Shapes, holes_of, is_shape, place_of_its_middle};

pub const LEAST_LEFT_CM: f64 = 0.1;
pub const LONGEST_SIDE_CM: i16 = 10_000;
