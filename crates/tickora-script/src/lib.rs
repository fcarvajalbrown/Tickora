#![doc = include_str!("../README.md")]
pub mod check;
mod graph;
mod graph_uses;
mod language;
pub mod machine;
mod mistake;
pub mod number;
pub mod renaming;
pub mod rows;
mod uses;
pub mod wiring;
pub mod words;

pub use check::{BoxOf, Checked, Found, check, scripts_of};
pub use language::{Language, limits};
pub use machine::{Facts, Machine};
pub use mistake::{Mistake, Reason};
pub use rhai;
pub use rust_decimal::Decimal;
pub use words::{Hands, Kept, Thing, add_words};
