//! `specknit tasks ready`, `waves` and `graph`: in which order the tasks of a
//! feature, or of all features, can run, and which of them together.
//!
//! The plan is computed from `tasks.md` each time. Nothing is written, and
//! nothing is started: that is up to whoever reads the answer.

mod joint;
mod mermaid;
mod order;
mod problems;
mod report;
mod schedule;

use crate::context::tasks::Task;
use crate::error::{Error, Result};
use crate::feature;
use crate::project::Project;

use joint::Joint;

pub use mermaid::diagram;
pub use problems::{Finding, Kind, Place};
pub use report::{Head, Header, Unready};
pub use schedule::Conflict;
pub(crate) use schedule::{overlap, parts};

/// The tasks of a feature with their order.
pub struct Plan {
    pub(crate) head: Head,
    joint: Joint,
}

/// The tasks of all features with their order. Each task has the ID group of
/// its feature in its name: `login/T001`.
pub struct ProjectPlan {
    joint: Joint,
}

// [impl:task-graph/fr-009#1]
/// Read the plan of a feature, by default the active one.
pub fn load(project: &Project, feature: Option<&str>) -> Result<Plan> {
    let status = feature::status(project, feature)?;
    let source = joint::read(project, &status.feature_directory)?.ok_or_else(|| {
        let file = &status.tasks_file;
        Error::usage(format!("{file} does not exist; run /specknit-tasks first"))
    })?;
    let joint = Joint::of_feature(project, source)?;
    // what is wrong with other features is said by their own plans
    let own = joint.problems.iter();
    let own = own.filter(|finding| finding.tasks_file.is_none());
    let head = Head {
        feature: status.feature,
        group: status.group,
        feature_directory: status.feature_directory,
        tasks_file: status.tasks_file,
        ok: joint.parts[0].ok,
        problems: own.cloned().collect(),
        review: joint.review.clone(),
    };
    Ok(Plan { head, joint })
}

// [impl:project-plan/fr-007#1]
/// Read the plan of all features.
pub fn load_all(project: &Project) -> Result<ProjectPlan> {
    let joint = Joint::of_project(project)?;
    if !joint.parts.iter().any(|part| part.planned) {
        let message = "no feature has a tasks.md; run /specknit-tasks first";
        return Err(Error::usage(message));
    }
    Ok(ProjectPlan { joint })
}

impl Plan {
    /// The tasks of the feature, without those of others that they need.
    pub(crate) fn tasks(&self) -> &[Task] {
        &self.joint.tasks[..self.joint.own()]
    }
}
