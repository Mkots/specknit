//! `specknit tasks ready`, `waves` and `graph`: in which order the tasks of a
//! feature can run, and which of them together.
//!
//! The plan is computed from `tasks.md` each time. Nothing is written, and
//! nothing is started: that is up to whoever reads the answer.

mod mermaid;
mod order;
mod problems;
mod report;
mod schedule;

use crate::context::tasks::{self, Task};
use crate::error::{Error, Result};
use crate::feature;
use crate::files;
use crate::project::Project;
use crate::snapshot::Snapshot;
use crate::templates;

use order::Order;

pub use mermaid::diagram;
pub use problems::{Finding, Kind, Place};
pub use report::{GraphReport, Head, Node, ReadyReport, States, Unready, WavesReport};
pub use schedule::{Alone, Conflict, State, Wave};
pub(crate) use schedule::{overlap, parts};

/// The tasks of a feature with their order.
pub struct Plan {
    pub(crate) head: Head,
    pub(crate) tasks: Vec<Task>,
    order: Order,
}

// [impl:task-graph/fr-009#1]
/// Read the plan of a feature, by default the active one.
pub fn load(project: &Project, feature: Option<&str>) -> Result<Plan> {
    let status = feature::status(project, feature)?;
    let path = project.root().join(&status.tasks_file);
    let text = files::read_text_optional(&path)?.ok_or_else(|| {
        let file = &status.tasks_file;
        Error::usage(format!("{file} does not exist; run /specknit-tasks first"))
    })?;
    let tasks = tasks::parse(&text, &status.group, project.root());
    let order = Order::new(&tasks);
    let snapshot = Snapshot::of(project);
    let requirements = snapshot.requirements()?;

    let template = templates::resolve(project, templates::TASKS)?;
    let template = templates::render(&template, &[("<group>", &status.group)]);
    let samples = tasks::parse(&template, &status.group, project.root());
    let problems = problems::problems(&tasks, &order, |task| {
        templates::has_placeholders(&template, &task.text)
            && samples.iter().any(|sample| sample.text == task.text)
    });
    let review = problems::review(&text, &tasks, &order, requirements);
    let head = Head {
        feature: status.feature,
        group: status.group,
        feature_directory: status.feature_directory,
        tasks_file: status.tasks_file,
        ok: problems.is_empty(),
        problems,
        review,
    };
    Ok(Plan { head, tasks, order })
}
