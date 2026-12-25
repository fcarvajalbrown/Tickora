#![doc = include_str!("../README.md")]
pub mod check;
mod language;
mod mistake;
pub mod number;
mod uses;
pub mod words;

pub use check::{Checked, Found, check};
pub use language::{Language, limits};
pub use mistake::{Mistake, Reason};
pub use rhai;
pub use rust_decimal::Decimal;
