//! specknit: spec-driven development with requirements traceable by flashtrace.
//!
//! Every command is a library function that returns a value implementing
//! [`output::Report`]; `cli` parses arguments, prints the report as text or
//! JSON and turns its outcome into the exit code.

pub mod check;
pub mod cli;
pub mod codeowners;
pub mod config;
pub mod error;
pub mod feature;
pub mod files;
pub mod ident;
pub mod init;
pub mod junit;
pub mod lint;
pub mod output;
pub mod project;
pub mod publish;
pub mod rust_tests;
pub mod skills;
pub mod templates;
pub mod trace;
pub mod verify;
