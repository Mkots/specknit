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

use std::collections::BTreeSet;

use crate::context::tasks::Task;
use crate::error::{Error, Result};
use crate::feature;
use crate::project::Project;

use joint::Joint;

pub use mermaid::diagram;
pub use problems::{Finding, Kind, Place};
pub use report::{Head, Header, Unready};
pub use schedule::Conflict;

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

    /// Take these tasks as done, although their boxes say something else. All IDs
    /// have the group in front, also those of this feature.
    pub(crate) fn finish(&mut self, ids: &[&str]) {
        let own = format!("{}/", self.head.group);
        let ids = ids.iter().map(|id| id.strip_prefix(&own).unwrap_or(id));
        self.joint.finish(&ids.collect::<Vec<_>>());
        self.head.review.clone_from(&self.joint.review);
    }
}

/// What a claim has to know about a task.
pub(crate) struct Planned<'a> {
    pub task: &'a Task,
    /// Why it cannot start, if it needs something that is open.
    pub waits: Option<String>,
}

impl ProjectPlan {
    // [impl:claims/fr-003-planned#1]
    /// The tasks of the features whose plan has no problems. Which of them would run
    /// next to each other is left out: that depends on what is claimed.
    pub(crate) fn planned(&self) -> impl Iterator<Item = Planned<'_>> {
        let done = self.joint.done();
        let parts = self.joint.parts.iter().filter(|part| part.ok);
        parts.flat_map(|part| part.tasks.clone()).map(move |index| {
            let waits = self.joint.waits(index, &done);
            Planned {
                task: &self.joint.tasks[index],
                waits,
            }
        })
    }

    /// Take these tasks as done, although their boxes say something else.
    pub(crate) fn finish(&mut self, ids: &[&str]) {
        self.joint.finish(ids);
    }

    /// The IDs of the tasks that are done, also in a feature whose plan has problems.
    /// An ID that is there twice is done if all its tasks are.
    pub(crate) fn finished(&self) -> BTreeSet<&str> {
        let ids = |done: bool| {
            let tasks = self.joint.tasks.iter();
            tasks
                .filter(move |task| task.done == done)
                .map(|task| task.id.as_str())
        };
        let open: BTreeSet<&str> = ids(false).collect();
        ids(true).filter(|id| !open.contains(id)).collect()
    }

    /// The ID groups of the features whose plan has problems, with the first one.
    pub(crate) fn broken(&self) -> impl Iterator<Item = (&str, String)> {
        let parts = self.joint.parts.iter().filter(|part| !part.ok);
        parts.filter_map(|part| {
            let file = Some(&part.tasks_file);
            let is_here = |finding: &&Finding| {
                let mut places = finding.tasks.iter();
                finding.tasks_file.as_ref() == file
                    || places.any(|place| place.tasks_file.as_ref() == file)
            };
            let problem = self.joint.problems.iter().find(is_here);
            let message = problem.map(|problem| problem.message.clone());
            Some((part.group.as_deref()?, message.unwrap_or_default()))
        })
    }
}
