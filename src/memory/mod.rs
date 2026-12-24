//! What a project knows about its technology: `stack.md` with what it uses
//! today, and the records in `adr/` with the reasons.
//!
//! Both are optional Markdown that belongs to the user. Commands create a file
//! on request and never change one. The records are information: they add
//! nothing to the trace. What is wrong with them is up to [`crate::lint`].

pub mod adr;
pub(crate) mod links;
mod register;
mod relevant;
pub mod stack;

pub use adr::{Adr, Status};
pub use register::{ListReport, NewReport, Register, ShowReport, is_number, list, new, show};
pub use relevant::{Decision, Overview, Relevant, StackEntry, Subject, relevant};
pub use stack::{Entry, Stack, StackReport};

/// The documents that belong to the project itself.
pub const DIR: &str = ".specify/memory";
