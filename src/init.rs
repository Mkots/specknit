//! `specknit init`: scaffold `.specify/` and the agent skills.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{Error, Result};
use crate::output::Report;

#[derive(Debug, Clone)]
pub struct Options {
    pub agent: String,
    /// Overwrite files the user edited.
    pub force: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InitReport {
    pub root: PathBuf,
    pub agent: String,
    /// Paths relative to the root, with `/` separators.
    pub written: Vec<String>,
    pub unchanged: Vec<String>,
    /// Edited by the user and therefore left alone.
    pub kept: Vec<String>,
}

impl Report for InitReport {
    fn text(&self) -> String {
        format!("Initialized {}", self.root.display())
    }
}

/// Install [`crate::templates::all`] and the agent's
/// [`crate::skills::Agent::files`] into `root`, creating it if missing.
pub fn init(_root: &Path, _options: &Options) -> Result<InitReport> {
    Err(Error::NotImplemented("specknit init"))
}
