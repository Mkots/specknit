//! `specknit context`: what an agent needs to work on tasks of a feature.
//!
//! Several agents can work in one repository, each on a feature of its own, so
//! this only reads: neither the active feature nor any document changes. Paths
//! start at the root of the project, wherever the command runs.
//!
//! With `--brief` it is about a change and not about tasks, see [`brief`].

pub mod brief;
mod report;
mod sections;
pub(crate) mod tasks;

use std::collections::BTreeSet;

use crate::error::{Error, Result};
use crate::feature;
use crate::files;
use crate::memory::{Subject, relevant};
use crate::project::Project;
use crate::snapshot::Snapshot;
use crate::trace::{Requirements, same_id};

pub use report::{ContextReport, Warning};
pub(crate) use sections::mentions;
pub use sections::{Question, Section, questions};
pub use tasks::{Reference, Task};

// [impl:context/fr-002#1]
/// Collect the context of the tasks with the IDs `selected`, or of all open
/// tasks if there are none.
pub fn context(
    project: &Project,
    feature: Option<&str>,
    selected: &[String],
) -> Result<ContextReport> {
    let status = feature::status(project, feature)?;
    let dir = project.root().join(&status.feature_directory);
    let text = files::read_text_optional(&dir.join("tasks.md"))?;
    let all = text.map(|text| tasks::parse(&text, &status.group, project.root()));
    let all = all.unwrap_or_default();
    let selection = select(&all, selected, &status.tasks_file)?;
    let snapshot = Snapshot::of(project);
    let requirements = snapshot.requirements()?;

    let mut warnings = Vec::new();
    unfinished_phases(&all, &selection, &mut warnings);
    shared_files(&selection, &mut warnings);
    let mut keys = BTreeSet::new();
    for task in &selection {
        for reference in &task.requirements {
            check_reference(task, reference, requirements, &mut warnings);
            keys.insert(reference.key.as_str());
        }
    }
    let prefix = format!(":{}/", status.group);
    let in_scope = |key: &str| {
        if all.is_empty() {
            // before there are tasks, the whole feature is the work
            key.contains(&prefix)
        } else {
            keys.contains(key)
        }
    };
    let items = requirements.items.iter().filter(|item| in_scope(&item.key));
    let items: Vec<_> = items.cloned().collect();

    let mut words = BTreeSet::new();
    for item in &items {
        let path = item.key.split_once(':');
        let path = path.map_or("", |(_, path)| path);
        words.insert(path.to_string());
        if let Some(label) = path.strip_prefix(&prefix[1..]) {
            words.insert(label.to_ascii_uppercase());
        }
    }
    words.extend(selection.iter().flat_map(|task| task.files.clone()));
    let words: Vec<String> = words.into_iter().filter(|word| !word.is_empty()).collect();
    let sections = sections::relevant(project, &dir, &words)?;
    let questions = sections::questions(project, &dir)?;
    // [impl:project-memory/fr-010#1]
    let mut subject = Subject::default();
    subject.features.insert(status.feature_directory.clone());
    let links = items.iter().flat_map(|item| &item.links);
    subject.files.extend(links.map(|link| link.file.clone()));
    let files = selection.iter().flat_map(|task| task.files.clone());
    subject.files.extend(files);
    subject
        .keys
        .extend(items.iter().map(|item| item.key.clone()));
    let memory = relevant(project, &subject, false)?;
    let tasks = selection.into_iter().cloned().collect();
    Ok(ContextReport::new(
        status, tasks, items, sections, memory, questions, warnings,
    ))
}

fn select<'a>(all: &'a [Task], selected: &[String], file: &str) -> Result<Vec<&'a Task>> {
    if selected.is_empty() {
        return Ok(all.iter().filter(|task| !task.done).collect());
    }
    let mut tasks = Vec::new();
    for id in selected {
        let mut found = all.iter().filter(|task| task.id.eq_ignore_ascii_case(id));
        match (found.next(), found.next()) {
            (Some(task), None) => {
                if !tasks.contains(&task) {
                    tasks.push(task);
                }
            }
            (Some(first), Some(second)) => {
                return Err(Error::usage(format!(
                    "{file} has two tasks {id}, in lines {} and {}",
                    first.line, second.line
                )));
            }
            (None, _) => return Err(Error::usage(format!("{file} has no task {id}"))),
        }
    }
    Ok(tasks)
}

// [impl:context/fr-005#1]
/// Phases run in order, except that stories do not wait for each other.
fn unfinished_phases(all: &[Task], selection: &[&Task], warnings: &mut Vec<Warning>) {
    for task in selection.iter().filter(|task| !task.done) {
        if task.phase.is_none() {
            continue;
        }
        let blocks = |other: &&Task| {
            !other.done && other.phase.is_some() && task.comes_after_phase_of(other)
        };
        let mut phases: Vec<(&str, Vec<String>)> = Vec::new();
        for other in all.iter().filter(blocks) {
            let phase = other.phase.as_deref().unwrap_or_default();
            match phases.last_mut().filter(|(last, _)| *last == phase) {
                Some((_, open)) => open.push(other.id.clone()),
                None => phases.push((phase, vec![other.id.clone()])),
            }
        }
        for (phase, open) in phases {
            warnings.push(Warning::UnfinishedPhase {
                task: task.id.clone(),
                phase: phase.to_string(),
                open,
            });
        }
    }
}

fn shared_files(selection: &[&Task], warnings: &mut Vec<Warning>) {
    let files: BTreeSet<&String> = selection.iter().flat_map(|task| &task.files).collect();
    for file in files {
        let tasks = selection.iter().filter(|task| task.files.contains(file));
        let tasks: Vec<_> = tasks.map(|task| task.id.clone()).collect();
        if tasks.len() > 1 {
            warnings.push(Warning::SameFile {
                file: file.clone(),
                tasks,
            });
        }
    }
}

pub(crate) fn check_reference(
    task: &Task,
    reference: &Reference,
    requirements: &Requirements,
    warnings: &mut Vec<Warning>,
) {
    let task = task.id.clone();
    let Some(current) = requirements.find(&reference.key) else {
        warnings.push(Warning::UnknownRequirement {
            task,
            id: reference.key.clone(),
        });
        return;
    };
    let Some(revision) = &reference.revision else {
        return;
    };
    let id = format!("{}#{revision}", reference.key);
    if !same_id(&id, &current.id) {
        warnings.push(Warning::OutdatedReference {
            task,
            id,
            current: current.id.clone(),
        });
    }
}
