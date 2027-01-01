#![doc = include_str!("../README.md")]
pub mod check;
#[cfg(feature = "live-debugging")]
mod debugger;
#[cfg(not(feature = "live-debugging"))]
#[path = "no_debugger.rs"]
mod debugger;
mod graph;
pub mod graph_functions;
mod graph_uses;
mod language;
mod marking;
mod mistake;
pub mod number;
pub mod renaming;
pub mod rows;
mod uses;
mod watching;
pub mod wiring;
pub mod words;

pub use check::{BoxOf, Checked, Found, check, scripts_of};
pub use language::{Language, limits};
pub use marking::{STOPS_AT_MARKS, has_box, where_it_stops};
pub use mistake::{Mistake, Reason};
pub use rhai;
pub use rust_decimal::Decimal;
pub use watching::{line_of, lines_that_run};
pub use words::{Handed, Hands, Kept, Thing, add_words};
