//! `specknit trace`: flashtrace over the whole project.
//!
//! The only module that touches the `flashtrace` crate.

use std::path::Path;

use crate::error::{Error, Outcome, Result};
use crate::project::Project;

#[derive(Debug, Clone, Default)]
pub struct Options {
    pub feature: Option<String>,
    pub verbose: bool,
    pub json: bool,
}

/// Trace the project and print the report. Reported paths are relative to
/// `cwd`, as flashtrace does it.
pub fn run(_project: &Project, _cwd: &Path, _options: &Options) -> Result<Outcome> {
    Err(Error::NotImplemented("specknit trace"))
}
