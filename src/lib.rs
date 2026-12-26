//! specknit: spec-driven development with requirements traceable by flashtrace.
//!
//! Every command is a library function that returns a value implementing
//! [`output::Report`]; `cli` parses arguments, prints the report as text or
//! JSON and turns its outcome into the exit code.

pub mod adoption;
pub mod affected;
pub mod approval;
pub mod artifacts;
pub mod auto;
pub mod baseline;
pub mod bindings;
pub mod check;
pub mod cli;
pub mod codeowners;
pub mod config;
pub mod context;
pub mod edges;
pub mod error;
pub mod export;
pub mod extract;
pub mod feature;
pub mod files;
pub mod gate;
pub mod git;
pub mod ident;
pub mod impact;
pub mod inputs;
pub mod lifecycle;
pub mod lint;
pub mod matrix;
pub mod memory;
pub mod output;
pub mod parity;
pub mod policy;
pub mod policy_diff;
pub mod project;
pub mod publish;
pub mod query;
pub mod reporter;
pub mod review;
pub mod revision;
pub mod runners;
pub mod scaffold;
pub mod scenarios;
pub mod snapshot;
pub mod sources;
pub mod status;
pub mod task_graph;
pub mod test_plan;
pub mod trace;
pub mod untraced;
pub mod verify;
pub mod workspace;

pub use scaffold::{init, skills, templates};
