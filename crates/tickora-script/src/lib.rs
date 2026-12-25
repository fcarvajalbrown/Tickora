#![doc = include_str!("../README.md")]
mod language;
mod mistake;
pub mod number;

pub use language::{Language, limits};
pub use mistake::{Mistake, Reason};
pub use rhai;
pub use rust_decimal::Decimal;
