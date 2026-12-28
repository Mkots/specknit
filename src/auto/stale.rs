//! Accepted tasks whose evidence is about something else by now.

use std::collections::BTreeMap;

use serde::Serialize;

use super::record::Attempt;
use super::scope::covers;
use super::{Session, snapshot};
use crate::error::Result;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stale {
    pub task: String,
    pub reasons: Vec<String>,
}

impl Session<'_> {
    // [impl:auto/fr-009#1]
    pub(super) fn stale(&self) -> Result<Vec<Stale>> {
        let tasks = self.plan.tasks().iter();
        let accepted: Vec<&Attempt> = tasks.filter_map(|task| self.accepted(&task.id)).collect();
        let mut reasons: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for attempt in &accepted {
            for id in self.changed_requirements(&attempt.requirements) {
                let reason = format!("{id} changed since");
                reasons.entry(&attempt.task).or_default().push(reason);
            }
        }
        // of several tasks that changed a file, the last one has to explain it
        let mut files = BTreeMap::new();
        for attempt in &accepted {
            let end = attempt.end.as_ref().expect("an accepted attempt has ended");
            for (path, hash) in &end.files {
                let last = files
                    .entry(path.as_str())
                    .or_insert((attempt, end.clock, hash));
                if last.1 < end.clock {
                    *last = (attempt, end.clock, hash);
                }
            }
        }
        for (path, (attempt, _, hash)) in files {
            let mut running = self.run.running();
            let is_changing =
                running.any(|r| r.scope.is_empty() || r.scope().any(|entry| covers(entry, path)));
            if !is_changing && snapshot::hash_of(&self.env.project, path)? != *hash {
                let reason = format!("{path} changed since");
                reasons.entry(&attempt.task).or_default().push(reason);
            }
        }
        let stale = reasons.into_iter().map(|(task, reasons)| Stale {
            task: task.to_string(),
            reasons,
        });
        Ok(stale.collect())
    }

    /// Boxes that are checked although the loop did not accept the task.
    pub(super) fn unexplained_boxes(&self) -> Vec<&str> {
        let done = self.plan.tasks().iter().filter(|task| task.done);
        let unexplained = done.filter(|task| {
            !self.run.done_before.contains(&task.id) && self.accepted(&task.id).is_none()
        });
        unexplained.map(|task| task.id.as_str()).collect()
    }
}
