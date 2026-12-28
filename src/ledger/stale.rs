//! What is different on the main branch since somebody claimed a task.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::Inputs;
use super::state::Held;

/// One input of a claim that is not what it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "input", rename_all = "lowercase")]
pub enum Changed {
    /// The main branch does not have the task any more.
    Gone,
    /// The text of the task.
    Task,
    /// What the task names as its files.
    Paths {
        added: Vec<String>,
        removed: Vec<String>,
    },
    /// The tasks that it needs.
    Prerequisites {
        added: Vec<String>,
        removed: Vec<String>,
    },
    /// The state is the revision and a digest of the text. It is `None` where the
    /// task did not rely on the requirement, or does not any more.
    Requirement {
        id: String,
        before: Option<String>,
        after: Option<String>,
    },
    /// A file that is bound to a requirement, with the digest of its content.
    File {
        file: String,
        before: Option<String>,
        after: Option<String>,
    },
}

impl Held {
    // [impl:stale-claims/fr-001#1]
    /// Every input that differs. `paths` is what the task names now.
    pub fn changes(&self, now: &Inputs, paths: &[String]) -> Vec<Changed> {
        let then = &self.claim.inputs;
        let mut changes = Vec::new();
        if then.task != now.task {
            changes.push(Changed::Task);
        }
        if let Some((added, removed)) = self.other_paths(paths) {
            changes.push(Changed::Paths { added, removed });
        }
        if let Some((added, removed)) = different(&then.prerequisites, &now.prerequisites) {
            changes.push(Changed::Prerequisites { added, removed });
        }
        let requirements = other_values(&then.requirements, &now.requirements);
        changes.extend(
            requirements.map(|(id, before, after)| Changed::Requirement { id, before, after }),
        );
        let files = other_values(&then.files, &now.files);
        changes.extend(files.map(|(file, before, after)| Changed::File {
            file,
            before,
            after,
        }));
        changes
    }

    /// What was added to the claim is no input.
    fn other_paths(&self, now: &[String]) -> Option<(Vec<String>, Vec<String>)> {
        let then = &self.claim.paths;
        if then.is_empty() || now.is_empty() {
            return different(then, now);
        }
        let is_input = |path: &&String| !self.added.contains_key(*path);
        let then: Vec<String> = then.iter().filter(is_input).cloned().collect();
        let now: Vec<String> = now.iter().filter(is_input).cloned().collect();
        different(&then, &now)
    }
}

/// What only the second and only the first list has, if anything.
fn different(then: &[String], now: &[String]) -> Option<(Vec<String>, Vec<String>)> {
    let (then, now): (BTreeSet<_>, BTreeSet<_>) = (then.iter().collect(), now.iter().collect());
    let only = |a: &BTreeSet<&String>, b: &BTreeSet<&String>| -> Vec<String> {
        a.difference(b).map(|name| (*name).clone()).collect()
    };
    (then != now).then(|| (only(&now, &then), only(&then, &now)))
}

fn other_values<'a>(
    then: &'a BTreeMap<String, String>,
    now: &'a BTreeMap<String, String>,
) -> impl Iterator<Item = (String, Option<String>, Option<String>)> + 'a {
    let names: BTreeSet<&String> = then.keys().chain(now.keys()).collect();
    names.into_iter().filter_map(|name| {
        let (before, after) = (then.get(name).cloned(), now.get(name).cloned());
        (before != after).then(|| (name.clone(), before, after))
    })
}
