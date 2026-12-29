//! What is wrong with a plan, and what a person should look at.

use std::collections::BTreeMap;
use std::ops::Range;

use serde::Serialize;

use super::order::{Because, Order};
use crate::context::check_reference;
use crate::context::tasks::{Task, without_id};
use crate::trace::Requirements;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    // problems
    NoTasks,
    SampleTask,
    DuplicateId,
    MissingPrerequisite,
    UnreadablePrerequisite,
    SelfDependency,
    Cycle,
    /// A prerequisite against the order of phases or tasks.
    Contradiction,
    /// The directory of the feature gives no name for its tasks.
    NoGroup,
    // points to review
    InconsistentCompletion,
    RequirementReference,
    PrerequisiteInWords,
    /// An open prerequisite is in a feature with a broken plan.
    BrokenFeature,
    NoId,
}

/// Where a task is in `tasks.md`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Place {
    pub id: String,
    pub line: usize,
    /// For a task of another feature than the one that the answer is about, or
    /// if it is about all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tasks_file: Option<String>,
}

impl Place {
    pub fn of(task: &Task) -> Self {
        Self {
            id: task.id.clone(),
            line: task.line,
            tasks_file: task.tasks_file.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub kind: Kind,
    pub message: String,
    /// In `tasks.md`. `None` if it is about the whole file.
    pub line: Option<usize>,
    /// Which `tasks.md`, if the answer is about all features.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tasks_file: Option<String>,
    /// The tasks that it is about. For a cycle and a contradiction, this is the
    /// way from the first task back to itself, each waiting for the next one.
    pub tasks: Vec<Place>,
}

impl Finding {
    /// Something about a whole file.
    pub fn of_file(kind: Kind, tasks_file: Option<&String>, message: String) -> Self {
        Self {
            kind,
            message,
            line: None,
            tasks_file: tasks_file.cloned(),
            tasks: Vec::new(),
        }
    }

    fn about(kind: Kind, tasks: &[&Task], message: String) -> Self {
        Self {
            kind,
            message,
            line: tasks.first().map(|task| task.line),
            tasks_file: tasks.first().and_then(|task| task.tasks_file.clone()),
            tasks: tasks.iter().copied().map(Place::of).collect(),
        }
    }
}

/// A list without tasks.
pub fn no_tasks(tasks_file: Option<&String>) -> Finding {
    let message = "there are no tasks such as \"- [ ] T001 ...\"".to_string();
    Finding::of_file(Kind::NoTasks, tasks_file, message)
}

// [impl:task-graph/fr-003#1]
/// Everything that makes a schedule impossible. Without any of it, the order
/// has no cycle. `missing` says what is wrong with a prerequisite that no task
/// has.
pub fn problems(
    tasks: &[Task],
    order: &Order,
    is_sample: impl Fn(&Task) -> bool,
    missing: impl Fn(&str) -> String,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut by_id: BTreeMap<&str, Vec<&Task>> = BTreeMap::new();
    for task in tasks {
        by_id.entry(&task.id).or_default().push(task);
    }
    for (id, same) in by_id.iter().filter(|(_, same)| same.len() > 1) {
        let places = if same
            .iter()
            .all(|task| task.tasks_file == same[0].tasks_file)
        {
            let lines: Vec<_> = same.iter().map(|task| task.line.to_string()).collect();
            format!("lines {}", lines.join(", "))
        } else {
            // two features with one ID group
            let places = same.iter().map(|task| {
                let file = task.tasks_file.as_deref().unwrap_or("tasks.md");
                format!("{file}:{}", task.line)
            });
            places.collect::<Vec<_>>().join(" and ")
        };
        let message = format!("{id} is used more than once, in {places}");
        findings.push(Finding::about(Kind::DuplicateId, same, message));
    }
    for (index, task) in tasks.iter().enumerate() {
        let id = &task.id;
        let mut add = |kind, message| findings.push(Finding::about(kind, &[task], message));
        if is_sample(task) {
            let message = format!("{id} is a sample of the template; run /specknit-tasks");
            add(Kind::SampleTask, message);
        }
        for unread in task.unread_prerequisites.iter().filter(|u| u.names_task) {
            let message = format!(
                "{id} has prerequisites that cannot be read: \"{}\"; write \"(depends on T001, T002)\"",
                unread.text
            );
            add(Kind::UnreadablePrerequisite, message);
        }
        for other in &order.missing[index] {
            let message = format!("{id} depends on {other}, {}", missing(other));
            add(Kind::MissingPrerequisite, message);
        }
        if task.prerequisites.contains(id) {
            add(Kind::SelfDependency, format!("{id} depends on itself"));
        }
    }
    cycles(tasks, order, &mut findings);
    findings
}

/// The order of the documents only points backwards, so each cycle has a
/// prerequisite that points forward.
fn cycles(tasks: &[Task], order: &Order, findings: &mut Vec<Finding>) {
    if !order.has_cycle() {
        return;
    }
    let on_a_cycle =
        |a: usize, b: usize| order.path(a, b, true).is_some() && order.path(b, a, true).is_some();
    let mut reported: Vec<usize> = Vec::new();
    for index in 0..tasks.len() {
        let Some(path) = order.path(index, index, true) else {
            continue;
        };
        // one cycle for each knot of them
        if !reported.iter().any(|&other| on_a_cycle(index, other)) {
            let steps: Vec<_> = path.iter().map(|&step| tasks[step].id.as_str()).collect();
            let message = format!(
                "a cycle, in which each task depends on the next one: {}",
                steps.join(" → ")
            );
            let path: Vec<_> = path.iter().map(|&step| &tasks[step]).collect();
            findings.push(Finding::about(Kind::Cycle, &path, message));
            reported.push(index);
        }
    }
    for (index, task) in tasks.iter().enumerate() {
        let forward = order.prerequisites(index).iter().copied();
        for other in forward.filter(|&other| other > index) {
            if on_a_cycle(index, other) {
                continue;
            }
            let Some(back) = order.path(other, index, false) else {
                continue;
            };
            let steps = back.windows(2).filter_map(|step| {
                let (from, to) = (&tasks[step[0]].id, &tasks[step[1]].id);
                Some(match order.because(step[0], step[1])? {
                    Because::Prerequisite => format!("{from} depends on {to}"),
                    Because::Phase => format!("{from} is in a later phase than {to}"),
                    Because::Sequence => format!("{from} comes after {to}, and not both have [P]"),
                })
            });
            let steps: Vec<_> = steps.collect();
            let message = format!(
                "{} depends on {}, but {}",
                task.id,
                tasks[other].id,
                steps.join(", and ")
            );
            let path: Vec<_> = std::iter::once(index).chain(back).collect();
            let path: Vec<_> = path.iter().map(|&step| &tasks[step]).collect();
            findings.push(Finding::about(Kind::Contradiction, &path, message));
        }
    }
}

/// The shortest cycle that goes through a task.
pub fn cycle_through(tasks: &[Task], order: &Order, index: usize) -> Option<Finding> {
    let path = order.path(index, index, false)?;
    let path: Vec<&Task> = path.iter().map(|&step| &tasks[step]).collect();
    let steps: Vec<_> = path.iter().map(|task| task.id.as_str()).collect();
    let message = format!(
        "a cycle, in which each task waits for the next one: {}",
        steps.join(" → ")
    );
    Some(Finding::about(Kind::Cycle, &path, message))
}

// [impl:task-graph/fr-008#1]
/// What does not stop the schedule of a feature, but may be a mistake. `own`
/// are its tasks, and `text` is their document.
pub fn review(
    text: &str,
    tasks: &[Task],
    own: Range<usize>,
    order: &Order,
    requirements: &Requirements,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    for index in own {
        let task = &tasks[index];
        let id = &task.id;
        findings.extend(inconsistent_completion(tasks, index, order));
        let mut warnings = Vec::new();
        for reference in &task.requirements {
            check_reference(task, reference, requirements, &mut warnings);
        }
        let mut add = |kind, message| findings.push(Finding::about(kind, &[task], message));
        for warning in warnings {
            add(Kind::RequirementReference, warning.text());
        }
        for unread in task.unread_prerequisites.iter().filter(|u| !u.names_task) {
            let message = format!(
                "{id} has a prerequisite in words, so it runs alone and after the tasks before it: \
                 \"{}\"",
                unread.text
            );
            add(Kind::PrerequisiteInWords, message);
        }
    }
    findings.extend(without_id(text).into_iter().map(|(line, text)| Finding {
        kind: Kind::NoId,
        message: format!("a checkbox without a task ID is not in the plan: \"{text}\""),
        line: Some(line),
        tasks_file: None,
        tasks: Vec::new(),
    }));
    findings
}

/// A task that is done before something that it needs.
pub fn inconsistent_completion(tasks: &[Task], index: usize, order: &Order) -> Option<Finding> {
    let task = &tasks[index];
    let open = order.direct(index, |other| !tasks[other].done);
    if !task.done || open.is_empty() {
        return None;
    }
    let open: Vec<&Task> = open.keys().map(|&other| &tasks[other]).collect();
    let ids: Vec<_> = open.iter().map(|task| task.id.as_str()).collect();
    let message = format!("{} is done, but waits for {}", task.id, ids.join(", "));
    let about = [&[task], &open[..]].concat();
    Some(Finding::about(
        Kind::InconsistentCompletion,
        &about,
        message,
    ))
}

/// An open task that waits for one whose own feature cannot be scheduled.
pub fn broken_feature(task: &Task, other: &Task) -> Finding {
    let file = other.tasks_file.as_deref().unwrap_or("its tasks.md");
    let message = format!(
        "{} waits for {}, but {file} has problems, so that nobody is told to do it",
        task.id, other.id
    );
    Finding::about(Kind::BrokenFeature, &[task, other], message)
}
