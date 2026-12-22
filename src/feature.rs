//! Feature lifecycle: `feature new`, `feature status`, `plan setup`,
//! `tasks setup`.

use serde::Serialize;

use crate::error::{Error, Result};
use crate::output::Report;
use crate::project::Project;

/// The active feature and where it stands. Paths are relative to the project
/// root, with `/` separators.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FeatureReport {
    /// Directory name, e.g. `001-login`.
    pub name: String,
    /// ID group, e.g. `login`.
    pub group: String,
    /// e.g. `specs/001-login`
    pub dir: String,
    /// Existing artifacts in `dir`, e.g. `spec.md`.
    pub artifacts: Vec<String>,
    /// The next workflow step, e.g. `plan`.
    pub next_step: String,
}

impl Report for FeatureReport {
    fn text(&self) -> String {
        format!(
            "Feature    {}\nID group   {}\nArtifacts  {}\nNext step  {}",
            self.dir,
            self.group,
            self.artifacts.join(", "),
            self.next_step
        )
    }
}

/// Result of `plan setup` and `tasks setup`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SetupReport {
    #[serde(flatten)]
    pub feature: FeatureReport,
    /// The file that was set up, e.g. `specs/001-login/plan.md`.
    pub file: String,
    /// `false` when the file already existed and was left alone.
    pub created: bool,
}

impl Report for SetupReport {
    fn text(&self) -> String {
        let state = if self.created {
            "Created"
        } else {
            "Already exists:"
        };
        format!("{state} {}", self.file)
    }
}

/// Allocate the number, directory and unique ID group, create `spec.md` and
/// make the feature active.
pub fn new(
    _project: &Project,
    _description: &str,
    _short_name: Option<&str>,
) -> Result<FeatureReport> {
    Err(Error::NotImplemented("specknit feature new"))
}

pub fn status(_project: &Project) -> Result<FeatureReport> {
    Err(Error::NotImplemented("specknit feature status"))
}

pub fn plan_setup(_project: &Project) -> Result<SetupReport> {
    Err(Error::NotImplemented("specknit plan setup"))
}

pub fn tasks_setup(_project: &Project) -> Result<SetupReport> {
    Err(Error::NotImplemented("specknit tasks setup"))
}
