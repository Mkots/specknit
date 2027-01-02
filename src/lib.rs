//! specknit: spec-driven development with requirements traceable by flashtrace.
//!
//! Every command is a function that returns a value implementing
//! `output::Report`; [`cli`] parses arguments, prints the report as text or
//! JSON and turns its outcome into the exit code.
//!
//! The interface is small: [`cli::run`] is the program, [`cli::run_with`] is the
//! same with other test runners, whose adapters implement [`runners::Runner`],
//! and [`error`] has the outcome. [`testing`] is only for the tests and
//! benchmarks of this repository. Nothing here promises to stay compatible.

// `clippy.toml` lists them. Tests may write where they want.
#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

// [impl:layers/fr-001#1]
// [impl:layers/fr-002#1]
// A module uses only those of its own layer and of the layers above it in this
// list. `tests/layers.rs` reads the headings.

// Foundation: errors, names, files and what a report is. Knows no other layer.
mod artifacts;
pub mod error;
mod files;
mod ident;
mod output;
mod project;

// Adapters: Git, test runners, languages and where reports go.
mod codeowners;
mod git;
mod publish;
mod remote;
pub mod runners;
mod sources;
mod ssh;
mod workspace;

// Domain: what a project can write down, and the rules for it.
mod approval;
mod bindings;
mod documents;
mod ledger;
mod lifecycle;
mod policy;

// Engine: one view of a project, with its trace and its evidence.
mod inputs;
mod snapshot;
mod trace;
mod verify;

// Application: the commands, and the settings that they share.
mod adoption;
mod affected;
mod auto;
mod baseline;
mod change_review;
mod check;
mod claim;
mod config;
mod context;
mod edges;
mod export;
mod extract;
mod feature;
mod gate;
mod hook;
mod impact;
mod lint;
mod matrix;
mod memory;
mod parity;
mod policy_diff;
mod query;
mod replay;
mod reporter;
mod review;
mod revision;
mod scaffold;
mod scenarios;
mod status;
mod task_graph;
mod test_plan;
mod untraced;

// Presentation: the command line.
pub mod cli;

pub mod testing;
