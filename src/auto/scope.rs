//! What a task changed, and whether it may.

use std::collections::BTreeMap;

use serde::Serialize;

use super::Session;
use super::record::{Attempt, Files};
use super::snapshot::{self, Changed};
use crate::error::Outcome;
use crate::error::Result;
use crate::output::Report;
use crate::task_graph::{overlap, parts};

/// Never in the scope of a task: only the user decides about permissions.
const PERMISSIONS: [&str; 2] = [".claude/settings.json", ".claude/settings.local.json"];
/// What decides whether a result is good enough. In the scope only if a task
/// names it.
const RULES: [&str; 4] = ["specs", ".specify", "specknit.toml", ".specknitignore"];

/// The changes since the first attempt at a task.
#[derive(Debug, Serialize)]
pub struct Inspection {
    pub task: String,
    pub attempt: usize,
    /// Without problems.
    pub ok: bool,
    /// What the task may change.
    pub scope: Vec<String>,
    pub changed: Vec<Changed>,
    /// Nobody who could have been at work names these.
    pub out_of_scope: Vec<Changed>,
    /// In the scope, but the user had changed them before.
    pub user_files: Vec<String>,
    /// Requirements of the task with another text than at the beginning.
    pub changed_requirements: Vec<String>,
    /// By path, if they were asked for.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub diffs: BTreeMap<String, String>,
}

impl Inspection {
    /// The files of the task, for the record.
    pub fn files(&self) -> Files {
        let changed = self.changed.iter();
        changed.map(|c| (c.path.clone(), c.hash.clone())).collect()
    }

    pub fn problems(&self) -> Vec<String> {
        let files = self.out_of_scope.iter().map(|changed| {
            format!(
                "{} is out of scope: undo the change if a worker made it, add the file with \
                 `specknit auto widen` if the task needs it, or declare it with `specknit auto \
                 keep` if the user made it",
                changed.path
            )
        });
        let requirements = self.changed_requirements.iter().map(|id| {
            format!(
                "{id} changed since the attempt began: fail it, and begin again with the new text"
            )
        });
        files.chain(requirements).collect()
    }
}

/// Whether `path` is `entry`, or in the directory `entry`.
pub fn covers(entry: &str, path: &str) -> bool {
    let entry = parts(entry);
    !entry.is_empty() && parts(path).starts_with(&entry)
}

pub fn is_permission(path: &str) -> bool {
    PERMISSIONS.iter().any(|file| overlap(file, path))
}

pub fn is_rule(path: &str) -> bool {
    RULES.iter().any(|rule| covers(rule, path))
}

impl Session<'_> {
    // [impl:auto/fr-005#1]
    fn allows(&self, attempt: &Attempt, path: &str) -> bool {
        if is_permission(path) {
            return false;
        }
        // a task that names no file runs alone
        let anything = attempt.scope.is_empty() && !is_rule(path);
        anything || attempt.scope().any(|entry| covers(entry, path))
    }

    /// Whether another task explains the current content of the file.
    fn is_of_another(&self, attempt: &Attempt, changed: &Changed) -> bool {
        let others = self.run.attempts.iter();
        let mut others = others.filter(|other| other.task != attempt.task);
        others.any(|other| match &other.end {
            None => self.allows(other, &changed.path),
            Some(end) => {
                end.clock > attempt.since && end.files.get(&changed.path) == Some(&changed.hash)
            }
        })
    }

    pub fn inspect_attempt(&self, attempt: &Attempt, with_diff: bool) -> Result<Inspection> {
        let mut changed = Vec::new();
        let mut out_of_scope = Vec::new();
        for change in snapshot::changes(&self.env.project, &attempt.tree)? {
            // the controller changes it, and `status` watches its text
            if change.path == self.plan.head.tasks_file {
                continue;
            }
            if self.allows(attempt, &change.path) {
                changed.push(change);
            } else if !self.is_of_another(attempt, &change) {
                out_of_scope.push(change);
            }
        }
        let changed_requirements = self.changed_requirements(&attempt.requirements);
        let is_users = |c: &&Changed| self.run.user_files.contains(&c.path);
        let user_files = changed.iter().filter(is_users).map(|c| c.path.clone());
        let mut diffs = BTreeMap::new();
        if with_diff {
            for change in changed.iter().chain(&out_of_scope) {
                let (tree, path) = (&attempt.tree, &change.path);
                let diff = snapshot::diff(&self.env.project, &self.store, tree, path)?;
                diffs.insert(path.clone(), diff);
            }
        }
        Ok(Inspection {
            task: attempt.task.clone(),
            attempt: attempt.number,
            ok: out_of_scope.is_empty() && changed_requirements.is_empty(),
            scope: attempt.scope().map(str::to_string).collect(),
            user_files: user_files.collect(),
            changed,
            out_of_scope,
            changed_requirements,
            diffs,
        })
    }

    /// `specknit auto inspect`: what a running task has changed.
    pub fn inspect(&self, task: &str, with_diff: bool) -> Result<Inspection> {
        self.inspect_attempt(self.running_attempt(task)?, with_diff)
    }
}

impl Report for Inspection {
    fn text(&self) -> String {
        let mut lines = vec![format!("{}, attempt {}", self.task, self.attempt)];
        let list = |changes: &[Changed]| -> Vec<String> {
            let changes = changes.iter();
            let text =
                |c: &Changed| format!("{} ({})", c.path, format!("{:?}", c.change).to_lowercase());
            changes.map(text).collect()
        };
        let scope = if self.scope.is_empty() {
            vec!["the task names no file".to_string()]
        } else {
            self.scope.clone()
        };
        for (title, entries) in [
            ("Scope", scope),
            ("Changed", list(&self.changed)),
            (
                "With changes of the user, which have to stay",
                self.user_files.clone(),
            ),
            ("Problems", self.problems()),
        ] {
            super::report::block(&mut lines, title, &entries);
        }
        for diff in self.diffs.values() {
            lines.extend([String::new(), diff.clone()]);
        }
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}
